//! A tree (`.k-tree`): rows of 24 hung on wires as a list's are, one down from the group that is open and a tap to each of its own.

use egui::{pos2, vec2, Align, Color32, Rect, Response, Role, Sense, Ui, WidgetInfo};
use std::ops::Range;

use crate::{
  changed_mark, face, found_text,
  icons::Icons,
  id_of,
  theme::{self, Ink},
  touch, Badge, Cut, Pen, Stand, Tint, Under,
};

/// A row of a tree.
pub const TREE_ROW: f32 = 24.0;
/// How far in each level is.
const LEVEL: f32 = 14.0;

/// What stands at the end of a row.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum End<'a> {
  #[default]
  None,
  /// a count, a file's rule
  Words(&'a str),
  /// how many matches it holds
  Found(usize),
  /// something in it is not as the program ships it
  Changed,
  /// so wide a room for what the caller writes there itself: a file's columns
  Room(f32),
}

/// A row of a tree.
#[derive(Clone, Copy, Debug, Default)]
pub struct Node<'a> {
  /// what a press on it does, in words; and its place among the rows, where two may be of one name
  pub name: &'a str,
  pub nth: usize,
  pub words: &'a str,
  pub depth: usize,
  /// whether it holds others, and whether they are shown
  pub can: bool,
  pub open: bool,
  pub icon: Option<&'a str>,
  /// a file's name: the mono face
  pub mono: bool,
  pub lit: &'a [Range<usize>],
  pub end: End<'a>,
  /// the one the place is at
  pub on: bool,
  /// what runs now: its tap lit warm
  pub live: bool,
  pub focus: bool,
}

/// The wires past each row of a tree: which of the levels' wires go on below it. From each row's depth, in their order.
pub fn wires(depths: impl DoubleEndedIterator<Item = usize>) -> Vec<u64> {
  let mut below = 0u64;
  let mut v: Vec<u64> = depths
    .rev()
    .map(|d| {
      let on = below;
      // above this row, its own level's wire goes on, and none deeper
      below = (below & ((1u64 << (d.min(62) + 1)) - 1)) | 1u64 << d.min(62);
      on
    })
    .collect();
  v.reverse();
  v
}

impl Node<'_> {
  /// It in `r`, its part of the tree's wires with it: `on` the levels whose wires go on below it ([`wires`]). Whether its words were cut short.
  pub fn show(&self, ui: &Ui, icons: &mut Icons, r: Rect, on: u64) -> (Response, bool) {
    let (resp, under) = touch(ui, r, id_of(ui, self.name).with(self.nth), Sense::click(), &Stand::default());
    let (chosen, name) = (self.on, self.name);
    resp.widget_info(|| WidgetInfo::selected(Role::TreeItem, true, chosen, name));
    let pen = Pen::of(ui);
    let mut over = pen.clone();
    if self.on {
      let (from, to, e) = if under == Under::Rest { (0.45, 0.14, pen.mix(Ink::glow(), 0.8)) } else { (0.6, 0.3, Color32::WHITE) };
      pen.falloff(r, Ink::chrome(), from, to);
      pen.v(r.max.x - 1.0, r.min.y, r.max.y, e);
      pen.h(r.max.x - 4.0, r.max.x, r.min.y, e);
      pen.h(r.max.x - 4.0, r.max.x, r.max.y - 1.0, e);
      pen.rect(Rect::from_min_size(r.min, vec2(3.0, r.height())), Ink::hot());
      over.on = pen.mix(Ink::chrome(), (from + to) / 2.0);
    } else if under != Under::Rest {
      over.on = pen.at(Ink::chrome(), "--k-s1");
      pen.rect(r, over.on);
    }
    // the wires: each level's that goes on past it, and its own down to its tap
    let d = self.depth;
    let wire = over.mix(Ink::chrome2(), 0.5);
    let (x0, top, mid) = (r.min.x, r.min.y, r.min.y + 12.0);
    let x_of = |k: usize| x0 + LEVEL * k as f32;
    for k in 1..=d {
      let goes_on = on >> k.min(62) & 1 == 1;
      if goes_on || k == d {
        over.v(x_of(k), top, if goes_on { r.max.y } else { mid + 1.0 }, wire);
      }
    }
    if d > 0 {
      let to = x_of(d)
        + if self.can {
          6.0
        } else if self.icon.is_some() {
          24.0
        } else {
          16.0
        };
      let ink = if self.live { Ink::hot() } else { wire };
      over.h(x_of(d), to, mid, ink);
      if self.live {
        over.dot(pos2(x_of(d) + 0.5, mid + 0.5), 2.2, ink);
      }
      if !self.can && self.icon.is_none() {
        over.dot(pos2(to + 1.5, mid + 0.5), 2.2, wire);
      }
    }
    if self.can && self.open && on >> (d + 1).min(62) & 1 == 1 {
      over.v(x_of(d + 1), mid + 6.0, r.max.y, wire);
    }
    let x = x0 + 8.0 + LEVEL * d as f32;
    if self.can {
      over.icon(icons, if self.open { "chevron-down" } else { "chevron-right" }, pos2(x, mid - 6.0), 12.0, Ink::ink3());
    }
    if let Some(i) = self.icon {
      over.icon(icons, i, pos2(x + 18.0, mid - 8.0), 16.0, Ink::holo2());
    }
    // what stands at its end, no more of the row than the name has, then the name in what that leaves
    // (without an icon there is no room for one: the name follows the chevron, or the point its wire ends in)
    let x = x + if self.icon.is_some() { 40.0 } else { 18.0 };
    let right = r.max.x - 10.0;
    let end = match self.end {
      End::None => right,
      End::Words(t) => over.text_in(right, Align::Max, (mid, 10.0), theme::job(t, face::cap(), Ink::ink3()), (right - x) / 2.0).0.min.x - 6.0,
      End::Found(n) => {
        let n = n.to_string();
        let b = Badge::new(&n, Tint::Cool);
        b.draw(&over, right - b.wide(&over.p), mid).min.x - 6.0
      }
      End::Changed => {
        changed_mark(&over, pos2(right - 3.5, mid), Ink::hot());
        right - 13.0
      }
      End::Room(w) => r.max.x - w,
    };
    let (font, ink) = match (self.mono, self.on) {
      (true, false) => (face::mono(), Ink::holo2()),
      (true, true) => (face::mono(), Ink::ink()),
      _ => (face::body(), Ink::ink()),
    };
    // (on a line as high as its size, as the drawing sets it)
    let (_, cut) = found_text(&over, x, (mid, font.size), self.words, font, ink, self.lit, end - x);
    if self.focus {
      crate::focus_ring(&over, r, Cut::NONE);
    }
    (resp, cut)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_levels_wire_goes_on_as_far_as_the_last_of_its_own() {
    // The program (0), Run (1), View (1), Light (1), its groups (2, 2), Scale (1), Panels (0)
    let w = wires([0, 1, 1, 1, 2, 2, 1, 0].into_iter());
    let on = |i: usize, k: usize| w[i] >> k & 1 == 1;
    assert!(on(0, 1), "a wire leaves the open group for its own");
    assert!(on(1, 1) && on(2, 1) && on(3, 1) && on(4, 1) && on(5, 1), "and goes on down to Scale");
    assert!(!on(6, 1), "which is its last");
    assert!(on(3, 2) && on(4, 2) && !on(5, 2), "Light's own wire ends at its second group");
    assert!(!on(7, 1), "nothing hangs from the last row");
  }
}
