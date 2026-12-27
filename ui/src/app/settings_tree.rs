//! The tree of the settings' groups (ui/spec.html, The settings window): the program, the panels, the visuals and the overlays, and theirs as
//! deep as the settings go; what of it is changed, and what a search finds in it.

use std::ops::Range;

use super::{
  pages::{Field, Section, Setting},
  *,
};
use crate::vis::VisId;

/// A place of the tree, and what its page shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spot {
  /// a head over others, with no settings of its own
  Head(&'static str),
  /// a section, all of it
  Page(Section),
  /// one group of a section's settings
  Group(Section, &'static str),
}

impl Spot {
  /// The section whose settings its page shows.
  pub fn section(self) -> Option<Section> {
    match self {
      Spot::Head(_) => None,
      Spot::Page(s) | Spot::Group(s, _) => Some(s),
    }
  }
}

/// A node of the tree. Those under it follow it, a level deeper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
  pub spot: Spot,
  pub name: &'static str,
  pub icon: Option<&'static str>,
  pub depth: usize,
}

/// A setting as the tree and a search see it.
#[derive(Clone, Debug, PartialEq)]
pub struct Leaf {
  /// what it is called on its page
  pub title: String,
  pub group: &'static str,
  /// it is not as the program ships it
  pub changed: bool,
  /// it can be set: a line that only says something cannot
  pub sets: bool,
  /// the key it is, by which a search finds it as well
  pub key: Option<String>,
  /// what else it is called: what a rule calls a state
  pub also: String,
}

impl Leaf {
  /// Whether the words of a search are in its name, or it is the key they write.
  fn has(&self, words: &str) -> bool {
    let words = words.trim();
    let is = |k: &String| k.eq_ignore_ascii_case(words) || words.len() > 1 && k.to_lowercase().contains(&words.to_lowercase());
    found_in(&self.title, words).is_some() || found_in(&self.also, words).is_some() || self.key.as_ref().is_some_and(is)
  }
}

/// A setting that has the words of a search in its name: its node, its section and its place in that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
  pub node: usize,
  pub section: Section,
  pub i: usize,
}

/// The tree with what stands in it now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tree {
  pub nodes: Vec<Node>,
  leaves: Vec<(Section, Vec<Leaf>)>,
}

/// The families of the visuals, as the drawings' groups have them, each by the first letters of its items.
const FAMILIES: [(&str, &str); 4] =
  [("visrule.", "The rule as a circuit"), ("vismemo.", "The recursion's memo"), ("viseng.", "The engines at work"), ("visres.", "The floor and the results")];

/// Every section with its place in the tree, but for the groups within one.
fn sections() -> Vec<Node> {
  let mut v = Vec::new();
  let mut put = |spot: Spot, name: &'static str, icon: Option<&'static str>, depth: usize| v.push(Node { spot, name, icon, depth });
  let page = |s: Section| (Spot::Page(s), s.name());
  put(Spot::Head("The program"), "The program", Some("sliders-horizontal"), 0);
  for (s, icon) in [
    (Section::Engines, None),
    (Section::Frames, None),
    (Section::Light, Some("sun")),
    (Section::Colours, Some("swatch-book")),
    (Section::Scale, None),
    (Section::Screen, None),
    (Section::Keys, Some("keyboard")),
    (Section::Look, Some("wand-sparkles")),
    (Section::Arrangements, Some("layout-dashboard")),
    (Section::Files, Some("folder")),
  ] {
    let (spot, name) = page(s);
    if s == Section::Frames {
      put(Spot::Head("View"), "View", None, 1);
      put(spot, name, icon, 2);
    } else {
      put(spot, name, icon, 1);
    }
  }
  let (spot, name) = page(Section::Panels);
  put(spot, name, Some("gauge"), 0);
  for s in Section::ALL.into_iter().filter(|s| matches!(s, Section::Panel(_))) {
    let (spot, name) = page(s);
    put(spot, name, None, 1);
  }
  let (spot, name) = page(Section::Visuals);
  put(spot, name, Some("chart-network"), 0);
  for (items, family) in FAMILIES {
    put(Spot::Head(family), family, None, 1);
    for i in crate::vis::ALL.iter().filter(|i| i.item.starts_with(items) && visuals::fetches(i.id)) {
      let (spot, name) = page(Section::Panel(PanelId::Vis(i.id)));
      put(spot, name, None, 2);
    }
  }
  let (spot, name) = page(Section::Overlays);
  put(spot, name, Some("layers"), 0);
  for s in Section::all().into_iter().filter(|s| matches!(s, Section::Overlay(_))) {
    let (spot, name) = page(s);
    put(spot, name, None, 1);
  }
  v
}

