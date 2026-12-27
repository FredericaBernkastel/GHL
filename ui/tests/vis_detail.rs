//! The steps of detail of a visual (ui/spec.html, Visuals, in general: a layout for every size): what
//! is kept from one step to the next keeps its colour and its place; and the pieces the drawings are
//! made of, which cut a number too long for its room to the digits that tell it apart.

use crate::common;

use std::{collections::HashMap, time::Duration};

use common::{e2e::*, vis::*, *};
use egui::{pos2, vec2, Pos2, Rect};
use ghl_ui::{
  app::visuals::VisDraw,
  app::{Command, PanelCmd},
  compose::{
    chrome::FaceId,
    vis::{self, marks::Thing, table_rows, tail, KvRow, Pen, Td},
  },
  vis::VisId,
};

fn built() -> Vec<VisId> {
  ghl_ui::vis::ALL.iter().map(|i| i.id).filter(|&v| ghl_ui::app::visuals::fetches(v)).collect()
}

/// A flat rectangle's colour as the eye has it on the panel's dark: its light left out.
type Rgb = [f32; 3];

fn near(a: Rgb, b: Rgb) -> bool {
  a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.02)
}

/// Where a mark is, and the colour drawn there.
type Mark = (Rect, Option<Rgb>);

/// What a visual draws at a step: its marks by what they stand for and what they say it is, with
/// where they are and the colour drawn there; and its keys, by their first words.
struct Step {
  marks: HashMap<(Thing, String), Mark>,
  keys: Vec<(String, Rgb)>,
}

fn drawn_step(h: &mut H, d: &VisDraw, step: usize) -> Step {
  let size = d.id.info().steps[step];
  let d = VisDraw { rect: Rect::from_min_size(pos2(100.0, 100.0), size), step, corner: None, head: 100.0 + size.x, ..d.clone() };
  with_pen(h, |pen| {
    pen.ask_beside(4096);
    pen.note_plain();
    pen.words = Some(Vec::new());
    vis::draw_body(pen, &d);
    let white = 0.5 / 1024.0;
    let ppp = pen.ppp;
    let rect = |q: &vis::VQuad| Rect::from_min_size(pos2(q.rect[0], q.rect[1]) / ppp, vec2(q.rect[2], q.rect[3]) / ppp);
    let rgb = |q: &vis::VQuad| [q.color[0], q.color[1], q.color[2]];
    let (plain, quads) = (pen.plain_marks().to_vec(), pen.quads().to_vec());
    let words = pen.words.take().unwrap();
    let mut marks = HashMap::new();
    // (at the last step, of its picture: the tables at its sides name the same things again)
    let mid = pen.wide.map(|w| w.mid.expand(2.0));
    for m in pen.answers() {
      let Some(t) = m.thing else { continue };
      let c = m.rect.center();
      if mid.is_some_and(|r| !r.contains(c)) {
        continue;
      }
      // (the last flat rectangle drawn over its middle that carries something; letters and icons have
      // colours of their own)
      let at = (0..quads.len()).rev().find(|&i| rect(&quads[i]).contains(c) && !plain.iter().any(|p| p.contains(&i)));
      let colour = at.map(|i| &quads[i]).filter(|q| q.uv[0] == white && q.color[3] > 0.9).map(rgb);
      marks.entry((t, m.reading.name.clone())).or_insert((m.rect, colour));
    }
    let mut keys = Vec::new();
    for (t, at, _) in &words {
      let q = plain.iter().flat_map(|r| r.clone()).map(|i| &quads[i]).find(|q| {
        let r = rect(q);
        (at.x - 6.0 - r.max.x).abs() <= 2.0 && r.max.y > at.y - 12.0 && r.min.y < at.y + 2.0 && r.width() <= 10.5 && r.width() >= 1.5
      });
      if let Some(q) = q {
        keys.push((t.clone(), rgb(q)));
      }
    }
    Step { marks, keys }
  })
}

