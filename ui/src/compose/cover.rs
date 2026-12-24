//! Where on a target something is drawn: what the passes over the whole window keep to (ui/spec.html, How it is built and
//! held: budgets, in time).
//!
//! The engines run on the card that draws the window, and what a frame takes of it is taken from the generations a second. The
//! chrome's halo is nothing farther from the chrome than it reaches, and the blurred universe is read under the plates alone; made
//! over the whole window, the two cost a run on the GPU a fifth of its generations with the readout alone open (2026-12-23). A pass
//! that is nothing outside some part of its target draws that part, and the picture is the same.

use egui::epaint::Primitive;

/// The squares of a target that what was put in touches, each thing grown by a reach.
#[derive(Clone, Debug, PartialEq)]
pub struct Cover {
  size: [u32; 2],
  /// the side of a square, in pixels, and how far each thing is grown
  square: usize,
  reach: f32,
  cols: usize,
  rows: usize,
  held: Vec<bool>,
}

impl Cover {
  /// Nothing yet, on a target of `size` pixels, kept in squares of `square` pixels, each thing to be grown by `reach` pixels on
  /// every side.
  pub fn new(size: [u32; 2], square: usize, reach: f32) -> Cover {
    let (cols, rows) = ((size[0] as usize).div_ceil(square), (size[1] as usize).div_ceil(square));
    Cover { size, square, reach, cols, rows, held: vec![false; cols * rows] }
  }

  /// A rectangle: its left, top, right and bottom in pixels. One turned inside out is nothing.
  pub fn add(&mut self, [x0, y0, x1, y1]: [f32; 4]) {
    if !(x0 <= x1 && y0 <= y1) {
      return;
    }
    let at = |v: f32| (v / self.square as f32).max(0.0);
    let (c0, r0) = (at(x0 - self.reach) as usize, at(y0 - self.reach) as usize);
    let (c1, r1) = ((at(x1 + self.reach).ceil() as usize).min(self.cols), (at(y1 + self.reach).ceil() as usize).min(self.rows));
    if c0 >= c1 {
      return;
    }
    for r in r0..r1 {
      self.held[r * self.cols + c0..r * self.cols + c1].fill(true);
    }
  }

