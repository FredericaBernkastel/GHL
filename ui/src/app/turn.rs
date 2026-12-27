//! Turning and mirroring a piece of the universe (ui/spec.html, Editing): where its cells go, and what their states become, which the engine
//! reads out of the rule's table (`ghl::Rule::turned`).

use ghl::{Grid, Rect};

pub use ghl::{Turn, Turned};

/// The turns that have a key.
pub const KEYED: [(&str, Turn); 4] = [("edit.turn-right", Turn::Right), ("edit.turn-left", Turn::Left), ("edit.mirror-x", Turn::MirrorX), ("edit.mirror-y", Turn::MirrorY)];

/// The turn an action of the key table makes.
pub fn of_action(a: &str) -> Option<Turn> {
  KEYED.iter().find(|(k, _)| *k == a).map(|k| k.1)
}

/// What became of cells: "turned to the right".
pub fn done(t: Turn) -> &'static str {
  match t {
    Turn::Right => "turned to the right",
    Turn::Left => "turned to the left",
    Turn::Half => "turned upside down",
    Turn::MirrorX => "mirrored left and right",
    Turn::MirrorY => "mirrored top and bottom",
  }
}

/// Where the cell at `(x, y)` of a piece of `w × h` goes in the piece turned.
fn goes(t: Turn, (x, y): (usize, usize), (w, h): (usize, usize)) -> (usize, usize) {
  match t {
    Turn::Right => (h - 1 - y, x),
    Turn::Left => (y, w - 1 - x),
    Turn::Half => (w - 1 - x, h - 1 - y),
    Turn::MirrorX => (w - 1 - x, y),
    Turn::MirrorY => (x, h - 1 - y),
  }
}

/// Whether width and height change places.
fn swaps(t: Turn) -> bool {
  matches!(t, Turn::Right | Turn::Left)
}

/// `g` turned, state `s` become `states[s]`.
pub fn grid(g: &Grid, t: Turn, states: &[u8]) -> Grid {
  let mut out = if swaps(t) { Grid::new(g.h, g.w) } else { Grid::new(g.w, g.h) };
  for (y, row) in g.cells.chunks_exact(g.w.max(1)).enumerate() {
    for (x, &s) in row.iter().enumerate().filter(|(_, &s)| s != 0) {
      let (tx, ty) = goes(t, (x, y), (g.w, g.h));
      out.set(tx, ty, states.get(s as usize).copied().unwrap_or(s));
    }
  }
  out
}

/// Where a rectangle turned about its middle comes to lie. Where that is between two cells it lies as Golly has it: four quarters bring it back.
pub fn place(r: Rect, t: Turn) -> Rect {
  if !swaps(t) {
    return r;
  }
  let (dx, dy) = ((r.w.max(1) as i64 - 1) / 2, (r.h.max(1) as i64 - 1) / 2);
  Rect::new((r.x + dx).saturating_sub(dy), (r.y + dy).saturating_sub(dx), r.h, r.w)
}

/// The states whose cells do not run on as the piece did, where some of those in it are among them: what the message row says of them.
pub fn apart(t: Turn, map: &Turned, g: &Grid) -> Option<String> {
  let mut there = [false; 256];
  g.cells.iter().for_each(|&s| there[s as usize] = true);
  // (empty cells are nothing a person drew)
  let of: Vec<String> = map.apart.iter().filter(|&&s| s != 0 && there[s as usize]).map(|s| s.to_string()).collect();
  let (last, first) = of.split_last()?;
  let which = if first.is_empty() { format!("state {last} does") } else { format!("states {} and {last} do", first.join(", ")) };
  let how = if swaps(t) || t == Turn::Half { "turn" } else { "mirror" };
  Some(format!("{which} not {how} with it: the rule makes the same of them whichever way the pattern lies"))
}

#[cfg(test)]
mod tests {
  use super::*;

  /// An L of three states in a box of 3 × 2.
  fn piece() -> Grid {
    Grid { w: 3, h: 2, cells: vec![1, 0, 0, 2, 3, 3] }
  }
  fn same() -> Vec<u8> {
    (0..=255).collect()
  }

  /// spec: edit.turn
  #[test]
  fn a_quarter_to_the_right_brings_the_left_side_to_the_top_and_four_bring_all_back() {
    let g = piece();
    let r = grid(&g, Turn::Right, &same());
    assert_eq!((r.w, r.h, &r.cells[..]), (2, 3, &[2u8, 1, 3, 0, 3, 0][..]), "2 was at the lower left, 1 at the upper left");
    assert_eq!(grid(&r, Turn::Left, &same()), g);
    let twice = |g: &Grid| grid(&grid(g, Turn::Right, &same()), Turn::Right, &same());
    assert_eq!(twice(&g), grid(&g, Turn::Half, &same()));
    assert_eq!(twice(&twice(&g)), g);
    let x = grid(&g, Turn::MirrorX, &same());
    assert_eq!(&x.cells[..], &[0, 0, 1, 3, 3, 2]);
    assert_eq!(grid(&x, Turn::MirrorX, &same()), g);
    assert_eq!(&grid(&g, Turn::MirrorY, &same()).cells[..], &[2, 3, 3, 1, 0, 0]);
  }

  /// spec: edit.turn
  #[test]
  fn states_turn_with_the_cells_and_nothing_stays_nothing() {
    let mut to = same();
    (to[1], to[2], to[3]) = (2, 3, 1);
    assert_eq!(&grid(&piece(), Turn::MirrorX, &to).cells[..], &[0, 0, 2, 1, 1, 3]);
  }

  /// spec: edit.turn
  #[test]
  fn a_rectangle_turns_about_its_middle_and_comes_back_after_four_quarters() {
    for (w, h) in [(13, 7), (7, 13), (4, 2), (2, 5), (1, 1), (6, 6)] {
      let r = Rect::new(-9, 30, w, h);
      for t in [Turn::Right, Turn::Left] {
        let q = place(r, t);
        assert_eq!((q.w, q.h), (h, w));
        // (its middle is where it was, to a cell)
        let mid = |r: Rect| (r.x * 2 + r.w as i64, r.y * 2 + r.h as i64);
        let (a, b) = (mid(r), mid(q));
        assert!((a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1, "{w} × {h}: {a:?} {b:?}");
        assert_eq!((0..4).fold(r, |r, _| place(r, t)), r, "{w} × {h}");
      }
      assert_eq!((place(r, Turn::MirrorX), place(r, Turn::Half)), (r, r));
    }
    assert_eq!(place(Rect::new(0, 0, 13, 7), Turn::Right), Rect::new(3, -3, 7, 13));
  }

  /// spec: edit.turn
  #[test]
  fn the_states_that_do_not_turn_are_named_where_the_piece_has_them() {
    let map = Turned { states: same(), apart: vec![0, 2, 3, 9] };
    assert_eq!(apart(Turn::Right, &map, &piece()).as_deref().map(|s| s.split(':').next().unwrap()), Some("states 2 and 3 do not turn with it"));
    let one = Grid { w: 1, h: 1, cells: vec![9] };
    assert!(apart(Turn::MirrorX, &map, &one).is_some_and(|s| s.starts_with("state 9 does not mirror")));
    assert_eq!(apart(Turn::Right, &map, &Grid { w: 2, h: 1, cells: vec![0, 1] }), None, "none of them is in it");
  }
}