/// Where the words of a search stand in a name, whatever their case: every one of them, or none of them where one is missing.
pub fn found_in(name: &str, words: &str) -> Option<Vec<Range<usize>>> {
  let mut out: Vec<Range<usize>> = Vec::new();
  let mut any = false;
  for w in words.split_whitespace() {
    any = true;
    let w: Vec<char> = w.chars().flat_map(char::to_lowercase).collect();
    let at = |from: usize| -> Option<usize> {
      let mut left = &w[..];
      for (i, c) in name[from..].char_indices() {
        for l in c.to_lowercase() {
          if left.first() != Some(&l) {
            return None;
          }
          left = &left[1..];
        }
        if left.is_empty() {
          return Some(from + i + c.len_utf8());
        }
      }
      None
    };
    let mut hits = Vec::new();
    let mut from = 0;
    while let Some((i, end)) = name[from..].char_indices().find_map(|(i, _)| at(from + i).map(|e| (from + i, e))) {
      hits.push(i..end);
      from = end;
    }
    if hits.is_empty() {
      return None;
    }
    out.extend(hits);
  }
  out.sort_by_key(|r| (r.start, r.end));
  // (words that lie over one another are lit as one)
  let mut one: Vec<Range<usize>> = Vec::with_capacity(out.len());
  for r in out {
    match one.last_mut() {
      Some(l) if r.start <= l.end => l.end = l.end.max(r.end),
      _ => one.push(r),
    }
  }
  any.then_some(one)
}

impl Tree {
  /// The tree of `sections`, each section's groups under it where it has more than one and no sections of its own.
  fn of(sections: Vec<Node>, mut page: impl FnMut(Section) -> Vec<Leaf>) -> Tree {
    let mut t = Tree::default();
    for (k, n) in sections.iter().enumerate() {
      t.nodes.push(*n);
      let Spot::Page(s) = n.spot else { continue };
      let leaves = page(s);
      if sections.get(k + 1).is_none_or(|next| next.depth <= n.depth) {
        let mut groups: Vec<&'static str> = Vec::new();
        for l in leaves.iter().filter(|l| !l.group.is_empty()) {
          if !groups.contains(&l.group) {
            groups.push(l.group);
          }
        }
        if groups.len() > 1 {
          t.nodes.extend(groups.into_iter().map(|g| Node { spot: Spot::Group(s, g), name: g, icon: None, depth: n.depth + 1 }));
        }
      }
      t.leaves.push((s, leaves));
    }
    t
  }

  pub fn leaves(&self, s: Section) -> &[Leaf] {
    self.leaves.iter().find(|(o, _)| *o == s).map_or(&[], |(_, l)| l)
  }

  pub fn place(&self, spot: Spot) -> Option<usize> {
    self.nodes.iter().position(|n| n.spot == spot)
  }

  /// The nodes under one, all of them.
  pub fn under(&self, k: usize) -> Range<usize> {
    let d = self.nodes[k].depth;
    let end = self.nodes[k + 1..].iter().position(|n| n.depth <= d).map_or(self.nodes.len(), |i| k + 1 + i);
    k + 1..end
  }

