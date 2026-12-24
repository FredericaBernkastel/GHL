//! The rule's table, a row a transition, and the rows the cells take (ui/spec.html, Visuals: the rule
//! as a circuit; `visrule.transitions`).

use crate::common::{self, faults};

use std::time::Duration;

use common::{e2e::*, vis::*, *};
use egui::vec2;
use ghl::rule::Next;
use ghl_ui::{
  app::{visuals::Fetch, App, AppConfig, Command, PanelCmd},
  board::PanelId,
  compose::vis::{self, marks::Thing},
  vis::{RowsData, RowsTaken, VisId},
};

const T: VisId = VisId::Transitions;

/// The cell of the drawing: x 564 of the word the drawings show, which takes six rows as a signal
/// passes (`ui/tools/vis/rule.js`).
const CELL: (i64, i64) = (564, 300);
/// The first cell of that word.
const WORD_AT: (i64, i64) = (544, 300);

fn soup(rule: &str) -> App {
  let mut a = App::new(AppConfig { size: vec2(1920.0, 1080.0), engines: ghl::Config::cpu(), settings: apart(vec2(1920.0, 1080.0)), ..Default::default() });
  a.apply(Command::value("file.soup", &format!("64 {rule} 7")));
  assert_eq!(a.doc.rule.name(), rule, "{:?}", a.message.as_ref().map(|m| m.text()));
  a
}

/// The rows counted, and the rows of the word's cells, both of the generation the session is at.
fn both(a: &mut App) -> (RowsData, RowsTaken) {
  let g = a.session.status().generation;
  wait(a, Duration::from_secs(30), |a, _| {
    let view = a.visuals.got.get(&Fetch::Rows).is_some_and(|d| d.generation == g);
    view && a.visuals.taken.as_ref().is_some_and(|t| t.generation == g)
  })
  .unwrap_or_else(|| panic!("the rows of generation {g}: {:?}", a.visuals.taken.as_ref().map(|t| t.generation)));
  let d = a.visuals.got[&Fetch::Rows].data.downcast_ref::<RowsData>().unwrap().clone();
  (d, (**a.visuals.taken.as_ref().unwrap()).clone())
}

/// The state at every cell of a rectangle, as the engine has it.
fn read(a: &App, r: ghl::Rect) -> Vec<u8> {
  a.session.with(move |u| {
    let mut out = vec![0; (r.w * r.h) as usize];
    u.read_region(r, &mut out);
    out
  })
}

