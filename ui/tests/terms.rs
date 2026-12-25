//! The glossary held to the documents it is from (ui/spec.html, Visuals, in general: every term a
//! visual uses, defined in the paper's words).

use crate::common;

use std::{path::Path, time::Duration};

use common::{e2e::*, vis::*, *};
use ghl_ui::{
  app::{
    overlays::Ov,
    pages::{Field, Section},
    Command, PanelCmd,
  },
  layout::PanelId,
  terms::{self, Among, TERMS},
};

/// spec: vis.terms
#[test]
fn every_terms_definition_is_from_words_that_stand_in_the_paper() {
  let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the repository");
  for t in TERMS {
    let (doc, words) = t.said;
    let text = std::fs::read_to_string(root.join(doc)).unwrap_or_else(|e| panic!("{doc}: {e}"));
    assert!(text.contains(words), "{} ({:?}): {doc} does not say \"{words}\"", t.name, t.among);
    assert!(t.means.ends_with('.') && t.means.len() < 260, "{}: a definition is a sentence or three: {}", t.name, t.means);
  }
  assert!(TERMS.iter().filter(|t| t.said.0 == "paper.md").count() >= 20 && TERMS.iter().any(|t| t.among == Among::Gpu), "guard: they are the paper's");
}

/// spec: vis.terms
/// spec: overlay.legend
#[test]
fn an_overlays_legend_defines_its_terms_under_the_pointer_and_in_its_section_of_the_settings() {
  let mut a = squares_on_cells(&[]);
  a.apply(Command::act("overlay.tiles"));
  a.apply(Command::act("overlay.legend"));
  a.apply(Command::Panel(PanelCmd::Open(PanelId::Console)));
  wait(&mut a, Duration::from_secs(20), |_, f| !f.layers.is_empty()).expect("its layer");
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  // the words of the legend as they are drawn: the pointer is taken along each of their lines
  let marks = h.state().app.marks_of(Ov::Tiles);
  assert!(marks.len() >= 3, "guard: a part a mark: {marks:?}");
  let named: Vec<&str> = marks.iter().flat_map(|m| terms::find(m, Among::All)).map(|t| t.1.name).collect();
  assert!(named.contains(&"Tile") && named.contains(&"Strip"), "{named:?}");
  let parts: Vec<egui::Rect> = {
    use egui_kittest::kittest::Queryable;
    marks.iter().map(|m| h.get_by_label(m).rect()).collect()
  };
  assert!(parts.windows(2).all(|w| w[0].max.y <= w[1].min.y), "one under another: {parts:?}");
  let at = parts.iter().copied().reduce(|a, b| a.union(b)).expect("a part");
  let mut told = std::collections::BTreeMap::new();
  for r in &parts {
    let mut y = r.min.y + 6.0;
    while y < r.max.y {
      let mut x = r.min.x + 2.0;
      while x < r.max.x {
        hover(&mut h, egui::pos2(x, y));
        h.run_steps(1);
        if let Some((t, r)) = h.state().term {
          told.entry(t).or_insert((egui::pos2(x, y), r));
        }
        x += 9.0;
      }
      y += 12.0;
    }
  }
  for n in &named {
    let (from, tip) = told.get(n).unwrap_or_else(|| panic!("{n}: no definition under the pointer; {:?}", told.keys()));
    let size = h.state().app.size;
    assert!(!tip.contains(*from) && tip.min.x >= 0.0 && tip.max.x <= size.x && tip.min.y >= 0.0 && tip.max.y <= size.y, "{n}: {tip:?} for {from:?}");
  }
  assert!(told.keys().all(|t| named.contains(t)), "only the legend's own: {told:?}");
  // as a picture: the pointer on the strip's
  let (p, _) = told["Strip"];
  hover(&mut h, p);
  h.run_steps(2);
  pin_fetches(&mut h.state_mut().app);
  snapshot(&mut h, &rs, "legend_term");
  // off it, none
  hover(&mut h, egui::pos2(at.center().x, at.min.y - 120.0));
  h.run_steps(1);
  assert!(h.state().term.is_none());
  // by the keys: the same definitions in the overlay's own section
  let a = &h.state().app;
  let page = a.page(Section::Overlay(Ov::Tiles));
  for n in &named {
    let t = TERMS.iter().find(|t| t.name == *n && t.among == Among::All).unwrap();
    assert!(page.iter().any(|s| s.name == *n && s.about == t.means && s.field == Field::Note && s.group == "Its terms"), "{n}");
  }
}

/// spec: vis.terms
#[test]
fn the_overlays_that_are_visuals_speak_the_gpus_words() {
  let a = app();
  let f = a.session.frame();
  for (ov, wants) in [(Ov::Epoch, &["Dispatch", "GPU tile"][..]), (Ov::Cone, &["Dispatch"])] {
    let key = a.legend(ov, &f)[0].clone();
    let of = terms::find(&key, ov.among());
    for w in wants {
      let t = of.iter().find(|t| t.1.name == *w).unwrap_or_else(|| panic!("{ov:?}: {w} in \"{key}\": {:?}", of.iter().map(|t| t.1.name).collect::<Vec<_>>()));
      // (a dispatch is one thing to everyone; a tile of the GPU's grid is not one of plain cells)
      assert_eq!(t.1.among, if *w == "GPU tile" { Among::Gpu } else { Among::All }, "{ov:?}: {w}");
    }
    let page = a.page(Section::Overlay(ov));
    assert!(page.iter().any(|s| s.group == "Its terms" && s.name == wants[0]), "{ov:?}");
  }
}