  /// Those a level under it.
  pub fn kids(&self, k: usize) -> impl Iterator<Item = usize> + '_ {
    let d = self.nodes[k].depth + 1;
    self.under(k).filter(move |&i| self.nodes[i].depth == d)
  }

  /// The node it is under.
  pub fn parent(&self, k: usize) -> Option<usize> {
    let d = self.nodes[k].depth;
    self.nodes[..k].iter().rposition(|n| n.depth < d)
  }

  /// A node's own icon, or that of the nearest it is under that has one.
  pub fn icon(&self, k: usize) -> &'static str {
    let mut at = Some(k);
    while let Some(i) = at {
      if let Some(icon) = self.nodes[i].icon {
        return icon;
      }
      at = self.parent(i);
    }
    "settings"
  }

  /// The settings of a node and of all under it.
  pub fn all(&self, k: usize) -> impl Iterator<Item = &Leaf> {
    let own = match self.nodes[k].spot {
      Spot::Group(s, g) => Some((s, Some(g))),
      Spot::Page(s) => Some((s, None)),
      Spot::Head(_) => None,
    };
    let below = self.under(k).filter_map(|i| if let Spot::Page(s) = self.nodes[i].spot { Some((s, None)) } else { None });
    own.into_iter().chain(below).flat_map(|(s, g)| self.leaves(s).iter().filter(move |l| l.sets && g.is_none_or(|g| g == l.group)))
  }

  /// How many of all settings are not as the program ships them.
  pub fn changed(&self) -> usize {
    self.leaves.iter().flat_map(|(_, l)| l).filter(|l| l.changed).count()
  }

  /// Where a setting is shown: its group, where its section has groups of its own in the tree.
  pub fn spot_of(&self, s: Section, i: usize) -> Spot {
    let group = self.leaves(s).get(i).map(|l| Spot::Group(s, l.group));
    group.filter(|g| self.place(*g).is_some()).unwrap_or(Spot::Page(s))
  }

  /// The settings whose names have the words of a search, in the tree's order; of the changed ones alone where only those are shown.
  pub fn matches(&self, words: &str, only_changed: bool) -> Vec<Match> {
    if words.trim().is_empty() {
      return Vec::new();
    }
    let mut v = Vec::new();
    for n in &self.nodes {
      let Spot::Page(section) = n.spot else { continue };
      for (i, l) in self.leaves(section).iter().enumerate() {
        if l.sets && (l.changed || !only_changed) && l.has(words) {
          let node = self.place(self.spot_of(section, i)).expect("a section's place in the tree");
          v.push(Match { node, section, i });
        }
      }
    }
    // (a setting of no group stands on its section's own row, before the groups under it)
    v.sort_by_key(|m| m.node);
    v
  }
}

impl App {
  /// The tree with what stands in it now.
  pub fn settings_tree(&self) -> Tree {
    Tree::of(sections(), |s| {
      let leaf = |s: Setting| {
        let key = if let Field::Key(k) = &s.field { Some(k.key.clone()).filter(|k| !k.is_empty()) } else { None };
        let (sets, changed) = (s.sets(), s.shipped.is_some());
        let also = if matches!(s.field, Field::Colour(_)) && s.group.is_empty() { s.about.clone() } else { String::new() };
        Leaf { title: s.title().to_string(), group: s.group, changed, sets, key, also }
      };
      self.page(s).into_iter().map(leaf).collect()
    })
  }

