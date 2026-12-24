//! egui's meshes in as few draws as give the same picture (ui/spec.html, How it is built and held: budgets, in time).
//!
//! egui draws apart what is clipped apart and what has another texture, though most clips cut nothing off, and an icon beside a word
//! parts the words before it from those after it. Every draw is recorded, checked and sent again in every frame, and egui's build
//! stands for hundreds of them: the shipped board's two hundred took a third of all that a frame takes (2026-12-24).

use egui::{epaint::Primitive, ClippedPrimitive, Mesh, Rect};

/// Whole pixels: from the first across and down to past the last, those before the target's first left out. (How large the target is does
/// not matter. In the few frames a window that is being sized still draws of the build before, all of that is stretched to its new size but
/// the clips, joined or not.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pixels([i64; 4]);

impl Pixels {
  const NONE: Pixels = Pixels([i64::MAX, i64::MAX, 0, 0]);
  const ALL: Pixels = Pixels([0, 0, i64::MAX, i64::MAX]);

  /// Those a clip leaves, as egui's renderer rounds it.
  fn of_clip(r: Rect, ppp: f32) -> Pixels {
    // (a number past what fits is the nearest that does, and a clip that is none leaves nothing)
    let [x0, y0, x1, y1] = [r.min.x, r.min.y, r.max.x, r.max.y].map(|v| ((ppp * v).round() as i64).max(0));
    Pixels([x0, y0, x1.max(x0), y1.max(y0)])
  }

  /// Those a triangle can touch.
  fn of_triangle(m: &Mesh, t: [u32; 3], ppp: f32) -> Pixels {
    let [a, b, c] = t.map(|i| m.vertices[i as usize].pos * ppp);
    let least = |a: f32, b: f32, c: f32| (a.min(b).min(c).floor() as i64).max(0);
    let most = |a: f32, b: f32, c: f32| (a.max(b).max(c).ceil() as i64).max(0);
    Pixels([least(a.x, b.x, c.x), least(a.y, b.y, c.y), most(a.x, b.x, c.x), most(a.y, b.y, c.y)])
  }

  fn is_none(self) -> bool {
    let [a, b, c, d] = self.0;
    a >= c || b >= d
  }

  fn within(self, o: Pixels) -> bool {
    let ([a, b, c, d], [x, y, z, w]) = (self.0, o.0);
    self.is_none() || (a >= x && b >= y && c <= z && d <= w)
  }

  fn both(self, o: Pixels) -> Pixels {
    let ([a, b, c, d], [x, y, z, w]) = (self.0, o.0);
    Pixels([a.max(x), b.max(y), c.min(z), d.min(w)])
  }

  fn either(self, o: Pixels) -> Pixels {
    let ([a, b, c, d], [x, y, z, w]) = (self.0, o.0);
    Pixels([a.min(x), b.min(y), c.max(z), d.max(w)])
  }

  fn meets(self, o: Pixels) -> bool {
    !self.both(o).is_none()
  }
}

/// Where a draw leaves something.
#[derive(Clone, Debug)]
struct Touches {
  parts: Vec<Pixels>,
  round: Pixels,
}

impl Touches {
  fn of_mesh(m: &Mesh, clip: Pixels, ppp: f32) -> Touches {
    let mut t = Touches { parts: Vec::new(), round: Pixels::NONE };
    for &i in m.indices.as_chunks::<3>().0 {
      let p = Pixels::of_triangle(m, i, ppp).both(clip);
      // (a rectangle's two triangles touch the same)
      if !p.is_none() && !t.parts.last().is_some_and(|l| p.within(*l)) {
        t.parts.push(p);
        t.round = t.round.either(p);
      }
    }
    t
  }

  fn all(p: Pixels) -> Touches {
    Touches { parts: vec![p], round: p }
  }

  /// Whether a pixel is touched by both; where that would take more than `looks` to find out, they are said to.
  fn meets(&self, o: &Touches, looks: &mut usize) -> bool {
    if !self.round.meets(o.round) {
      return false;
    }
    let n = self.parts.len() * o.parts.len();
    if n > *looks {
      return true;
    }
    *looks -= n;
    self.parts.iter().any(|a| a.meets(o.round) && o.parts.iter().any(|b| a.meets(*b)))
  }
}

/// A draw to be made, as far as others are to be joined with it or to go before it.
struct Draw {
  touches: Touches,
  /// the clip that cuts something off it, if one does; none for what is no mesh
  mesh: Option<Option<Pixels>>,
}

/// How many pairs of parts are looked at in one build before draws are left apart: what takes a tenth of a millisecond.
const LOOKS: usize = 200_000;

