//! The visuals on any rule, any cells and at every size (ui/spec.html, Visuals, in general): what a
//! visual has no data for it says, and nothing it draws is laid out for another rule.

use crate::common::{self, faults, session};

use std::{sync::Arc, time::Duration};

use common::{e2e::*, vis::*, *};
use egui::vec2;
use faults::*;
use ghl_ui::{
  app::{
    vis_race::{Race, SesData, SesPoint},
    visuals::Fetch,
    App, AppConfig, Command, PanelCmd,
  },
  board::PanelId,
  compose::vis::{self, marks::Thing},
  vis::{ViewData, VisId, WordData},
};

fn word_rows(a: &App) -> usize {
  drawn(a, VisId::Word).and_then(|d| d.got).and_then(|g| g.data.downcast_ref::<WordData>().map(|d| d.up)).expect("Word's data")
}

/// spec: vis.detail
#[test]
fn word_maximized_from_its_smallest_size_is_drawn_at_once_with_the_data_it_has() {
  // at its smallest its data have no rows beside the word: the first frames maximized are drawn from
  // them, before those with the rows come
  let mut a = squares(&[VisId::Word]);
  place(&mut a, VisId::Word, 700.0, 80.0, VisId::Word.info().steps[0]);
  wait(&mut a, Duration::from_secs(10), |a, _| word_rows(a) == 0).expect("its data at its smallest");
  let small = drawn(&a, VisId::Word).expect("drawn").got;
  let (mut h, _rs) = harness(a);
  h.run_steps(2);
  h.state_mut().app.apply(Command::Panel(PanelCmd::Button(vis_id(VisId::Word), "max")));
  h.run_steps(1);
  let words = written(&mut h, VisId::Word, |pen, d| {
    assert_eq!(d.step, 3, "guard: at its last step");
    vis::draw_body(pen, &ghl_ui::app::visuals::VisDraw { got: small.clone(), ..d.clone() });
  });
  let words = words.replace(" | ", " ");
  assert!(words.contains("changes in the row above –") && words.contains("changes in the row below –"), "{words}");
  assert!(words.contains("cells that change 1") && words.contains("cells that stay 31"), "the word's own are known: {words}");
  // and then with them
  wait(&mut h.state_mut().app, Duration::from_secs(10), |a, _| word_rows(a) >= 5).expect("the rows beside it");
  h.run_steps(2);
  let words = written(&mut h, VisId::Word, vis::draw_body).replace(" | ", " ");
  assert!(!words.contains("changes in the row above –"), "{words}");
}