/// The rows the cells in view take, each as the table gives it for the cells as they lie, and the word's cells one
/// generation on as their rows say, for three generations: how many neighbourhoods were told apart in the last.
fn rows_are_the_engines(a: &mut App, rule: &str, rows: Option<usize>) -> u64 {
  if drawn(a, T).is_none() {
    open(a, T);
  }
  // (what is kept of a rule is known by the rule itself: the app's is the engine's)
  let engines = a.session.with(|u| u.rule());
  assert!(ghl_ui::app::visuals::the_same(&a.doc.rule, &engines), "{rule}");
  a.cursor = Some((20, 20));
  let mut kinds = 0;
  for turn in 0..3 {
    let (view, k) = both(a);
    kinds = view.kinds;
    let t = k.table.clone().unwrap_or_else(|| panic!("{rule} has a table"));
    assert_eq!(t.rows.len(), view.counts.len(), "{rule}: a count a row");
    if let Some(n) = rows {
      assert_eq!(t.rows.len(), n, "{rule}");
    }
    assert_eq!((k.x0, k.y, k.cell), (0, 20, 20), "{rule}: of the cursor's cell");
    // every cell in view, by the library's answer for the cells as the engine holds them
    let ring = ghl::Rect::new(view.x - 1, view.y - 1, view.w as u64 + 2, view.h as u64 + 2);
    let now = read(a, ring);
    let at = |x: i64, y: i64| now[((y - ring.y) * ring.w as i64 + x - ring.x) as usize];
    let row = |x: i64, y: i64| {
      let cells: Vec<u8> = t.order().iter().map(|p| at(x + p.offset().0 as i64, y + p.offset().1 as i64)).collect();
      (t.row_of(&cells), cells)
    };
    let (mut counts, mut none) = (vec![0u64; t.rows.len()], 0);
    for y in view.y..view.y + view.h as i64 {
      for x in view.x..view.x + view.w as i64 {
        match row(x, y).0 {
          Some(r) => counts[r] += 1,
          None => none += 1,
        }
      }
    }
    assert_eq!((&view.counts, view.none), (&counts, none), "{rule}, {turn}: the rows the cells in view take");
    assert!(counts.iter().sum::<u64>() > 100, "guard: {rule}: rows are taken");
    // and one generation on: the state its row gives, or where no row holds a cell, its own
    let of: Vec<(Option<usize>, Vec<u8>)> = (0..32).map(|i| row(k.x0 + i, k.y)).collect();
    assert_eq!(k.rows, of.iter().map(|o| o.0.map(|r| r as u32)).collect::<Vec<_>>(), "{rule}: the word's cells");
    let g = view.generation;
    a.apply(Command::act("run.step"));
    wait(a, Duration::from_secs(20), |_, f| f.generation == g + 1).expect("stepped");
    let next = read(a, ghl::Rect::new(k.x0, k.y, 32, 1));
    for (i, (r, cells)) in of.iter().enumerate() {
      match r.map(|r| t.rows[r].next) {
        None => assert_eq!(next[i], cells[0], "{rule}: cell {i}, held by no row, stays"),
        Some(Next::State(s)) => assert_eq!(next[i], s, "{rule}: cell {i}"),
        Some(Next::Same(p)) => assert_eq!(next[i], cells[t.taken(cells).unwrap().at[p] as usize], "{rule}: cell {i}: the state where the row's variable lies"),
      }
    }
    assert_eq!(k.before.last().unwrap().3, next[k.cell], "{rule}: the next state the visual shows");
  }
  kinds
}

/// spec: visrule.transitions
#[test]
fn a_row_a_transition_and_the_one_a_cell_takes_gives_the_state_the_engine_gives_it() {
  for (rule, rows) in [("JvN29", Some(102)), ("Hutton32", None), ("Langtons-Loops", None), ("WireWorld", None)] {
    rows_are_the_engines(&mut soup(rule), rule, rows);
  }
}

