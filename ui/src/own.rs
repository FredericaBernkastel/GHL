//! Overlays of one's own, as functions of a build of one's own (ui/spec.html, Overlays: an overlay
//! of one's own). Each is `Overlay::Custom` as the library has it: a function of the universe at
//! the frame's generation and of the view, run on the session's thread, that returns a layer of
//! marks (a rectangle of cells, a kind and a number each) and the lines of its legend. Every one
//! listed here gets a lamp in the console's island "Own", a legend and a measured cost, like the
//! built-in ones; the marks are drawn in the overlay's colour, by their number where they have
//! one. To add one, push it onto the list and build the program again, for example:
//!
//! ```ignore
//! v.push(BuiltOverlay {
//!   name: "Live cells per tile".into(),
//!   f: Arc::new(|u, view| {
//!     let rect = view.rect();
//!     let marks = u
//!       .cell_tiles(rect)
//!       .iter()
//!       .map(|t| {
//!         let mut cells = vec![0u8; 64 * 64];
//!         u.read_region(ghl::Rect::new(t.x, t.y, 64, 64), &mut cells);
//!         let live = cells.iter().filter(|&&c| c != 0).count() as u64;
//!         Mark { rect: ghl::Rect::new(t.x, t.y, 64, 64), kind: 0, value: live }
//!       })
//!       .collect();
//!     Layer { name: String::new(), marks, text: vec!["live cells per tile of plain cells".into()], ..Default::default() }
//!   }),
//! });
//! ```

use ghl_ui::app::overlays::BuiltOverlay;

/// The overlays of this build: none, as shipped.
pub fn overlays() -> Vec<BuiltOverlay> {
  Vec::new()
}