/// spec: vis.rules
#[test]
fn a_rule_with_no_network_has_dashes_for_what_only_a_network_tells() {
  let mut a = app_with(golly("Turmites/Highway2074575.rle"));
  a.apply(Command::value("run.step-n", "3000"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 3000).expect("stepped");
  let bb = a.session.with(|u| u.bounding_box()).unwrap();
  a.cursor = Some((bb.x + bb.w as i64 / 2, bb.y + bb.h as i64 / 2));
  let (mut h, _rs) = harness(a);
  open(&mut h.state_mut().app, VisId::Word);
  h.state_mut().app.apply(Command::Panel(PanelCmd::Button(vis_id(VisId::Word), "max")));
  wait(&mut h.state_mut().app, Duration::from_secs(10), |a, _| drawn(a, VisId::Word).is_some_and(|d| d.got.is_some()) && word_rows(a) >= 5).expect("its data");
  h.run_steps(2);
  let words = written(&mut h, VisId::Word, vis::draw_body).replace(" | ", " ");
  for w in ["cells that change –", "cells that stay –", "changes in the row above –", "this rule has no gate network"] {
    assert!(words.contains(w), "{w}: {words}");
  }
}

/// spec: vis.detail
#[test]
fn words_wrap_where_the_whole_line_no_longer_fits() {
  use ghl_ui::compose::{chrome::FaceId, vis::Pen};
  let (mut h, _rs) = harness(squares(&[]));
  h.run_steps(2);
  let w = h.state();
  let pen = Pen::new(&w.faces, 1.0, [1024.0, 1024.0], None, vis::Light::NONE, 0.0, &[]);
  let mut texts: Vec<String> = ghl_ui::terms::TERMS.iter().map(|t| t.means.to_string()).collect();
  texts.push("one\ntwo 1,024 x 2,048, 3.5 of 12,345.67; t0 = c1 and n4. 7 8 9 0".into());
  texts.push("  a  double  space, and a word_that_is_longer_than_any_line_it_could_stand_on 1".into());
  let mut lines = 0;
  for (words, nums) in [(FaceId::VisBody, FaceId::VisBodyNum), (FaceId::VisCap, FaceId::VisCapNum)] {
    for t in &texts {
      for width in (40..420).step_by(7).map(|v| v as f32) {
        // (each line as a whole measured, as it is drawn)
        let mut want: Vec<String> = Vec::new();
        for para in t.split('\n') {
          let mut cur: Option<String> = None;
          for word in para.split(' ') {
            match cur.as_mut() {
              Some(l) if pen.line_width(words, nums, &format!("{l} {word}")) <= width => *l += &format!(" {word}"),
              _ => {
                want.extend(cur.take());
                cur = Some(word.to_string());
              }
            }
          }
          want.extend(cur);
        }
        assert_eq!(pen.wrap(words, nums, t, width), want, "at {width}");
        lines += want.len();
      }
    }
  }
  assert!(lines > 5000, "guard: {lines}");
}

fn vis_id(v: VisId) -> PanelId {
  PanelId::Vis(v)
}

// ---- every rule, every size ------------------------------------------------------------------------

/// The visuals that are drawn.
fn built() -> Vec<VisId> {
  ghl_ui::vis::ALL.iter().map(|i| i.id).filter(|&v| ghl_ui::app::visuals::fetches(v)).collect()
}

/// Every visual over `h`'s universe at every size: what is wrong with each.
fn sweep(h: &mut H, what: &str) -> Vec<String> {
  sweep_of(h, what, &built(), 200)
}

/// The same of some of them; `least` sizes drawn in all.
fn sweep_of(h: &mut H, what: &str, visuals: &[VisId], least: usize) -> Vec<String> {
  h.run_steps(3);
  let mut wrong = Vec::new();
  let mut drawn_ones = 0;
  for &v in visuals {
    if h.state().app.vis_disabled(v).is_some() {
      continue;
    }
    open(&mut h.state_mut().app, v);
    for step in [0, 3] {
      // (data as the smallest step has them, and as the last has)
      let a = &mut h.state_mut().app;
      if step == 3 {
        a.apply(Command::Panel(PanelCmd::Button(vis_id(v), "max")));
      } else {
        place(a, v, 700.0, 80.0, v.info().steps[0]);
      }
      wait(a, Duration::from_secs(20), |a, _| drawn(a, v).is_some_and(|d| d.got.is_some())).unwrap_or_else(|| panic!("{what}: {}'s data", v.name()));
      for _ in 0..4 {
        a.session.settle();
        a.tick(a.now + 0.02);
      }
      wrong.extend(at_every_size(h, v, &format!("{what}, the data of step {}", step + 1)));
      drawn_ones += sizes(v).len();
    }
    h.state_mut().app.apply(Command::Panel(PanelCmd::Button(vis_id(v), "close")));
  }
  assert!(drawn_ones > least, "guard: {drawn_ones}");
  wrong
}

/// An app of `rule` with `cells` in it from `at`, some generations on.
fn over(rule: &str, cells: &[((i64, i64), u8)], generations: u64) -> App {
  over_at(1.0, rule, cells, generations)
}

/// The same on a display of `scale` pixels a point.
fn over_at(scale: f32, rule: &str, cells: &[((i64, i64), u8)], generations: u64) -> App {
  let size = vec2(1920.0, 1080.0);
  let mut a = App::new(AppConfig { size, scale, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  a.apply(Command::value("file.soup", &format!("64 {rule} 7")));
  assert_eq!(a.doc.rule.name(), rule, "{}", said(&a));
  if !cells.is_empty() {
    let v = cells.to_vec();
    a.session.with(move |u| {
      u.clear();
      u.set_cells(&v);
    });
  }
  if generations > 0 {
    a.apply(Command::value("run.step-n", &generations.to_string()));
    wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == generations).expect("stepped");
  }
  a
}

/// An app of a rule of one dimension, a table of the test's own beside its pattern (Wolfram's rule 110, a row stepped by
/// itself), some generations on.
fn over_one_row(size: egui::Vec2, generations: u64) -> App {
  let rule = "@RULE OneRow\n@TABLE\nn_states:2\nneighborhood:oneDimensional\nsymmetries:none\n0,0,1,1\n0,1,1,1\n1,1,1,0\n";
  scratch("OneRow.rule", rule.as_bytes());
  let row = |k: u32| (0..64u32).map(|i| if (i * 7 + k * 13) % 5 < 2 { 'A' } else { '.' }).collect::<String>();
  let cells: Vec<String> = (0..40).map(row).collect();
  let path = scratch("one-row.rle", format!("x = 64, y = 40, rule = OneRow\n{}!\n", cells.join("$")).as_bytes());
  let mut a = App::new(AppConfig { open: Some(path), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  assert_eq!(a.doc.rule.name(), "OneRow", "{}", said(&a));
  assert_eq!(a.doc.rule.neighbourhood(), ghl::Neighbourhood::OneDimensional);
  a.apply(Command::value("run.step-n", &generations.to_string()));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == generations).expect("stepped");
  a
}

/// The generation the visuals of the network say comes next is the one the engine then steps to, whatever the rule: of
/// the word and the rows about it, and of every cell in view by the network's outputs. A rule under which empty cells
/// are born and full ones die is two that alternate, as in Golly, each with a network of its own: what is drawn is the
/// one that steps the generation shown, and its name says so.
///
/// spec: visrule.word
/// spec: visrule.gate
/// spec: vis.rules
#[test]
fn what_the_network_computes_is_what_the_engine_steps_to_whatever_the_rule() {
  for rule in ["B3/S23", "B2/S013V", "B2/S34H", "WireWorld", "JvN29", "B0123478/S01234678", "B01367/S01"] {
    let mut a = over(rule, &[], 0);
    a.cursor = Some((20, 20));
    open(&mut a, VisId::Word);
    open(&mut a, VisId::Gate);
    let odd = a.doc.rule.alternates();
    let mut names = std::collections::HashSet::new();
    for g in 0..5u64 {
      a.session.settle();
      let of = |a: &App| {
        let word = a.visuals.got.get(&Fetch::Word).filter(|d| d.generation == g)?.data.downcast_ref::<WordData>().cloned()?;
        let view = a.visuals.got.get(&Fetch::View).filter(|d| d.generation == g)?.data.downcast_ref::<ViewData>().cloned()?;
        Some((word, view))
      };
      wait(&mut a, Duration::from_secs(20), |a, _| of(a).is_some()).unwrap_or_else(|| panic!("{rule}: the data of generation {g}"));
      let (word, view) = of(&a).unwrap();
      a.apply(Command::act("run.step"));
      a.session.settle();
      let cells = |a: &App, r: ghl::Rect| {
        a.session.with(move |u| {
          let mut c = vec![0u8; (r.w * r.h) as usize];
          u.read_region(r, &mut c);
          c
        })
      };
      let up = word.up as i64;
      let next = cells(&a, ghl::Rect::new(word.x0, word.y - up, 32, 2 * word.up as u64 + 1));
      assert!(word.next == next, "{rule}: the word of generation {g}, one generation on");
      let net = view.net.clone().unwrap_or_else(|| panic!("{rule}: its network"));
      let next = cells(&a, ghl::Rect::new(view.x, view.y, view.w as u64, view.h as u64));
      for (k, &s) in net.out.iter().enumerate() {
        let ones = next.iter().filter(|&&c| c >> k & 1 == 1).count() as u64;
        assert_eq!(view.counts[s], ones, "{rule}: the cells in view of generation {g} whose plane {k} is one next");
      }
      assert_eq!(word.net.as_ref().map(|n| n.rule.clone()), Some(net.rule.clone()), "{rule}: one network, in the word and in the view");
      assert_eq!(net.rule.contains("odd generations"), odd && g % 2 == 1, "{rule} at {g}: {}", net.rule);
      names.insert(net.rule.clone());
    }
    assert_eq!(names.len(), if odd { 2 } else { 1 }, "{names:?}");
  }
}

/// A run by single generations of a rule that alternates would have the visuals of the network draw the one network and
/// the other in turn: they pass over the odd generations while it goes on, a tenth of a second behind at the most as
/// ever, and are of the very generation where it stands.
///
/// spec: visrule.word
/// spec: vis.live
#[test]
fn a_run_of_a_rule_that_alternates_draws_one_of_its_networks_and_where_it_stands_the_one_of_that_generation() {
  let mut a = over("B01367/S01", &[], 0);
  a.cursor = Some((20, 20));
  open(&mut a, VisId::Network);
  open(&mut a, VisId::Gate);
  a.apply(Command::Ask(ghl_ui::app::Asked::PerSecond(5)));
  a.apply(Command::act("run.play"));
  let t = std::time::Instant::now();
  let base = a.now;
  let (mut word, mut view) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
  let mut last = 0;
  while t.elapsed() < Duration::from_secs(3) {
    a.tick(base + t.elapsed().as_secs_f64());
    for (f, seen) in [(Fetch::Word, &mut word), (Fetch::View, &mut view)] {
      if let Some(d) = a.visuals.got.get(&f) {
        seen.insert(d.generation);
      }
    }
    last = a.session.status().generation;
    std::thread::sleep(Duration::from_millis(4));
  }
  assert!(last > 60 && word.len() > 15 && view.len() > 15, "guard: generation {last}, {} words, {} views", word.len(), view.len());
  for seen in [&word, &view] {
    // (32 generations a second: with the last data a tenth of a second old, three generations, an odd one is taken, and on
    // a busy machine they are that old each time; one sooner than that is the other network drawn in its turn)
    let seen: Vec<u64> = seen.iter().copied().collect();
    let odd = seen.windows(2).filter(|w| w[1] % 2 == 1 && w[1] - w[0] < 3).count();
    assert!(odd * 10 <= seen.len(), "{odd} odd generations of {} too soon after the last: {seen:?}", seen.len());
  }
  // where it stands, at an odd generation too
  a.apply(Command::act("run.play"));
  a.session.settle();
  let mut g = a.session.status().generation;
  for step in [false, true, true] {
    if step {
      a.apply(Command::act("run.step"));
      g += 1;
    }
    wait(&mut a, Duration::from_secs(20), |a, _| [Fetch::Word, Fetch::View].iter().all(|f| a.visuals.got.get(f).is_some_and(|d| d.generation == g)))
      .unwrap_or_else(|| panic!("the data of generation {g}"));
  }
}

/// Bit-planes takes a bit in from a word beside the word only where the rule reads one: at each end of the word's own
/// row; of the rows above and below at both ends in Moore's neighbourhood, at the north-west and the south-east in the
/// hexagons', at none in von Neumann's; and a rule of one dimension has no row above or below at all. Its words say the
/// same, and so do the words dimmed at its last step.
///
/// spec: visrule.planes
/// spec: vis.rules
#[test]
fn bit_planes_takes_in_from_the_words_beside_only_what_the_rule_reads() {
  let own = [(0i64, -1i64), (0, 1)];
  let (moore, hexagons) = ([(-1, -1), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 1)], [(-1, -1), (0, -1), (0, 1), (1, 1)]);
  let round = "in a grid of hexagons";
  for (rule, ends, rows, words, says, term) in [
    ("B3/S23", &moore[..], 3, 9, "the corners the rows above and below", "the corners too"),
    ("Hutton32", &own[..], 3, 5, "the cell's own row moved by one cell: the square at each end", "touch its sides"),
    ("B2/S34H", &hexagons[..], 3, 7, "south-east the row below, north-west the row above: the square at an end", round),
    ("OneRow", &own[..], 1, 3, "the cell's own row moved by one cell: the square at each end", "the two cells beside it"),
  ] {
    let mut a = if rule == "OneRow" { over_one_row(vec2(1920.0, 1080.0), 6) } else { over(rule, &[], 6) };
    a.cursor = Some((20, 20));
    open(&mut a, VisId::BitPlanes);
    place(&mut a, VisId::BitPlanes, 100.0, 80.0, VisId::BitPlanes.info().steps[2]);
    wait(&mut a, Duration::from_secs(20), |a, _| drawn(a, VisId::BitPlanes).is_some_and(|d| d.got.is_some())).expect("its data");
    let (mut h, _rs) = harness(a);
    h.run_steps(2);
    let marks = |h: &mut H| {
      let d = drawn(&h.state().app, VisId::BitPlanes).unwrap();
      with_pen(h, |pen| {
        pen.ask_beside(100_000);
        vis::draw_body(pen, &d);
        pen.answers()
      })
    };
    // (the word of cells 0 to 31 in row 20)
    let at = marks(&mut h);
    let mut got: Vec<(i64, i64)> = Vec::new();
    for m in at.iter().filter(|m| m.reading.against.as_ref().is_some_and(|t| t.starts_with("the bit that comes in from the word beside it"))) {
      let Some(Thing::Cell(x, y)) = m.thing else { panic!("{rule}: {m:?}") };
      assert!(x == -1 || x == 32, "{rule}: {m:?}");
      got.push((y - 20, if x < 0 { -1 } else { 1 }));
      // the very cell's bit
      let state = h.state().app.session.with(move |u| {
        let mut c = [0u8];
        u.read_region(ghl::Rect::new(x, y, 1, 1), &mut c);
        c[0]
      });
      let plane: u32 = m.reading.name.split(' ').nth(1).unwrap().parse().unwrap();
      assert_eq!(m.reading.value, (state >> plane & 1).to_string(), "{rule}: {m:?}");
    }
    got.sort_unstable();
    got.dedup();
    assert_eq!(got, ends, "{rule}: the bits that come in");
    let text = written(&mut h, VisId::BitPlanes, vis::draw).replace(" | ", " ");
    assert!(text.contains(says), "{rule}: {text}");
    assert_eq!((text.contains("north n0"), text.contains("cell c0"), text.contains("south s0")), (rows == 3, true, rows == 3), "{rule}: {text}");
    // maximized: how many words of a plane it reads, and which are dimmed
    h.state_mut().app.apply(Command::Panel(PanelCmd::Button(vis_id(VisId::BitPlanes), "max")));
    h.run_steps(3);
    let text = written(&mut h, VisId::BitPlanes, vis::draw).replace(" | ", " ");
    let of = if h.state().app.doc.rule.network().is_some() { "of them the network reads" } else { "of them a cell's neighbours lie in" };
    assert!(text.contains(&format!("{of} {words}")), "{rule}: {of} {words}: {text}");
    assert_eq!(text.contains("the rule reads all nine"), words == 9, "{rule}");
    assert!(text.contains(term), "{rule}: {text}");
  }
}

/// spec: vis.rules
/// spec: vis.detail
#[test]
fn every_visual_keeps_to_its_panel_and_its_words_apart_whatever_the_rule_and_the_size() {
  // Life's two states, four of WireWorld's, von Neumann's 29 and Hutton's 32, eight on von Neumann's
  // neighbourhood, one evaluated without a network, and 256 states on Moore's; two states on von Neumann's
  // neighbourhood, whose table is smaller than a cache line, and on the hexagons'; one given as a tree; and two
  // under which empty cells are born, one inverted at every generation and one at every other
  let mut wrong = Vec::new();
  for (rule, generations) in [
    ("B3/S23", 20),
    ("WireWorld", 3),
    ("JvN29", 9),
    ("Hutton32", 9),
    ("Langtons-Loops", 5),
    ("Display256", 0),
    ("B2/S013V", 8),
    ("B2/S34H", 8),
    ("BriansBrain", 5),
    ("B0123478/S01234678", 6),
    ("B01367/S01", 7),
  ] {
    let mut a = over(rule, &[], generations);
    a.cursor = Some((20, 20));
    let (mut h, _rs) = harness(a);
    wrong.extend(sweep(&mut h, rule));
  }
  // and one of one dimension
  let mut a = over_one_row(vec2(1920.0, 1080.0), 6);
  a.cursor = Some((20, 20));
  let (mut h, _rs) = harness(a);
  wrong.extend(sweep(&mut h, "one row"));
  assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
}

/// The same on displays of other scales, as Windows sets them for a small or a fine one: a quarter more, half as much
/// again, twice. Letters and lines lie on whole pixels there, so that a line of words is not as wide as it is here.
///
/// spec: vis.detail
/// spec: vis.rules
#[test]
fn every_visual_is_whole_at_every_scale_of_the_display() {
  let mut wrong = Vec::new();
  for scale in [1.25, 1.5, 2.0] {
    for (rule, generations) in [("Hutton32", 9), ("B3/S23", 20)] {
      let mut a = over_at(scale, rule, &[], generations);
      a.cursor = Some((20, 20));
      let (mut h, _rs) = harness(a);
      assert_eq!(h.ctx.pixels_per_point(), scale);
      wrong.extend(sweep(&mut h, &format!("{rule} at {scale}")));
    }
  }
  assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
}

/// spec: vis.rules
#[test]
fn every_visual_is_whole_over_an_empty_word_a_full_one_and_cells_far_away() {
  let mut wrong = Vec::new();
  // nothing lives under the cursor
  let mut a = over("Hutton32", &[], 0);
  a.cursor = Some((1000, 1000));
  let (mut h, _rs) = harness(a);
  wrong.extend(sweep(&mut h, "an empty word"));
  // every cell of the word and about it lives, in the highest state
  let block: Vec<((i64, i64), u8)> = (-8..40).flat_map(|y| (-40..72).map(move |x| ((x, y), 31))).collect();
  let mut a = over("Hutton32", &block, 0);
  a.cursor = Some((5, 5));
  let (mut h, _rs) = harness(a);
  wrong.extend(sweep(&mut h, "a full word"));
  // cells as far as plain cells reach, with coordinates of eleven figures and a sign
  let (fx, fy) = (-(1i64 << 36) + 5, (1i64 << 35) + 3);
  let glider = [(1, 0), (2, 1), (0, 2), (1, 2), (2, 2)].map(|(x, y)| ((fx + x, fy + y), 1u8));
  let mut a = over("B3/S23", &glider, 0);
  a.cursor = Some((fx + 1, fy + 1));
  let (mut h, _rs) = harness(a);
  wrong.extend(sweep(&mut h, "far cells"));
  // and an empty universe
  let mut a = over("B3/S23", &[((0, 0), 1)], 2);
  a.cursor = Some((0, 0));
  let (mut h, _rs) = harness(a);
  wrong.extend(sweep(&mut h, "an empty universe"));
  assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
}

/// Sessions with what no universe of a few generations has, races held, rates and strides: the drawings' own, one
/// of a run near the end of the count, a slow one, and one left on for three days.
fn sessions() -> Vec<(&'static str, SesData)> {
  let base = session::drawings_session(45.0);
  assert!(base.log.held().count() > 10, "guard: races in it");
  let changed = |of: &dyn Fn(&mut SesPoint), race: &dyn Fn(&mut Race)| {
    let mut log = (*base.log).clone();
    log.points.iter_mut().for_each(of);
    for r in log.races.iter_mut() {
      let mut n = (**r).clone();
      race(&mut n);
      *r = Arc::new(n);
    }
    Arc::new(log)
  };
  // a run near the end of the count: every number of it as long as it comes
  let far = changed(
    &|p| {
      p.generation = p.generation.saturating_mul(1 << 38).min(1 << 61);
      p.rate *= 1e12;
      p.stride.0 = p.stride.0.saturating_mul(1 << 38);
      p.held += 1_000_000;
      p.changed += 100_000;
    },
    &|r| {
      r.rec.seq += 1_000_000;
      r.rec.from = r.rec.from.saturating_mul(1 << 38).min(1 << 61);
      r.rec.contenders.iter_mut().for_each(|c| c.generations = c.generations.saturating_mul(1 << 36));
    },
  );
  // a slow one: an engine that made no generation in the race, a rate under one a second
  let slow = changed(&|p| p.rate /= 1e6, &|r| r.rec.contenders.last_mut().expect("a contender").generations = 0);
  let days = changed(&|p| p.at *= 5760.0, &|r| r.at *= 5760.0);
  // the strip of the long run: its rasters up to the count's end, of a universe of 10^14 live cells
  let mut film = (*base.film).clone();
  assert!(!film.frames.is_empty(), "guard: rasters kept");
  let last = film.frames.last().expect("a raster").k;
  for f in film.frames.iter_mut() {
    f.k += 62 - last;
    f.generation = 1 << f.k;
    (f.seconds, f.population, f.stride) = (f.seconds * 1e6, f.population * 1_000_000_007, (1 << 60, f.stride.1 * 1e4));
  }
  [
    ("the drawings' session", base.log.clone(), base.film.clone()),
    ("a session of 2^61 generations", far, Arc::new(film)),
    ("a slow session", slow, base.film.clone()),
    ("a session of three days", days, base.film.clone()),
  ]
  .into_iter()
  .map(|(what, log, film)| (what, SesData { now: log.points.back().expect("a point").at, log, film, ..base.clone() }))
  .collect()
}

/// spec: vis.rules
#[test]
fn the_sessions_visuals_are_whole_with_races_in_it_whatever_their_numbers() {
  let mut wrong = Vec::new();
  for (what, s) in sessions() {
    let mut a = over("Hutton32", &[], 0);
    a.visuals.session_pin = Some(Arc::new(s));
    let (mut h, _rs) = harness(a);
    wrong.extend(sweep_of(&mut h, what, &[VisId::Holder, VisId::Races, VisId::Film, VisId::RunLengths], 100));
  }
  assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
}

/// The long session at the sizes of every step, as pictures to look at (`long_NAME_stepN.look.png`).
#[test]
#[ignore = "a look"]
fn session_looks() {
  let which = std::env::var("SESSION").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
  let (_, s) = sessions().into_iter().nth(which).expect("the long one, or another by its place");
  let mut a = over("Hutton32", &[], 0);
  a.visuals.session_pin = Some(Arc::new(s));
  let (mut h, rs) = harness(a);
  for v in [VisId::Holder, VisId::Races, VisId::Film] {
    open(&mut h.state_mut().app, v);
    for n in 0..4 {
      let app = &mut h.state_mut().app;
      if n < 3 {
        place(app, v, 700.0, 80.0, v.info().steps[n]);
      } else {
        app.apply(Command::Panel(PanelCmd::Button(vis_id(v), "max")));
      }
      h.run_steps(4);
      snapshot_panel(&mut h, &rs, vis_id(v), &format!("long_{}_step{}", v.item().rsplit('.').next().unwrap(), n + 1), false);
    }
    h.state_mut().app.apply(Command::Panel(PanelCmd::Button(vis_id(v), "close")));
  }
}

/// A soup of `rule` on a window of 2560 × 1440.
fn soup_of(rule: &str, generations: u64) -> App {
  let mut a = App::new(AppConfig { size: vec2(2560.0, 1440.0), engines: ghl::Config::cpu(), settings: apart(vec2(2560.0, 1440.0)), ..Default::default() });
  a.apply(Command::value("file.soup", &format!("64 {rule} 7")));
  if generations > 0 {
    a.apply(Command::value("run.step-n", &generations.to_string()));
    wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == generations).expect("stepped");
  }
  a
}

/// The rule's visuals side by side on `a`'s window of 2560 × 1440.
fn side_by_side(mut a: App) -> (H, egui_wgpu::RenderState) {
  a.cursor = Some((20, 20));
  for (v, x, y, w, h) in [
    (VisId::Word, 20.0, 80.0, 760.0, 470.0),
    (VisId::Paths, 20.0, 570.0, 760.0, 434.0),
    (VisId::Network, 20.0, 1024.0, 792.0, 280.0),
    (VisId::BitPlanes, 840.0, 80.0, 760.0, 560.0),
    (VisId::TableLoads, 840.0, 660.0, 760.0, 420.0),
    (VisId::Paths, 840.0, 1100.0, 420.0, 258.0),
    (VisId::Gate, 1640.0, 80.0, 420.0, 300.0),
    (VisId::WireShare, 1640.0, 400.0, 792.0, 280.0),
    (VisId::Selection, 1640.0, 700.0, 420.0, 300.0),
    (VisId::TableLoads, 1640.0, 1020.0, 288.0, 320.0),
    (VisId::GateRows, 2080.0, 80.0, 420.0, 300.0),
  ] {
    if a.vis_disabled(v).is_none() && a.visuals.got.is_empty() | true {
      if drawn(&a, v).is_none() {
        open(&mut a, v);
      }
      place(&mut a, v, x, y, vec2(w, h));
    }
  }
  pin_fetches(&mut a);
  let (mut h, rs) = harness(a);
  h.run_steps(4);
  let _ = settle_all(&mut h);
  (h, rs)
}

/// The same as a picture.
fn pictured(rule: &str, generations: u64, name: &str) {
  let (mut h, rs) = side_by_side(soup_of(rule, generations));
  snapshot(&mut h, &rs, name);
}

/// The same of the kinds of rule no picture is kept of, to be looked at: `cargo test --offline --test all -- --ignored
/// rule_looks` writes `target/tmp/snapshots/rule_*.look.png`.
#[test]
#[ignore = "writes pictures to look at"]
fn rule_looks() {
  for (rule, generations, name) in
    [("B2/S013V", 8, "four"), ("B2/S34H", 8, "hexagons"), ("BriansBrain", 5, "tree"), ("B0123478/S01234678", 6, "inverted"), ("B01367/S01", 7, "strobing")]
  {
    let (mut h, rs) = side_by_side(soup_of(rule, generations));
    look(&mut h, &rs, &format!("rule_{name}"));
  }
  let (mut h, rs) = side_by_side(over_one_row(vec2(2560.0, 1440.0), 6));
  look(&mut h, &rs, "rule_row");
}

/// The squares' visuals on displays of other scales, to be looked at: `cargo test --offline --test all -- --ignored
/// scale_looks` writes `target/tmp/snapshots/scale_*.look.png`.
#[test]
#[ignore = "writes pictures to look at"]
fn scale_looks() {
  for (scale, name) in [(1.25, "125"), (1.5, "150")] {
    let size = vec2(2560.0, 1440.0) / scale;
    let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, scale, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
    a.apply(Command::value("run.step-n", "2048"));
    wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 2048).expect("stepped");
    a.cursor = Some((544, 300));
    let k = 2560.0 / scale / 1707.0;
    for (v, x, y, w, h) in [
      (VisId::Word, 10.0, 60.0, 560.0, 330.0),
      (VisId::BitPlanes, 580.0, 60.0, 560.0, 400.0),
      (VisId::Network, 10.0, 400.0, 560.0, 260.0),
      (VisId::Selection, 1150.0, 90.0, 330.0, 220.0),
      (VisId::Floor, 580.0, 470.0, 560.0, 420.0),
      (VisId::MemoEntry, 1150.0, 400.0, 540.0, 360.0),
      (VisId::GpuCost, 10.0, 670.0, 560.0, 260.0),
      (VisId::Cost, 1150.0, 770.0, 540.0, 300.0),
    ] {
      open(&mut a, v);
      place(&mut a, v, x * k, y, vec2(w, h));
    }
    pin_fetches(&mut a);
    let (mut h, rs) = harness(a);
    h.run_steps(4);
    let _ = settle_all(&mut h);
    look(&mut h, &rs, &format!("scale_{name}"));
  }
}

fn settle_all(h: &mut H) -> bool {
  let a = &mut h.state_mut().app;
  let ok = wait(a, Duration::from_secs(20), |a, _| a.visual_draws().iter().all(|d| d.got.is_some())).is_some();
  h.run_steps(2);
  ok
}

/// spec: vis.rules
#[test]
fn looked_at_over_lifes_two_states_wireworlds_four_and_two_hundred_and_fifty_six() {
  pictured("B3/S23", 20, "rules_life");
  pictured("WireWorld", 0, "rules_wireworld");
  pictured("Display256", 0, "rules_display256");
}