/// A table that takes its neighbours in any order: every set of them is one, and has the row they have as they lie.
///
/// spec: visrule.transitions
#[test]
fn a_table_of_neighbours_in_any_order_gives_each_cell_the_row_it_has_as_it_lies() {
  let vars: String = "bcdefg".chars().map(|v| format!("var {v}=a\n")).collect();
  let table =
    "0,1,1,2,0,0,0,0,0,3\n0,1,2,a,b,0,0,0,0,1\n0,3,3,3,a,b,c,d,e,2\n1,2,2,a,b,c,d,e,f,4\n2,3,a,b,c,d,e,f,g,0\n3,4,4,a,b,c,d,e,f,1\n4,0,0,0,a,b,c,d,e,2\n4,1,1,1,1,a,b,c,d,3\n";
  let rule = format!("@RULE AnyOrder\n@TABLE\nn_states:5\nneighborhood:Moore\nsymmetries:permute\nvar a={{0,1,2,3,4}}\n{vars}{table}");
  scratch("AnyOrder.rule", rule.as_bytes());
  // (a soup of its five states, from a generator of its own)
  let mut r = 7u32;
  let cells: String = (0..64 * 64)
    .map(|i| {
      r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
      let s = [".", "A", "B", "C", "D"][(r >> 24) as usize % 5];
      if i % 64 == 63 {
        format!("{s}$")
      } else {
        s.to_string()
      }
    })
    .collect();
  let path = scratch("any-order.rle", format!("x = 64, y = 64, rule = AnyOrder\n{cells}!\n").as_bytes());
  let size = vec2(1920.0, 1080.0);
  let mut a = App::new(AppConfig { open: Some(path), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  assert_eq!(a.doc.rule.name(), "AnyOrder", "{:?}", a.message.as_ref().map(|m| m.text()));
  let kinds = rows_are_the_engines(&mut a, "AnyOrder", Some(8));
  // (five states of the cell, and 495 sets of eight neighbours of five)
  assert!(kinds > 100 && kinds <= 5 * 495, "{kinds} told apart");
}

/// A person edits a rule's table and reads the pattern again: the rule has its name still, and the rows are those its
/// file has now, though every neighbourhood was met under the ones before.
///
/// spec: visrule.transitions
/// spec: file.reload
#[test]
fn a_table_edited_and_read_again_under_its_name_marks_the_rows_it_has_now() {
  let file = |rows: &str| format!("@RULE Reread\n@TABLE\nn_states:3\nneighborhood:vonNeumann\nsymmetries:rotate4\nvar a={{0,1,2}}\nvar b=a\nvar c=a\nvar d=a\n{rows}");
  scratch("Reread.rule", file("0,1,0,0,0,1\n0,2,a,b,c,2\n1,a,b,c,d,2\n2,a,b,c,d,0\n").as_bytes());
  let mut r = 11u32;
  let cells: Vec<String> = (0..64)
    .map(|_| {
      let mut row = String::new();
      for _ in 0..64 {
        r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        row.push([b'.', b'A', b'B'][(r >> 24) as usize % 3] as char);
      }
      row
    })
    .collect();
  let path = scratch("reread.rle", format!("x = 64, y = 64, rule = Reread\n{}!\n", cells.join("$")).as_bytes());
  let size = vec2(1920.0, 1080.0);
  let mut a = App::new(AppConfig { open: Some(path), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  rows_are_the_engines(&mut a, "Reread", Some(4));
  // the same rows the other way round, and one more
  scratch("Reread.rule", file("2,a,b,c,d,0\n1,1,1,a,b,1\n1,a,b,c,d,2\n0,2,a,b,c,2\n0,1,0,0,0,1\n").as_bytes());
  a.apply(Command::act("file.reload"));
  wait(&mut a, Duration::from_secs(20), |a, f| f.generation == 0 && a.doc.rule.transitions().is_some_and(|t| t.rows.len() == 5)).expect("read again");
  rows_are_the_engines(&mut a, "Reread", Some(5));
}

/// A table with symmetries holds a neighbourhood turned too: each neighbour then stands under the position of
/// the row it lies on, which may have its state, and a bound variable's new state is that cell's.
///
/// spec: visrule.transitions
#[test]
fn neighbours_in_any_order_are_one_key_and_only_where_the_table_takes_them_so() {
  use ghl_ui::app::vis_table::{any_order, key};
  let table = |symmetries: &str| {
    let name = format!("any_{symmetries}");
    let text = format!("@RULE {name}\n@TABLE\nn_states:3\nneighborhood:vonNeumann\nsymmetries:{symmetries}\nvar a={{0,1,2}}\nvar b=a\n0,1,2,a,b,1\n");
    ghl::Rule::load(scratch(&format!("{name}.rule"), text.as_bytes())).expect("a rule").transitions().expect("its table")
  };
  let of = |c: [u8; 5]| {
    let mut k = [0u8; 9];
    k[..5].copy_from_slice(&c);
    k
  };
  let t = table("permute");
  assert!(any_order(&t));
  let (one, other) = ([0, 2, 0, 1, 0], [0, 0, 1, 0, 2]);
  assert_eq!(key(&t, of(one)), key(&t, of(other)));
  // (which the table's own answer allows, and the cell itself is not one of them)
  assert_eq!((t.row_of(&one), t.row_of(&other)), (Some(0), Some(0)));
  assert_ne!(key(&t, of([2, 0, 0, 1, 0])), key(&t, of(one)));
  for s in ["none", "rotate4", "rotate4reflect"] {
    let t = table(s);
    assert!(!any_order(&t) && key(&t, of(one)) == of(one), "{s}");
  }
}

/// spec: visrule.transitions
#[test]
fn a_row_that_holds_a_cell_turned_has_each_neighbour_under_the_position_it_lies_on() {
  for rule in ["Langtons-Loops", "WireWorld"] {
    let mut a = soup(rule);
    open(&mut a, T);
    a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(T), "max")));
    let mut turned = 0;
    let mut seen = None;
    for x in 1..31 {
      a.cursor = Some((x, 20));
      wait(&mut a, Duration::from_secs(20), |a, _| a.visuals.taken.as_ref().is_some_and(|t| (t.x0 + t.cell as i64, t.y) == (x, 20))).expect("the cursor's");
      let k = a.visuals.taken.clone().unwrap();
      let t = k.table.clone().unwrap();
      let n = t.order().len();
      let around: Vec<u8> = t.order().iter().map(|p| read(&a, ghl::Rect::new(x + p.offset().0 as i64, 20 + p.offset().1 as i64, 1, 1))[0]).collect();
      let Some(r) = k.row() else {
        assert_eq!(k.at, None, "{rule}, x {x}: no row, and nothing lies on one");
        continue;
      };
      let at = k.at.expect("how it lies on its row");
      let mut places: Vec<u8> = at[..n].to_vec();
      let row = &t.rows[r];
      assert!((0..n).all(|p| row.cells[p].states.contains(around[at[p] as usize])), "{rule}, x {x}: {around:?} on row {r} as {at:?}");
      if let Next::Same(p) = row.next {
        assert_eq!(k.before.last().unwrap().3, around[at[p] as usize], "{rule}, x {x}: the bound variable's state");
      }
      if (0..n).any(|p| at[p] as usize != p) {
        turned += 1;
        seen = seen.or(Some((x, at, r)));
      }
      places.sort_unstable();
      assert_eq!(places, (0..n as u8).collect::<Vec<_>>(), "each place once, the cell itself its own");
      assert_eq!(at[0], 0);
    }
    assert!(turned >= 1, "guard: {rule}: {turned} of its cells lie turned");
    // as it is drawn: under a column of the table the cell that lies there, named by where it is
    let (x, at, r) = seen.unwrap();
    a.cursor = Some((x, 20));
    wait(&mut a, Duration::from_secs(20), |a, _| a.visuals.taken.as_ref().is_some_and(|t| t.x0 + t.cell as i64 == x)).expect("the cursor's");
    let t = a.visuals.taken.clone().unwrap().table.clone().unwrap();
    let (mut h, rs) = harness(a);
    h.run_steps(2);
    let d = drawn(&h.state().app, T).unwrap();
    let marks = with_pen(&mut h, |pen| {
      pen.ask_beside(1 << 20);
      vis::draw_body(pen, &d);
      pen.answers()
    });
    let places: Vec<(i64, i64)> = t.order().iter().map(|p| (x + p.offset().0 as i64, 20 + p.offset().1 as i64)).collect();
    let along: Vec<f32> = (0..places.len())
      .map(|p| {
        let (cx, cy) = places[at[p] as usize];
        let of: Vec<_> = marks.iter().filter(|m| m.thing == Some(Thing::Cell(cx, cy)) && !m.reading.name.ends_with("one generation on")).collect();
        assert_eq!(of.len(), 1, "{rule}: {of:?}");
        of[0].rect.min.x
      })
      .collect();
    assert!(along.windows(2).all(|w| w[0] < w[1]), "{rule}: under the row's positions in turn: {along:?}");
    let text = written(&mut h, T, vis::draw);
    assert!(text.contains(&format!("it lies on it | turned, by {}", t.symmetries)), "{text}");
    assert!(text.contains(&format!("the row it takes | {} |", ghl_ui::app::values::group(r as u64 + 1))), "{text}");
    if rule == "Langtons-Loops" {
      pin_fetches(&mut h.state_mut().app);
      h.state_mut().app.message = None;
      snapshot(&mut h, &rs, "vis_transitions_turned");
    }
  }
}

/// spec: visrule.transitions
#[test]
fn it_is_of_the_cell_under_the_cursor_the_pointer_or_its_lock_and_keeps_it_when_held() {
  let mut a = squares(&[T]);
  let cell = |a: &App| a.visuals.taken.as_ref().map(|t| (t.x0 + t.cell as i64, t.y));
  a.cursor = Some(CELL);
  wait(&mut a, Duration::from_secs(20), |a, _| cell(a) == Some(CELL)).expect("the cursor's");
  // along the word, and off it
  for to in [(565, 300), (575, 300), (576, 300), (560, 301)] {
    a.cursor = Some(to);
    wait(&mut a, Duration::from_secs(20), |a, _| cell(a) == Some(to)).unwrap_or_else(|| panic!("{to:?}: {:?}", cell(&a)));
  }
  // locked, it keeps its cell, which is framed in the viewport, one cell and not its word
  a.toggle_lock(vis(T));
  let l = a.lock_of(T).expect("locked");
  assert_eq!((l.x, l.y, l.w, l.h), (560, 301, 1, 1));
  a.cursor = Some((700, 310));
  run_for(&mut a, 0.3);
  assert_eq!(cell(&a), Some((560, 301)));
  a.toggle_lock(vis(T));
  wait(&mut a, Duration::from_secs(20), |a, _| cell(a) == Some((700, 310))).expect("let go, the cursor's again");
  // held still, the cell and its row stay whatever the cursor and the run do
  a.cursor = Some(CELL);
  wait(&mut a, Duration::from_secs(20), |a, _| cell(a) == Some(CELL)).expect("the cursor's");
  let was = a.visuals.taken.clone().unwrap();
  keys(&mut a, "fh");
  a.cursor = Some((566, 300));
  a.apply(Command::act("run.step"));
  run_for(&mut a, 0.4);
  let k = a.visuals.taken.clone().unwrap();
  assert_eq!((k.generation, k.x0, k.y, k.cell), (was.generation, was.x0, was.y, was.cell));
  keys(&mut a, "fh");
  wait(&mut a, Duration::from_secs(20), |a, _| cell(a) == Some((566, 300)) && a.visuals.taken.as_ref().unwrap().generation == was.generation + 1).expect("and goes on");
  // closed, nothing is counted for it any more
  a.apply(Command::Panel(PanelCmd::Button(vis(T), "close")));
  a.tick(a.now + 0.01);
  a.tick(a.now + 0.01);
  assert!(!a.visuals.fetching.contains(&Fetch::Rows) && a.visuals.taken.is_none());
}

/// spec: visrule.transitions
/// spec: vis.hover
#[test]
fn every_state_of_every_row_is_read_where_it_is_drawn_and_a_neighbour_is_picked() {
  let mut a = squares(&[T]);
  a.cursor = Some(WORD_AT);
  place(&mut a, T, 500.0, 80.0, vec2(900.0, 640.0));
  // a cell of the word that takes a row in this generation, and not at its end
  let (_, k) = both(&mut a);
  let i = (1..31).find(|&i| k.rows[i].is_some()).expect("a cell of the word takes a row");
  let cell = (k.x0 + i as i64, k.y);
  a.cursor = Some(cell);
  wait(&mut a, Duration::from_secs(20), |a, _| a.visuals.taken.as_ref().is_some_and(|t| t.cell == i)).expect("the cursor's");
  let (view, _) = both(&mut a);
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  let d = drawn(&h.state().app, T).unwrap();
  let k = d.taken.clone().unwrap();
  let t = k.table.clone().unwrap();
  let r = k.row().expect("the cell takes a row");
  let marks = with_pen(&mut h, |pen| {
    pen.ask_beside(1 << 20);
    vis::draw_body(pen, &d);
    pen.answers()
  });
  // a mark for every state each place of each row may have, one for what it gives, one for its bar
  let states: usize = t.rows.iter().flat_map(|r| &r.cells).map(|f| f.states.len()).sum();
  let of = |what: &str| marks.iter().filter(|m| m.reading.name.contains(what)).count();
  assert_eq!(of(" may have, in row "), states);
  assert_eq!(of("what row "), t.rows.len());
  assert_eq!(of("in view that take row "), t.rows.len());
  // the bar of the row the cell takes says its count
  let words = format!("in view that take row {}", ghl_ui::app::values::group(r as u64 + 1));
  let bar = marks.iter().find(|m| m.reading.name == words).unwrap();
  assert_eq!(bar.reading.value, format!("{} cells", ghl_ui::app::values::group(view.counts[r])));
  // under the pointer: a state in the row the cell takes, at the place it is drawn
  let north = t.rows[r].cells[1].states.iter().next().unwrap();
  let m = marks.iter().find(|m| m.reading.name == format!("one that its neighbour to the north may have, in row {}", r + 1)).unwrap();
  hover(&mut h, m.rect.center());
  let got = h.state().app.marks.read.clone().expect("read there").mark;
  assert_eq!((got.rect, &got.reading), (m.rect, &m.reading));
  assert!(got.reading.value.starts_with(&format!("state {north}")) || north == 0, "{:?}", got.reading);
  // the cell's neighbour to the east, picked, has the viewport's cursor
  let east = Thing::Cell(cell.0 + 1, cell.1);
  let at = marks.iter().find(|m| m.thing == Some(east)).expect("the neighbour drawn").rect.center();
  click_at(&mut h, at);
  assert_eq!(h.state().app.cursor, Some((cell.0 + 1, cell.1)));
}

/// spec: visrule.transitions
/// spec: vis.rules
#[test]
fn a_rule_without_a_table_says_how_it_is_given() {
  let mut a = soup("B3/S23");
  open(&mut a, T);
  a.cursor = Some((20, 20));
  wait(&mut a, Duration::from_secs(20), |a, _| a.visuals.taken.is_some()).expect("asked");
  let (mut h, _rs) = harness(a);
  h.run_steps(2);
  for size in [vec2(288.0, 104.0), vec2(420.0, 446.0), vec2(760.0, 520.0), vec2(1700.0, 900.0)] {
    let a = &mut h.state_mut().app;
    place(a, T, 100.0, 80.0, size);
    a.tick(a.now + 0.01);
    let life = h.state().app.doc.rule.clone();
    assert_eq!(h.state().app.empty_of(T).map(|e| e.why), Some(ghl_ui::nodata::NoData::no_transitions(&life)), "{size:?}");
    let d = drawn(&h.state().app, T).unwrap();
    assert_eq!(faults::faults(&mut h, &d, &format!("{size:?}")), Vec::<String>::new());
  }
  // in these words, each kind of rule in its own
  let said = |r: &ghl::Rule| ghl_ui::nodata::NoData::no_transitions(r).line();
  assert_eq!(said(&h.state().app.doc.rule), "No transition table. B3/S23 is given by its birth and survival counts");
  let tree = app_with(common::golly("Turmites/Highway2074575.rle")).doc.rule.clone();
  assert_eq!(said(&tree), "No transition table. AbsoluteTurmite_1N10S11S30N21W01N11S20E1 is given as a decision tree");
}

/// spec: visrule.transitions
/// spec: vis.detail
#[test]
fn transitions_at_its_steps_as_its_drawing_has_them() {
  for n in 0..4 {
    let size = vec2(2560.0, 1440.0);
    let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
    a.apply(Command::value("run.step-n", "20480"));
    wait(&mut a, Duration::from_secs(120), |a, f| a.long.is_none() && f.generation == 20480).expect("the drawings' generation");
    // the drawings' frame: the pattern's box with 64 free cells round it, whatever the view shows
    a.visuals.params.lock().unwrap().area = Some(ghl::Rect::new(-64, -64, 832, 576));
    open(&mut a, T);
    a.cursor = Some(CELL);
    if n < 3 {
      place(&mut a, T, 620.0, 120.0, T.info().steps[n]);
    } else {
      a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(T), "max")));
    }
    let step = a.layout.panels.iter().find(|p| p.id == PanelId::Vis(T)).map(|p| p.step).unwrap();
    assert_eq!(step, n, "the panel at the step its size fits");
    a.view.x = ghl_ui::app::view::Pos { c: -4000, f: 0.0 };
    a.send_view();
    let (view, k) = both(&mut a);
    if n == 0 {
      println!("view {} {} {} {}: none {}, row {:?}, count {:?}", view.x, view.y, view.w, view.h, view.none, k.row(), k.row().map(|r| view.counts[r]));
    }
    pin_fetches(&mut a);
    let (mut h, rs) = harness(a);
    h.run_steps(2);
    let d = drawn(&h.state().app, T).unwrap();
    assert_eq!(faults::faults(&mut h, &d, &format!("step {}", n + 1)), Vec::<String>::new());
    if n == 0 || n == 3 {
      assert_eq!(faults::at_every_size(&mut h, T, &format!("the data of step {}", n + 1)), Vec::<String>::new());
    }
    snapshot(&mut h, &rs, &format!("vis_transitions_step{}", n + 1));
  }
}