/// spec: vis.detail
#[test]
fn a_mark_kept_from_one_step_to_the_next_keeps_its_colour_and_its_place() {
  let mut a = squares_on_cells(&[]);
  a.cursor = Some((WORD.x + 6, WORD.y));
  let (mut h, _rs) = harness(a);
  h.run_steps(2);
  let (mut wrong, mut kept, mut coloured, mut keyed) = (Vec::new(), 0, 0, 0);
  for v in built() {
    if h.state().app.vis_disabled(v).is_some() {
      continue;
    }
    let a = &mut h.state_mut().app;
    open(a, v);
    a.apply(Command::Panel(PanelCmd::Button(ghl_ui::board::PanelId::Vis(v), "max")));
    wait(a, Duration::from_secs(30), |a, _| drawn(a, v).is_some_and(|d| d.got.is_some())).unwrap_or_else(|| panic!("{}'s data", v.name()));
    for _ in 0..4 {
      a.session.settle();
      a.tick(a.now + 0.02);
    }
    let d = drawn(a, v).unwrap();
    let steps: Vec<Step> = (0..4).map(|s| drawn_step(&mut h, &d, s)).collect();
    for (k, w) in steps.windows(2).enumerate() {
      let at = format!("{} from step {k} to {}", v.name(), k + 1);
      // the keys: a colour's name says the same colour
      for (t, c) in &w[0].keys {
        for (_, o) in w[1].keys.iter().filter(|o| o.0 == *t) {
          keyed += 1;
          if !near(*c, *o) {
            wrong.push(format!("{at}: \"{t}\" is keyed {c:?}, then {o:?}"));
          }
        }
      }
      // the marks of the same thing, said to be the same
      let both: Vec<(&(Thing, String), &Mark, &Mark)> = w[0].marks.iter().filter_map(|(t, a)| Some((t, a, w[1].marks.get(t)?))).collect();
      kept += both.len();
      for (t, a, b) in &both {
        if let (Some(ca), Some(cb)) = (a.1, b.1) {
          coloured += 1;
          if !near(ca, cb) {
            wrong.push(format!("{at}: {t:?} is drawn {ca:?}, then {cb:?}"));
          }
        }
      }
      // and on the same side of one another: what is left of another, or over it, stays so (each
      // against some of the others); the rows of the gates run down their columns and on in the next,
      // and the pictures of the universes along their rows, as words do, however many there are to one
      if matches!(v, VisId::GateRows | VisId::Universes) {
        let read = |s: &Step| {
          let mut first: HashMap<usize, Rect> = HashMap::new();
          for ((t, _), (r, _)) in &s.marks {
            let (Thing::Gate(g) | Thing::Case(g)) = t else { continue };
            let e = first.entry(*g).or_insert(*r);
            if r.min.x < e.min.x {
              *e = *r;
            }
          }
          let mut of: Vec<(i32, i32, usize)> = first
            .into_iter()
            .map(|(g, r)| {
              let (x, y) = (r.min.x.round() as i32, r.min.y.round() as i32);
              if v == VisId::Universes {
                (y, x, g)
              } else {
                (x, y, g)
              }
            })
            .collect();
          of.sort_unstable();
          of.into_iter().map(|t| t.2).collect::<Vec<usize>>()
        };
        if v == VisId::Universes {
          // (the first step has those there is room for)
          let (a, b) = (read(&w[0]), read(&w[1]));
          let both: Vec<usize> = b.iter().copied().filter(|g| a.contains(g)).collect();
          assert!(k == 0 || a == both, "{at}: {a:?}, then {both:?}");
          continue;
        }
        for s in w {
          let of = read(s);
          assert!(of.windows(2).all(|p| p[0] < p[1]), "{at}: {of:?}");
        }
        continue;
      }
      // (the suite's cases stand side by side, their ratio up; at the last step a line each with its
      // name, as the paper has them, the ratio across; at the first there is the ratio alone, across)
      let lies = |step: usize, p: Pos2| match (v, step) {
        (VisId::Suite, 0) => pos2(0.0, -p.x),
        (VisId::Suite, 3) => pos2(p.y, -p.x),
        _ => p,
      };
      // (marks of one picture: a visual of several draws each at a scale of its own)
      let role = |t: &(Thing, String)| match t.0 {
        Thing::Gate(_) => String::new(),
        _ => t.1.chars().filter(|c| !c.is_ascii_digit()).collect::<String>(),
      };
      let (mut turned, mut pairs) = (0, 0);
      for (i, x) in both.iter().enumerate() {
        for y in both.iter().skip(i + 1).step_by(1 + both.len() / 40).filter(|y| role(x.0) == role(y.0)) {
          pairs += 2;
          let ((x0, x1), (y0, y1)) = ((lies(k, x.1 .0.center()), lies(k + 1, x.2 .0.center())), (lies(k, y.1 .0.center()), lies(k + 1, y.2 .0.center())));
          for (p, q) in [(x0.x - y0.x, x1.x - y1.x), (x0.y - y0.y, x1.y - y1.y)] {
            if p.abs() > 3.0 && q.abs() > 3.0 && p.signum() != q.signum() {
              turned += 1;
            }
          }
        }
      }
      // (a network is laid out again for a picture of another shape: two gates of a column may stand
      // the other way round)
      let may = if matches!(v, VisId::Network | VisId::WireShare) { pairs / 30 } else { 0 };
      if turned > may {
        wrong.push(format!("{at}: {turned} of {pairs} pairs of marks changed sides"));
      }
    }
    h.state_mut().app.apply(Command::Panel(PanelCmd::Button(ghl_ui::board::PanelId::Vis(v), "close")));
  }
  println!("{kept} marks kept, {coloured} with a colour, {keyed} keys");
  assert!(kept > 500 && coloured > 100 && keyed > 5, "guard: {kept} marks kept, {coloured} with a colour, {keyed} keys");
  assert!(wrong.is_empty(), "{} changed:\n{}", wrong.len(), wrong.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
}

// ---- the pieces ----------------------------------------------------------------------------------------

#[test]
fn a_number_too_long_is_cut_to_its_last_digits_each_number_of_a_text_alone() {
  assert_eq!(tail("34,359,738,431", 3), "…431");
  assert_eq!(tail("34,359,738,431", 4), "…8,431");
  assert_eq!(tail("34,359,738,431", 11), "34,359,738,431", "as many as it has");
  assert_eq!(tail("-68719476736", 5), "-…76736", "its sign kept");
  assert_eq!(tail("x -68719476736–-68719476705, y 12", 4), "x -…6736–-…6705, y 12");
  assert_eq!(tail("no number", 1), "no number");
  assert_eq!(tail("", 3), "");
  assert_eq!(tail("7", 1), "7");
  assert_eq!(tail("of 1,024, all", 2), "of …24, all", "a comma after a number is the text's");
}

#[test]
fn a_table_has_as_many_rows_as_stand_over_its_foot_and_one_at_the_least() {
  // (its heads take 17, a row 17.8)
  assert_eq!(table_rows(0.0, 17.0 + 3.0 * 17.8 + 0.1, 0.0), 3);
  assert_eq!(table_rows(0.0, 17.0 + 3.0 * 17.8 - 0.1, 0.0), 2);
  assert_eq!(table_rows(100.0, 100.0 + 17.0 + 5.0 * 17.8 + 30.1, 30.0), 5);
  assert_eq!(table_rows(100.0, 60.0, 30.0), 1);
}

/// The runs `draw` writes: their words and where each ends.
fn runs(h: &mut H, draw: impl FnOnce(&mut Pen)) -> Vec<(String, f32, f32)> {
  with_pen(h, |pen| {
    pen.words = Some(Vec::new());
    draw(pen);
    pen.words.take().unwrap().into_iter().map(|(t, at, w)| (t, at.x, at.x + w)).collect()
  })
}

fn window() -> H {
  let (mut h, _rs) = harness(app());
  h.run_steps(1);
  h
}

#[test]
fn words_with_a_number_are_cut_to_the_room_they_have() {
  let mut h = window();
  with_pen(&mut h, |pen| {
    let t = "y -34359738368";
    let whole = pen.width(FaceId::VisCapNum, t, 0.0);
    assert_eq!(pen.cut_to(FaceId::VisCapNum, t, whole), t);
    let mut digits = 99;
    for w in (10..whole as i32).rev().step_by(4) {
      let c = pen.cut_to(FaceId::VisCapNum, t, w as f32);
      let n = c.chars().filter(char::is_ascii_digit).count();
      assert!(c.starts_with("y -…") && n <= digits && t.ends_with(c.rsplit('…').next().unwrap()), "{c} at {w}");
      // (as many digits as the room holds; one where it holds none)
      assert!(pen.width(FaceId::VisCapNum, &c, 0.0) <= w as f32 || n == 1, "{c} at {w}");
      digits = n;
    }
    assert_eq!(digits, 1);
  });
}

#[test]
fn a_value_too_long_for_its_row_stands_under_its_name_and_moves_what_follows() {
  let mut h = window();
  let far = "x -68,719,476,736 to -68,719,476,705, y 34,359,738,368";
  let mut short_h = 0.0;
  let short = runs(&mut h, |pen| short_h = pen.kv("cells", "12", None, 100.0, 50.0, 200.0));
  assert_eq!(short.len(), 2);
  assert!((short[1].2 - 300.0).abs() < 0.6, "at the right of its room: {short:?}");
  let mut long_h = 0.0;
  let long = runs(&mut h, |pen| long_h = pen.kv("cells", far, None, 100.0, 50.0, 200.0));
  assert!(long.len() >= 3, "{long:?}");
  assert!(long.iter().all(|r| r.1 >= 99.5 && r.2 <= 300.5), "within its room: {long:?}");
  assert!(long_h >= short_h + 15.0, "{long_h} after {short_h}");
  // in a list: the row under it is as far down as it is tall, and the column of numbers no wider
  let rows = [KvRow::Row("live cells", "7".into(), None), KvRow::Row("cells", far.into(), None), KvRow::Row("tiles it lies on", "4".into(), None)];
  let mut list_h = 0.0;
  let list = with_pen(&mut h, |pen| {
    pen.words = Some(Vec::new());
    list_h = pen.kv_list(&rows, 100.0, 50.0, 200.0);
    pen.words.take().unwrap()
  });
  let y = |t: &str| list.iter().find(|r| r.0 == t).unwrap_or_else(|| panic!("{t}: {list:?}")).1.y;
  assert!(y("4") - y("7") > 3.0 * 15.0, "{list:?}");
  assert!((y("4") - y("tiles it lies on")).abs() < 0.6 && (y("7") - y("live cells")).abs() < 0.6, "each name on its number's line: {list:?}");
  assert!(list.iter().all(|r| r.1.x >= 99.5 && r.1.x + r.2 <= 300.5), "{list:?}");
  assert!(y("4") <= 50.0 + list_h && list_h < 200.0, "{list_h}");
}

#[test]
fn a_table_of_far_places_is_cut_alike_in_every_row_until_it_fits() {
  let mut h = window();
  let rows: Vec<Vec<Td>> = (0..3).map(|k| vec![Td::place(format!("{}", 34_359_738_368i64 + k)), Td::place(format!("{}", -68_719_476_736i64 - 10 * k)), Td::num("4,096")]).collect();
  let head = ["from x", "y", "live"];
  let read = |r: usize| vis::marks::Reading::of(format!("row {r}"), "of a table");
  let wide = runs(&mut h, |pen| {
    pen.table(&head, &rows, &[], (0.0, 0.0, 400.0), &|_| None, &read);
  });
  assert!(wide.iter().any(|r| r.0.contains("34359738370")), "whole where there is room: {wide:?}");
  let narrow = runs(&mut h, |pen| {
    pen.table(&head, &rows, &[], (0.0, 0.0, 150.0), &|_| None, &read);
  });
  assert!(narrow.iter().all(|r| r.2 <= 150.5), "{narrow:?}");
  // (the words' face has the ellipsis, the numbers' the digits after it)
  let cut: Vec<&str> = narrow.windows(2).filter(|r| r[0].0.ends_with('…')).map(|r| r[1].0.as_str()).collect();
  assert_eq!(cut.len(), 6, "every place of both columns: {narrow:?}");
  assert!(cut.iter().all(|c| c.len() == cut[0].len() && c.len() >= 3), "alike: {cut:?}");
  assert!(cut.iter().any(|c| c.ends_with("370")) && cut.iter().any(|c| c.ends_with("756")), "the digits that tell them apart: {cut:?}");
  assert!(narrow.iter().any(|r| r.0 == "4,096"), "a count is never cut: {narrow:?}");
}