  /// What egui's `prims` draw at `ppp` pixels a point: each triangle of a mesh within its clip, and each callback's rectangle. A
  /// callback may draw past its rectangle, and one that has the whole window, which is left out, says nothing of where it does: who
  /// draws in callbacks adds what is there.
  pub fn add_prims(&mut self, prims: &[egui::ClippedPrimitive], ppp: f32) {
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(self.size[0] as f32, self.size[1] as f32) / ppp).shrink(0.5 / ppp);
    for p in prims {
      let clip = p.clip_rect;
      match &p.primitive {
        Primitive::Mesh(m) => {
          for t in m.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| m.vertices[i as usize].pos);
            let (x0, y0) = (a.x.min(b.x).min(c.x).max(clip.min.x), a.y.min(b.y).min(c.y).max(clip.min.y));
            let (x1, y1) = (a.x.max(b.x).max(c.x).min(clip.max.x), a.y.max(b.y).max(c.y).min(clip.max.y));
            self.add([x0 * ppp, y0 * ppp, x1 * ppp, y1 * ppp]);
          }
        }
        Primitive::Callback(c) if c.rect.contains_rect(window) => {}
        Primitive::Callback(c) => {
          let r = c.rect.intersect(clip);
          self.add([r.min.x * ppp, r.min.y * ppp, r.max.x * ppp, r.max.y * ppp]);
        }
        // (it takes away what was drawn)
        Primitive::Clear(_) => {}
      }
    }
  }

  /// The squares as rectangles that do not overlap, few of them: each run of squares in a row, with the same run in the rows under
  /// it. Each one's left, top, right and bottom in pixels, within the target.
  pub fn rects(&self) -> Vec<[u32; 4]> {
    let mut out: Vec<[usize; 4]> = Vec::new();
    // (those that the row above ends with)
    let mut open: Vec<usize> = Vec::new();
    for r in 0..self.rows {
      let row = &self.held[r * self.cols..(r + 1) * self.cols];
      let mut next = Vec::new();
      let mut c = 0;
      while c < self.cols {
        if !row[c] {
          c += 1;
          continue;
        }
        let from = c;
        c = row[from..].iter().position(|&h| !h).map_or(self.cols, |n| from + n);
        match open.iter().find(|&&k| (out[k][0], out[k][2]) == (from, c)) {
          Some(&k) => {
            out[k][3] = r + 1;
            next.push(k);
          }
          None => {
            next.push(out.len());
            out.push([from, r, c, r + 1]);
          }
        }
      }
      open = next;
    }
    let px = |squares: usize, most: u32| ((squares * self.square) as u32).min(most);
    out.into_iter().map(|[x0, y0, x1, y1]| [px(x0, self.size[0]), px(y0, self.size[1]), px(x1, self.size[0]), px(y1, self.size[1])]).collect()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// How often each pixel of a target of `size` lies in the rectangles.
  fn counted(size: [u32; 2], rects: &[[u32; 4]]) -> Vec<u32> {
    let mut n = vec![0; (size[0] * size[1]) as usize];
    for r in rects {
      for y in r[1]..r[3] {
        for x in r[0]..r[2] {
          n[(y * size[0] + x) as usize] += 1;
        }
      }
    }
    n
  }

  /// spec: light.halo
  #[test]
  fn the_rectangles_hold_every_pixel_within_reach_once_and_few_beyond() {
    let size = [203, 97];
    let mut c = Cover::new(size, 16, 5.0);
    assert!(c.rects().is_empty(), "nothing put in, nothing held");
    let things = [[20.0, 20.0, 60.5, 21.0], [150.0, 60.0, 260.0, 90.0], [-40.0, -9.0, 3.0, 2.0], [100.0, 40.0, 100.0, 40.0]];
    for t in things {
      c.add(t);
    }
    c.add([50.0, 50.0, 40.0, 60.0]);
    c.add([f32::NAN, 0.0, 10.0, 10.0]);
    let n = counted(size, &c.rects());
    for y in 0..size[1] {
      for x in 0..size[0] {
        let (fx, fy) = (x as f32, y as f32);
        let within = |by: f32| things.iter().any(|t| fx + 1.0 > t[0] - by && fx < t[2] + by && fy + 1.0 > t[1] - by && fy < t[3] + by);
        let k = n[(y * size[0] + x) as usize];
        assert!(k <= 1, "pixel {x}, {y} is in {k} rectangles");
        assert!(k == 1 || !within(5.0), "pixel {x}, {y} is within reach and held by none");
        // (a square at the most past the reach)
        assert!(k == 0 || within(5.0 + 16.0), "pixel {x}, {y} is far from everything and held");
      }
    }
  }

  /// spec: light.halo
  #[test]
  fn squares_held_all_over_are_one_rectangle() {
    let mut c = Cover::new([64, 48], 16, 0.0);
    c.add([0.0, 0.0, 64.0, 48.0]);
    assert_eq!(c.rects(), [[0, 0, 64, 48]]);
  }

  /// spec: light.halo
  #[test]
  fn a_meshs_triangles_are_held_within_its_clip_and_a_callback_over_the_window_is_not() {
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 160.0));
    // a frame round the window as egui makes one: four thin strips, and nothing in the middle
    let mut m = egui::Mesh::default();
    for r in [[0.0, 0.0, 320.0, 1.0], [0.0, 159.0, 320.0, 160.0], [0.0, 0.0, 1.0, 160.0], [319.0, 0.0, 320.0, 160.0]] {
      m.add_colored_rect(egui::Rect::from_min_max(egui::pos2(r[0], r[1]), egui::pos2(r[2], r[3])), egui::Color32::WHITE);
    }
    let whole = egui::PaintCallback { rect: window, callback: std::sync::Arc::new(()) };
    let part = egui::PaintCallback { rect: egui::Rect::from_min_size(egui::pos2(160.0, 80.0), egui::vec2(8.0, 8.0)), callback: std::sync::Arc::new(()) };
    let clip = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(320.0, 80.0));
    let prims = [
      egui::ClippedPrimitive { clip_rect: window, primitive: Primitive::Callback(whole) },
      egui::ClippedPrimitive { clip_rect: clip, primitive: Primitive::Mesh(m) },
      egui::ClippedPrimitive { clip_rect: window, primitive: Primitive::Callback(part) },
    ];
    // (at two pixels a point)
    let size = [640, 320];
    let mut c = Cover::new(size, 16, 0.0);
    c.add_prims(&prims, 2.0);
    let n = counted(size, &c.rects());
    let at = |x: u32, y: u32| n[(y * size[0] + x) as usize];
    assert_eq!([at(0, 0), at(639, 0), at(0, 159), at(639, 100)], [1; 4], "the frame's strips within the clip");
    assert_eq!([at(300, 100), at(0, 200), at(300, 319)], [0; 3], "its middle, and what the clip cuts off");
    assert_eq!([at(320, 160), at(335, 175), at(340, 160)], [1, 1, 0], "the callback's own rectangle, and no more");
  }
}
