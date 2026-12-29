//! Regions: finite sets of cells, with the cells about them that a rule makes them read and be read
//! by (`README.md`, Section III-B).

use ca_rule::Neighbourhood;
use ghl::Rect;

/// A cell of the plane: `x` to the east and `y` to the south, as GHL has them.
pub type Cell = (i64, i64);

/// A finite set `D` of cells, with its two boundaries for a neighbourhood `N`.
///
/// Its cells and those of its boundaries are kept in reading order (row by row from the north, each
/// row from the west), none of them twice. A cell is known by its place in that order wherever the
/// states of a region are kept.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Region {
  neighbourhood: Neighbourhood,
  cells: Vec<Cell>,
  outer: Vec<Cell>,
  inner: Vec<Cell>,
}

/// Where a cell that a region reads lies: its place among the cells of the region, or among those of
/// the outer boundary.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Place {
  Inside(usize),
  Outside(usize),
}

impl Region {
  /// The region of these cells, in any order; a cell that is given twice counts once.
  ///
  /// # Panics
  ///
  /// If a cell lies at the very end of the coordinates, so that a neighbour of it has none.
  pub fn new(neighbourhood: Neighbourhood, cells: impl IntoIterator<Item = Cell>) -> Region {
    let cells = in_reading_order(cells.into_iter().collect());
    let (mut outer, mut inner) = (Vec::new(), Vec::new());
    for &cell in &cells {
      let read = neighbourhood.fields().iter().map(|&p| beside(cell, p.offset()));
      let outside = outer.len();
      outer.extend(read.filter(|&c| place(&cells, c).is_none()));
      if outer.len() > outside {
        inner.push(cell);
      }
    }
    Region { neighbourhood, cells, outer: in_reading_order(outer), inner }
  }

  /// The region of all cells of a rectangle.
  ///
  /// # Panics
  ///
  /// As [`Region::new`].
  pub fn rectangle(neighbourhood: Neighbourhood, rect: Rect) -> Region {
    Region::new(neighbourhood, (rect.y..rect.y1()).flat_map(|y| (rect.x..rect.x1()).map(move |x| (x, y))))
  }

  pub fn neighbourhood(&self) -> Neighbourhood {
    self.neighbourhood
  }

  /// The cells of `D`, in reading order.
  pub fn cells(&self) -> &[Cell] {
    &self.cells
  }

  /// The outer boundary `∂⁺D = (D + N) \ D`, in reading order: the cells outside `D` that `D` reads.
  pub fn outer_boundary(&self) -> &[Cell] {
    &self.outer
  }

  /// The inner boundary `∂⁻D`, in reading order: the cells of `D` with a neighbour outside it, which
  /// are the ones that the rest of the plane reads.
  pub fn inner_boundary(&self) -> &[Cell] {
    &self.inner
  }

  pub fn contains(&self, cell: Cell) -> bool {
    place(&self.cells, cell).is_some()
  }

  /// Where `cell` lies, if it is in the region or on its outer boundary.
  pub(crate) fn place(&self, cell: Cell) -> Option<Place> {
    place(&self.cells, cell).map(Place::Inside).or_else(|| place(&self.outer, cell).map(Place::Outside))
  }
}

/// The cell `offset` away from `cell`.
pub(crate) fn beside((x, y): Cell, (dx, dy): (i32, i32)) -> Cell {
  let at = |a: i64, d: i32| a.checked_add(i64::from(d)).unwrap_or_else(|| panic!("the cell ({x}, {y}) has a neighbour outside the coordinates"));
  (at(x, dx), at(y, dy))
}

fn reading_order(&(x, y): &Cell) -> (i64, i64) {
  (y, x)
}

fn in_reading_order(mut cells: Vec<Cell>) -> Vec<Cell> {
  cells.sort_unstable_by_key(reading_order);
  cells.dedup();
  cells
}