/// `prims`, drawn at `ppp` pixels a point, with meshes of one texture drawn as one where no pixel is another for it: a mesh is joined
/// with one before it if none between them touches a pixel it touches, and one that touches none is left out. What is no mesh may touch
/// all that its clip leaves.
pub fn joined(prims: Vec<ClippedPrimitive>, ppp: f32) -> Vec<ClippedPrimitive> {
  let mut out: Vec<ClippedPrimitive> = Vec::with_capacity(prims.len());
  let mut draws: Vec<Draw> = Vec::with_capacity(prims.len());
  let mut looks = LOOKS;
  for p in prims {
    let clip = Pixels::of_clip(p.clip_rect, ppp);
    let Primitive::Mesh(mesh) = &p.primitive else {
      // (nothing goes past what says of all between it and another that they stand apart)
      let stays = super::gpu::parts_the_chrome(&p) || matches!(p.primitive, Primitive::Clear(_));
      draws.push(Draw { touches: Touches::all(if stays { Pixels::ALL } else { clip }), mesh: None });
      out.push(p);
      continue;
    };
    let whole = Touches::of_mesh(mesh, Pixels::ALL, ppp);
    let cut = (!whole.round.within(clip)).then_some(clip);
    let touches = if cut.is_some() { Touches::of_mesh(mesh, clip, ppp) } else { whole };
    if touches.parts.is_empty() {
      continue;
    }
    let mut into = None;
    for k in (0..draws.len()).rev() {
      let d = &draws[k];
      if let (Some(theirs), Primitive::Mesh(m)) = (d.mesh, &out[k].primitive) {
        // what cuts neither, or nothing off the other, may cut both
        let both = match (theirs, cut) {
          (None, None) => Some(None),
          (Some(c), None) => touches.round.within(c).then_some(Some(c)),
          (None, Some(c)) => d.touches.round.within(c).then_some(Some(c)),
          (Some(a), Some(b)) => (a == b).then_some(Some(a)),
        };
        if let (Some(both), true) = (both, m.texture_id == mesh.texture_id) {
          into = Some((k, both));
          break;
        }
      }
      if d.touches.meets(&touches, &mut looks) {
        break;
      }
    }
    let Some((k, both)) = into else {
      draws.push(Draw { touches, mesh: Some(cut) });
      out.push(p);
      continue;
    };
    let d = &mut draws[k];
    d.touches.round = d.touches.round.either(touches.round);
    d.touches.parts.extend(touches.parts);
    d.mesh = Some(both);
    out[k].clip_rect = match (both, cut) {
      (None, _) => Rect::EVERYTHING,
      (Some(_), Some(_)) => p.clip_rect,
      (Some(_), None) => out[k].clip_rect,
    };
    if let Primitive::Mesh(m) = &mut out[k].primitive {
      m.append_ref(mesh);
    }
  }
  out
}

#[cfg(test)]
mod tests {
  use egui::{pos2, Color32, Pos2, TextureId};

  use super::*;

  /// Rectangles in points as one mesh of texture `t`, all in a colour of their own.
  fn mesh(t: u64, colour: u32, rects: &[Rect], clip: Rect) -> ClippedPrimitive {
    let mut m = Mesh::with_texture(TextureId::Managed(t));
    for &r in rects {
      m.add_rect_with_uv(r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::from_rgb((colour >> 16) as u8, (colour >> 8) as u8, colour as u8));
    }
    ClippedPrimitive { clip_rect: clip, primitive: Primitive::Mesh(m) }
  }

  fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    Rect::from_min_max(pos2(x0, y0), pos2(x1, y1))
  }

  /// What paints each pixel of a target of `n` a side, in the order it does: the texture and the colour. (A pixel is a rectangle's where
  /// its middle is in it, and the clip is the renderer's.)
  fn painted(prims: &[ClippedPrimitive], ppp: f32, n: u32) -> Vec<Vec<(TextureId, Color32)>> {
    let mut out = vec![Vec::new(); (n * n) as usize];
    for p in prims {
      let Primitive::Mesh(m) = &p.primitive else { continue };
      let Pixels([cx0, cy0, cx1, cy1]) = Pixels::of_clip(p.clip_rect, ppp);
      assert!(m.is_valid() && m.indices.len().is_multiple_of(6));
      for t in m.indices.as_chunks::<6>().0 {
        let b = Rect::from_points(&t.map(|i| m.vertices[i as usize].pos * ppp));
        for y in (cy0.min(n as i64)..cy1.min(n as i64)).filter(|&y| b.min.y <= y as f32 + 0.5 && y as f32 + 0.5 < b.max.y) {
          for x in (cx0.min(n as i64)..cx1.min(n as i64)).filter(|&x| b.min.x <= x as f32 + 0.5 && x as f32 + 0.5 < b.max.x) {
            out[(y * n as i64 + x) as usize].push((m.texture_id, m.vertices[t[0] as usize].color));
          }
        }
      }
    }
    out
  }

  fn textures(v: &[ClippedPrimitive]) -> Vec<u64> {
    v.iter().map(|p| if let Primitive::Mesh(Mesh { texture_id: TextureId::Managed(t), .. }) = &p.primitive { *t } else { 99 }).collect()
  }

  #[test]
  fn clips_that_cut_nothing_off_part_nothing() {
    let (a, b) = (rect(1.0, 1.0, 9.0, 9.0), rect(20.0, 1.0, 29.0, 9.0));
    let v = vec![mesh(0, 1, &[a], a.expand(1.0)), mesh(0, 2, &[b], b)];
    assert_eq!(textures(&joined(v, 1.0)), [0]);
    // one that cuts something off its own mesh, and would of the other
    let v = vec![mesh(0, 1, &[a], a.shrink(2.0)), mesh(0, 2, &[b], b)];
    assert_eq!(textures(&joined(v, 1.0)), [0, 0]);
    // and one that would not: the other lies in it
    let v = vec![mesh(0, 1, &[a], rect(0.0, 0.0, 40.0, 5.0)), mesh(0, 2, &[rect(20.0, 1.0, 29.0, 4.0)], Rect::EVERYTHING)];
    let j = joined(v, 1.0);
    assert_eq!((textures(&j), j[0].clip_rect), (vec![0], rect(0.0, 0.0, 40.0, 5.0)));
    // what its clip hides whole is not there
    assert!(joined(vec![mesh(0, 1, &[a], b)], 1.0).is_empty());
  }

  #[test]
  fn a_mesh_goes_past_what_it_does_not_touch_and_past_nothing_that_it_does() {
    let word = |k: f32| rect(30.0 * k, 1.0, 30.0 * k + 12.0, 9.0);
    let icon = |k: f32| rect(30.0 * k + 14.0, 1.0, 30.0 * k + 24.0, 9.0);
    let row = |over: f32| (0..4).flat_map(|k| [mesh(0, k, &[word(k as f32)], Rect::EVERYTHING), mesh(1, 9 + k, &[icon(k as f32).translate(egui::vec2(over, 0.0))], Rect::EVERYTHING)]).collect::<Vec<_>>();
    assert_eq!(textures(&joined(row(0.0), 1.0)), [0, 1], "words and icons beside one another");
    // each icon reaching into the word after it: those words stay over them
    let j = joined(row(8.0), 1.0);
    assert_eq!(textures(&j), [0, 1, 0]);
    assert!(painted(&row(8.0), 1.0, 160) == painted(&j, 1.0, 160));
    // a word's own two parts leave a gap that an icon lies in
    let v = vec![mesh(1, 5, &[icon(0.0)], Rect::EVERYTHING), mesh(0, 1, &[word(0.0), word(1.0)], Rect::EVERYTHING), mesh(1, 6, &[icon(0.0)], Rect::EVERYTHING)];
    assert_eq!(textures(&joined(v, 1.0)), [1, 0]);
  }

  /// Whatever is joined with whatever, each pixel is painted by the same in the same order.
  #[test]
  fn every_pixel_is_painted_by_the_same_in_the_same_order() {
    const N: u32 = 48;
    let mut seed = 7u64;
    let mut next = move |n: u64| {
      seed = seed.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
      (seed >> 33) % n
    };
    let (mut before, mut after) = (0, 0);
    for case in 0..400 {
      let ppp = [1.0, 1.25, 1.5, 2.0][case % 4];
      // at quarters of a point, some of them past the target's edges
      let mut place = |most: u64| {
        let (x, y) = (next(56) as f32 - 4.0, next(56) as f32 - 4.0);
        rect(x, y, x + 1.0 + next(most) as f32 / 4.0, y + 1.0 + next(most) as f32 / 4.0)
      };
      let v: Vec<ClippedPrimitive> = (0..24u32)
        .map(|k| {
          let rects: Vec<Rect> = (0..1 + k % 3).map(|_| place(40)).collect();
          let clip = if k % 4 == 0 { Rect::EVERYTHING } else { place(140) };
          mesh((k % 5 % 3) as u64, k + 1, &rects, clip)
        })
        .collect();
      let j = joined(v.clone(), ppp);
      assert!(painted(&v, ppp, N) == painted(&j, ppp, N), "case {case} at {ppp}");
      (before, after) = (before + v.len(), after + j.len());
    }
    assert!(after * 4 < before * 3, "guard: many are joined: {before} into {after}");
  }
}