  /// What a visual shows, in the specification's words, begun with a small letter.
  pub(super) fn visual_words(v: VisId) -> Option<String> {
    let title = crate::compose::kit::hive().lamps.iter().find(|l| l.key == v.item()).map(|l| l.title.as_str())?;
    let mut t = title.chars();
    t.next().map(|f| f.to_lowercase().chain(t).collect())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn small() -> Tree {
    let node = |spot, name, depth| Node { spot, name, icon: (depth == 0).then_some("sun"), depth };
    let sections = vec![
      node(Spot::Head("The program"), "The program", 0),
      node(Spot::Page(Section::Light), "Light", 1),
      node(Spot::Page(Section::Scale), "Scale", 1),
      node(Spot::Page(Section::Panels), "Panels", 0),
      node(Spot::Page(Section::Panel(PanelId::Dial)), "Dial", 1),
    ];
    let leaf = |title: &str, group, changed| Leaf { title: title.into(), group, changed, sets: true, key: None, also: String::new() };
    Tree::of(sections, |s| match s {
      Section::Light => vec![leaf("Which states glow", "What changed", true), leaf("Glow", "The instruments", false)],
      Section::Scale => vec![leaf("The lattice", "", false)],
      Section::Panels => vec![leaf("Where panels overlap", "Together", false), leaf("Edges", "Apart", false)],
      _ => vec![leaf("The needle glows", "", false), Leaf { sets: false, ..leaf("A glow of no use", "", false) }],
    })
  }

  #[test]
  fn a_sections_groups_are_in_the_tree_where_it_has_more_than_one_and_no_sections_of_its_own() {
    let t = small();
    let names: Vec<(&str, usize)> = t.nodes.iter().map(|n| (n.name, n.depth)).collect();
    assert_eq!(names, [("The program", 0), ("Light", 1), ("What changed", 2), ("The instruments", 2), ("Scale", 1), ("Panels", 0), ("Dial", 1)]);
    assert_eq!((t.under(0), t.under(1), t.under(5), t.under(6)), (1..5, 2..4, 6..7, 7..7));
    assert_eq!((t.kids(0).collect::<Vec<_>>(), t.parent(3), t.parent(0)), (vec![1, 4], Some(1), None));
    assert_eq!((t.icon(3), t.all(0).count(), t.all(2).count(), t.all(5).count(), t.changed()), ("sun", 3, 1, 3, 1));
    assert_eq!((t.spot_of(Section::Light, 1), t.spot_of(Section::Panels, 1)), (Spot::Group(Section::Light, "The instruments"), Spot::Page(Section::Panels)));
  }

  #[test]
  fn a_search_finds_names_in_the_trees_order_and_the_changed_ones_alone_where_asked() {
    let t = small();
    let at = |q: &str, only| t.matches(q, only).iter().map(|m| (t.nodes[m.node].name, m.i)).collect::<Vec<_>>();
    assert_eq!(at("glow", false), [("What changed", 0), ("The instruments", 1), ("Dial", 0)], "a line that sets nothing is not found");
    assert_eq!(at("GLOW states", false), [("What changed", 0)], "every word of it");
    assert_eq!(at("glow", true), [("What changed", 0)]);
    assert!(at("  ", false).is_empty() && at("nowhere", false).is_empty());
  }

  #[test]
  #[expect(clippy::single_range_in_vec_init, reason = "the one stretch found, not the numbers in it")]
  fn the_words_found_are_lit_wherever_they_stand_whatever_their_case() {
    assert_eq!(found_in("The wires that glow", "glow"), Some(vec![15..19]));
    assert_eq!(found_in("Glow, and glowing", "glow"), Some(vec![0..4, 10..14]));
    assert_eq!(found_in("The wires that glow", "glow wires"), Some(vec![4..9, 15..19]));
    assert_eq!(found_in("lanes", "la an"), Some(vec![0..3]), "words over one another are one");
    assert_eq!(found_in("32×32 Movie", "×32 m"), Some(vec![2..6, 7..8]), "signs of more than a byte");
    assert_eq!((found_in("Glow", "halo"), found_in("Glow", "")), (None, None));
  }

  #[test]
  fn every_section_is_in_the_tree_once() {
    let nodes = sections();
    for s in Section::all() {
      assert_eq!(nodes.iter().filter(|n| n.spot == Spot::Page(s)).count(), 1, "{s:?}");
    }
    let pages = nodes.iter().filter(|n| matches!(n.spot, Spot::Page(_))).count();
    assert_eq!(pages, Section::all().len(), "and nothing else is");
  }
}