/// The place of `cell` among `cells`, which are in reading order.
fn place(cells: &[Cell], cell: Cell) -> Option<usize> {
  cells.binary_search_by_key(&reading_order(&cell), reading_order).ok()
}

#[cfg(test)]
mod tests {
  use super::*;

  // plan: machine.region
  #[test]
  fn one_cell_reads_its_neighbours_and_is_read_by_them() {
    let one = Region::new(Neighbourhood::VonNeumann, [(5, 7)]);
    assert_eq!(one.outer_boundary(), [(5, 6), (4, 7), (6, 7), (5, 8)]);
    assert_eq!(one.inner_boundary(), [(5, 7)]);
    assert_eq!(Region::new(Neighbourhood::Moore, [(5, 7)]).outer_boundary().len(), 8);
    assert_eq!(Region::new(Neighbourhood::OneDimensional, [(5, 7)]).outer_boundary(), [(4, 7), (6, 7)]);
  }

  // plan: machine.region
  #[test]
  fn a_hole_belongs_to_the_outer_boundary() {
    // a ring of eight cells about one that is not in the region
    let ring = Region::new(Neighbourhood::VonNeumann, (0..9).map(|i| (i % 3, i / 3)).filter(|&c| c != (1, 1)));
    assert!(ring.outer_boundary().contains(&(1, 1)) && !ring.contains((1, 1)));
    assert_eq!(ring.outer_boundary().len(), 13);
    // on this neighbourhood every cell of the ring has a neighbour outside
    assert_eq!(ring.inner_boundary(), ring.cells());
  }

  // plan: machine.region
  #[test]
  fn order_and_repetition_do_not_matter() {
    let there = [(0, 0), (1, 0), (0, 1), (3, -2)];
    let back = [(3, -2), (0, 1), (1, 0), (0, 0), (1, 0)];
    assert_eq!(Region::new(Neighbourhood::Moore, there), Region::new(Neighbourhood::Moore, back));
    assert_eq!(Region::new(Neighbourhood::Moore, there).cells(), [(3, -2), (0, 0), (1, 0), (0, 1)]);
  }

  // plan: machine.region
  #[test]
  fn a_rectangle_is_its_cells() {
    let rect = Region::rectangle(Neighbourhood::VonNeumann, Rect::new(-1, 2, 4, 3));
    assert_eq!(rect.cells().len(), 12);
    assert_eq!((rect.cells()[0], rect.cells()[11]), ((-1, 2), (2, 4)));
    assert_eq!(rect.outer_boundary().len(), 14);
    assert_eq!(rect.inner_boundary().len(), 10);
    assert_eq!(Region::rectangle(Neighbourhood::Moore, Rect::new(0, 0, 0, 5)).outer_boundary(), []);
  }

  // plan: machine.region
  /// The boundaries against their definitions, cell by cell, on sets with holes and islands.
  #[test]
  fn boundaries_are_as_defined() {
    let mut seed = 7u64;
    for neighbourhood in [Neighbourhood::VonNeumann, Neighbourhood::Moore, Neighbourhood::Hexagonal, Neighbourhood::OneDimensional] {
      for _ in 0..50 {
        let all = || (-1..9).flat_map(|y| (-1..9).map(move |x| (x, y)));
        let region = Region::new(
          neighbourhood,
          all().filter(|&(x, y)| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (0..8).contains(&x) && (0..8).contains(&y) && seed >> 63 == 1
          }),
        );
        let reads = |z: Cell| neighbourhood.fields().iter().map(move |p| beside(z, p.offset()));
        let outer: Vec<Cell> = all().filter(|&z| !region.contains(z) && region.cells().iter().any(|&c| reads(c).any(|r| r == z))).collect();
        let inner: Vec<Cell> = all().filter(|&z| region.contains(z) && reads(z).any(|r| !region.contains(r))).collect();
        assert_eq!((region.outer_boundary(), region.inner_boundary()), (&outer[..], &inner[..]), "{neighbourhood:?}: {:?}", region.cells());
      }
    }
  }
}
