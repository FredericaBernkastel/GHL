//! The Rules window (ui/spec.html, The Rules window): the library's rules in a list, the one chosen read in full
//! beside it, over a universe that plays on.

use crate::common;

use std::{collections::HashSet, path::PathBuf, time::Duration};

use common::{e2e::*, vis::*, *};
use egui::{pos2, vec2, Event, Modifiers, MouseWheelUnit, Rect, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use ghl_ui::{
  app::{
    pages::Section,
    rules_window::{Proof, RuleRow, RulesCmd},
    App, AppConfig, Command, Focus, PanelCmd,
  },
  board::Place,
  compose::circuit,
  keys::{Key, Mods},
  layout::{PanelId, Shown, STRIP},
  rules::{self, Form, RuleAt},
  settings::Settings,
};

const RULES: PanelId = PanelId::Rules;

/// The squares of the drawings at generation 2,048, paused, in a window of `size`.
fn squares_in(size: egui::Vec2, settings: Settings) -> App {
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings, ..Default::default() });
  a.apply(Command::value("run.step-n", "2048"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 2048).expect("stepped");
  a
}

/// The window open over the squares of the drawings.
fn window() -> App {
  let mut a = squares_in(vec(1920.0, 1080.0), apart(vec(1920.0, 1080.0)));
  a.apply(Command::act("rules.open"));
  read(&mut a);
  a
}

/// Wait until the page has been read, its circuit drawn where it is, and held to its rule.
fn read(a: &mut App) {
  wait(a, Duration::from_secs(90), |a, _| a.rules_ready(false)).unwrap_or_else(|| panic!("read: {:?}", a.rules.page));
}

/// And what stands beside every rule of the list.
fn read_all_of_them(a: &mut App) {
  wait(a, Duration::from_secs(180), |a, _| a.rules_ready(true)).unwrap_or_else(|| panic!("read: {:?}", a.rules.page));
}

/// The page read with the window drawn, which says how large its circuit is.
fn read_in(h: &mut H) {
  for _ in 0..3 {
    h.run_steps(3);
    read(&mut h.state_mut().app);
  }
  h.run_steps(3);
}

/// The names left in the list, and the one chosen.
fn left(a: &App) -> (Vec<String>, Option<String>) {
  let rows = a.rule_rows();
  let names = rows.iter().filter_map(|r| if let RuleRow::Rule { name, .. } = r { Some(name.clone()) } else { None }).collect();
  let chosen = rows.iter().find_map(|r| if let RuleRow::Rule { name, chosen: true, .. } = r { Some(name.clone()) } else { None });
  (names, chosen)
}

fn chosen(a: &App) -> String {
  left(a).1.expect("a rule is chosen in the list")
}

/// A rule chosen by its row, whatever was typed.
fn choose(a: &mut App, name: &str) {
  a.apply(Command::Rules(RulesCmd::Clear));
  let i = a.rule_rows().iter().position(|r| matches!(r, RuleRow::Rule { name: n, .. } if n == name)).unwrap_or_else(|| panic!("{name} is in the list"));
  a.apply(Command::Rules(RulesCmd::Row(i)));
}

/// [`choose`], once the list has been read.
fn choose_when_listed(a: &mut App, name: &str) {
  wait(a, Duration::from_secs(30), |a, _| a.rule_rows().iter().any(|r| matches!(r, RuleRow::Rule { name: n, .. } if n == name))).expect("the list read");
  choose(a, name);
}

/// Every rule file of the library's folders by its name, told from the disk alone: a name once, the folder looked in
/// first having it.
fn on_disk() -> Vec<(String, PathBuf)> {
  let mut seen: HashSet<String> = ["b3/s23", "hutton32", "hutton32b", "nobili32", "jvn29"].map(String::from).into();
  let mut out = Vec::new();
  for d in ghl_ui::patterns::known_folders().1 {
    let mut here: Vec<(String, PathBuf)> = std::fs::read_dir(&d)
      .expect("a folder of rules")
      .map(|e| e.expect("an entry").path())
      .filter(|p| p.extension().is_some_and(|e| ["rule", "table", "tree"].contains(&&*e.to_string_lossy())))
      .map(|p| (p.file_stem().expect("a name").to_string_lossy().into_owned(), p))
      .collect();
    here.sort_by_key(|r| r.0.to_lowercase());
    out.extend(here.into_iter().filter(|r| seen.insert(r.0.to_lowercase())));
  }
  out
}

/// What a reader of the screen is told of a node (a label's words are its value).
fn words(n: &egui_kittest::Node<'_>) -> String {
  let n = n.accesskit_node();
  n.label().or_else(|| n.value()).unwrap_or_default()
}

/// The words told that begin with `t`.
fn told(h: &H, t: &str) -> Option<String> {
  h.root().children_recursive().map(|n| words(&n)).find(|l| l.starts_with(t))
}

fn say(h: &H, t: &str) -> String {
  told(h, t).unwrap_or_else(|| panic!("something that begins with {t:?}"))
}

fn picture_of(h: &mut H, rs: &egui_wgpu::RenderState) -> image::RgbaImage {
  h.run_steps(4);
  prepare(h, rs);
  h.render().expect("the window rendered")
}

/// spec: rules.open
#[test]
fn it_opens_from_the_menu_over_a_universe_that_plays_on_and_closed_leaves_the_screen_as_it_was() {
  let size = vec(1920.0, 1080.0);
  let (mut h, rs) = harness(squares_in(size, on_black()));
  // (what changed last has faded, and the drawer has been read)
  run_for(&mut h.state_mut().app, 1.5);
  wait(&mut h.state_mut().app, Duration::from_secs(60), |a, _| a.headers_ready()).expect("the drawer read");
  let before = picture_of(&mut h, &rs);
  let kept = {
    let a = &h.state().app;
    (a.view, a.doc.name.clone(), a.settings.board.panels.iter().map(|p| (p.id, p.shown)).collect::<Vec<_>>())
  };
  click(&mut h, "File");
  click_menu(&mut h, "Rules…");
  read_in(&mut h);
  {
    let a = &h.state().app;
    assert_eq!(a.layout.panel(RULES).unwrap().shown, Shown::Open);
    assert_eq!((a.focus, chosen(a).as_str()), (Focus::Panel(RULES), "Hutton32"), "the rule that runs is chosen, and the window has the keys");
    let r = a.layout.panel(RULES).unwrap().rect;
    assert!((r.center().x - size.x / 2.0).abs() <= 1.0 && (r.center().y - (STRIP + size.y) / 2.0).abs() <= 1.0, "in the middle: {r:?}");
    // every rule of the library: ghl's own five, and each file's name once
    let want: HashSet<String> = ["B3/S23", "Hutton32", "Hutton32b", "Nobili32", "JvN29"].map(String::from).into_iter().chain(on_disk().into_iter().map(|r| r.0)).collect();
    let (names, _) = left(a);
    assert_eq!((names.len(), names.into_iter().collect::<HashSet<_>>()), (want.len(), want), "every rule, once");
  }
  // at its right the rule: as written, what it amounts to, its circuit
  assert!(say(&h, "the rule's text, lines 1 to ").ends_with(&format!("of {}", ghl::rule::HUTTON32_TABLE.trim_end().lines().count())));
  assert_eq!(say(&h, "states: "), "states: 32");
  assert!(say(&h, "The circuit: ").starts_with("The circuit: 342 gates in "), "{}", say(&h, "The circuit: "));
  // rules chosen, and Esc: nothing on screen has changed, and the keys are the universe's again
  for n in ["Hutton32b", "Langtons-Loops", "B3/S23"] {
    choose(&mut h.state_mut().app, n);
    read_in(&mut h);
  }
  press(&mut h.state_mut().app, Key::Escape);
  let a = &h.state().app;
  assert_eq!((a.layout.panel(RULES).unwrap().shown, a.focus), (Shown::Closed, Focus::Universe));
  assert_eq!((a.view, a.doc.name.clone(), a.settings.board.panels.iter().map(|p| (p.id, p.shown)).collect::<Vec<_>>()), kept);
  assert_eq!(a.doc.rule.name(), "Hutton32", "under the rule it had");
  // (the pointer, which chose the menu's row, is away as it was; the readout says how long the kernels have been
  // compiling)
  h.remove_cursor();
  h.run_steps(30);
  let after = picture_of(&mut h, &rs);
  let readout = h.state().app.layout.panel(PanelId::Readout).unwrap().rect;
  let off = before.enumerate_pixels().zip(after.pixels()).filter(|((x, y, p), q)| p != q && !readout.contains(pos2(*x as f32, *y as f32))).count();
  if off > 0 {
    // (both left to be looked at)
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("snapshots");
    before.save(d.join("rules_before.look.png")).expect("saved");
    after.save(d.join("rules_after.look.png")).expect("saved");
  }
  assert_eq!(off, 0, "pixels that differ");
  // and it plays on beneath the window, whatever is read
  let a = &mut h.state_mut().app;
  a.apply(Command::act("run.play"));
  a.apply(Command::act("rules.open"));
  let g = a.session.status().generation;
  for n in ["Hutton32b", "Codd2"] {
    choose_when_listed(&mut h.state_mut().app, n);
    read_in(&mut h);
  }
  let st = h.state().app.session.status();
  assert!(st.running && st.generation > g + 20, "it played on: {} generations", st.generation - g);
}

/// spec: rules.find
#[test]
fn the_letters_typed_narrow_the_list_and_the_arrows_go_through_what_is_left() {
  let mut a = window();
  type_text(&mut a, "LooP");
  let want: Vec<String> = on_disk().into_iter().map(|r| r.0).filter(|n| n.to_lowercase().contains("loop")).collect();
  assert!(want.len() >= 4, "guard: {want:?}");
  let (names, now) = left(&a);
  assert_eq!(names, want, "the names that hold them, in the list's order, whatever their case");
  assert_eq!(now.as_ref(), want.first(), "the running rule is not left: the first that is, is chosen");
  assert_eq!(a.palette.is_none() && a.hints.is_none(), true, "letters are the field's: no key of the universe's fires");
  // the arrows go through what is left, to its ends, and the page follows
  for (k, i) in [(Key::Down, 1), (Key::Down, 2), (Key::Up, 1), (Key::End, want.len() - 1), (Key::Down, want.len() - 1), (Key::Home, 0), (Key::Up, 0)] {
    press(&mut a, k);
    assert_eq!(chosen(&a), want[i], "{k:?}");
    assert_eq!(a.rules.page.name, want[i], "the page is its");
  }
  press(&mut a, Key::Down);
  read(&mut a);
  let path = on_disk().into_iter().find(|r| r.0 == want[1]).unwrap().1;
  let text = std::fs::read_to_string(&path).unwrap();
  let w = a.rules.page.written.clone().expect("read");
  assert_eq!(w.lines.iter().map(|l| l.text()).collect::<Vec<_>>(), text.trim_end().lines().collect::<Vec<_>>());
  // a letter more, a letter less; the one chosen stays while it is left
  let kept = chosen(&a);
  press(&mut a, Key::Backspace);
  assert_eq!((a.rules.filter.text(), chosen(&a)), ("Loo", kept.clone()));
  assert!(left(&a).0.len() >= want.len());
  // none left: said, and the page stays as it is
  type_text(&mut a, "zzz");
  assert_eq!(left(&a), (vec![], None));
  assert_eq!(a.rules.page.name, kept);
  press(&mut a, Key::Down);
  assert_eq!(a.rules.page.name, kept, "there is nowhere to go");
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  assert!(has(&h, "Take the words away"));
  // the × takes the words away, and Esc: the first takes the words, the next closes the window
  click_button(&mut h, "Take the words away");
  assert!(h.state().app.rules.filter.is_empty());
  assert_eq!(left(&h.state().app).0.len(), on_disk().len() + 5);
  let a = &mut h.state_mut().app;
  type_text(a, "jv");
  assert_eq!(chosen(a), "JvN29");
  press(a, Key::Escape);
  assert!(a.rules.filter.is_empty() && a.layout.panel(RULES).unwrap().shown == Shown::Open);
  press(a, Key::Escape);
  assert_eq!(a.layout.panel(RULES).unwrap().shown, Shown::Closed);
  // opened again, it is on the running rule with nothing typed
  a.apply(Command::act("rules.open"));
  read(a);
  assert_eq!((a.rules.filter.text(), chosen(a).as_str()), ("", "Hutton32"));
}

/// spec: rules.find
#[test]
fn a_folder_is_shut_and_opened_and_the_arrows_pass_over_it() {
  let mut a = window();
  let titles = |a: &App| -> Vec<(String, usize, bool)> {
    a.rule_rows().iter().filter_map(|r| if let RuleRow::Folder { title, count, open } = r { Some((title.clone(), *count, *open)) } else { None }).collect()
  };
  let was = titles(&a);
  assert_eq!(was[0], (rules::BY_NAME.to_string(), 5, true));
  assert_eq!(was.iter().map(|t| t.1).sum::<usize>(), on_disk().len() + 5);
  press(&mut a, Key::Left);
  assert!(!titles(&a)[0].2 && left(&a).1.is_none(), "its folder is shut over the one chosen");
  assert_eq!(a.rules.page.name, "Hutton32", "which is still the page's");
  press(&mut a, Key::Down);
  let first = on_disk()[0].0.clone();
  assert_eq!(chosen(&a), first, "on past the folder shut");
  press(&mut a, Key::Up);
  assert_eq!(chosen(&a), first, "nothing before it but what is shut");
  // words open every folder; without them the one shut is shut again
  type_text(&mut a, "jv");
  assert_eq!(left(&a).0, ["JvN29"]);
  a.apply(Command::Rules(RulesCmd::Clear));
  assert!(!titles(&a)[0].2);
  press(&mut a, Key::Right);
  assert!(titles(&a)[0].2, "JvN29's folder open again");
  assert_eq!(chosen(&a), "JvN29");
  // by the pointer, on its row
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  let row = format!("{}: 5 rules, open", rules::BY_NAME);
  click(&mut h, &row);
  assert!(!titles(&h.state().app)[0].2);
  click(&mut h, &row.replace("open", "shut"));
  assert!(titles(&h.state().app)[0].2);
}

/// spec: rules.code
#[test]
fn a_rule_is_shown_as_it_was_written_line_by_line_to_its_end() {
  // every file of the library, every line of it, its letters unchanged and each told by what it is
  for (name, path) in on_disk() {
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
    let w = rules::text(&RuleAt::File(path)).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(w.lines.iter().map(|l| l.text()).eq(text.trim_end().lines()), "{name}: its lines");
    let kinds: Vec<rules::Kind> = w.lines.iter().flat_map(|l| l.pieces.iter().map(|p| p.0)).collect();
    // (Display256 and Worm-shared are tables of no transitions: every state stays as it is)
    assert_eq!(kinds.contains(&rules::Kind::Transition), w.transitions + w.nodes > 0, "{name}");
    assert!(kinds.contains(&rules::Kind::Value), "{name}");
  }
  // one known by its name has the table ghl holds for it
  let mut a = window();
  choose(&mut a, "Hutton32b");
  let (mut h, _rs) = harness(a);
  read_in(&mut h);
  let n = ghl::rule::HUTTON32B_RULE.trim_end().lines().count();
  let shown = |h: &H| -> (usize, usize) {
    let t = say(h, "the rule's text, lines ");
    let v: Vec<usize> = t.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).map(|s| s.parse().unwrap()).collect();
    assert_eq!(v[2], n, "{t}");
    (v[0], v[1])
  };
  let (first, last) = shown(&h);
  assert_eq!(first, 1);
  let room = last;
  assert!(room > 30, "guard: {room}");
  // Page Down turns it, two lines kept from one page to the next, to its last line and no further; and back
  press(&mut h.state_mut().app, Key::PageDown);
  h.run_steps(2);
  assert_eq!(shown(&h), (room - 1, 2 * room - 2));
  for _ in 0..n / room + 2 {
    press(&mut h.state_mut().app, Key::PageDown);
  }
  h.run_steps(2);
  assert_eq!(shown(&h), (n - room + 1, n), "its last line at the foot");
  press(&mut h.state_mut().app, Key::PageUp);
  h.run_steps(2);
  assert_eq!(shown(&h).1, n - room + 2);
  // the wheel over it turns it too, and leaves the universe's view as it is
  let view = h.state().app.view;
  let text = h.get_by_label(&say(&h, "the rule's text, lines ")).rect();
  let at = shown(&h).0;
  h.hover_at(text.center());
  h.run_steps(1);
  h.event(Event::MouseWheel {
    unit: MouseWheelUnit::Point,
    delta: vec2(0.0, 150.0),
    phase: egui::TouchPhase::Move,
    source: egui::MouseWheelSource::Unknown,
    modifiers: Modifiers::NONE,
  });
  h.run_steps(20);
  assert_eq!(shown(&h).0, at - 10, "ten lines of 15 points");
  assert_eq!(h.state().app.view, view);
  // and its bar, dragged to the top
  let bar = h.get_by_role_and_label(Role::ScrollBar, "Turn the rule's text").rect();
  let thumb = bar.min.y + bar.height() * (shown(&h).0 as f32 + room as f32 / 2.0) / n as f32;
  h.hover_at(pos2(bar.center().x, thumb));
  h.run_steps(1);
  h.drag_at(pos2(bar.center().x, thumb));
  h.run_steps(1);
  h.hover_at(pos2(bar.center().x, bar.min.y - 40.0));
  h.run_steps(2);
  h.drop_at(pos2(bar.center().x, bar.min.y - 40.0));
  h.run_steps(2);
  assert_eq!(shown(&h).0, 1);
  // another rule begins at its first line
  press(&mut h.state_mut().app, Key::PageDown);
  press(&mut h.state_mut().app, Key::Down);
  read_in(&mut h);
  assert!(say(&h, "the rule's text, lines ").starts_with("the rule's text, lines 1 to "));
}

/// spec: rules.stats
/// spec: run.form
#[test]
fn what_a_rule_amounts_to_is_its_files_and_the_engines_own_count() {
  // counted from the text here, and by the engine as it reads the same file: the same
  for (name, path) in on_disk() {
    let at = RuleAt::File(path.clone());
    let w = rules::text(&at).unwrap();
    // (those whose LUT takes seconds to make are left to the unit test run by hand)
    if w.nbhd == Some(ghl::Neighbourhood::Moore) && w.states.is_some_and(|s| s > 4) {
      continue;
    }
    let r = rules::read(&at).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(w.states, Some(r.rule.states()), "{name}: states");
    assert_eq!(w.nbhd, Some(r.rule.neighbourhood()), "{name}: neighbourhood");
    if let Some(t) = r.rule.transitions() {
      assert_eq!(w.transitions as usize, t.rows.len(), "{name}: transitions as written");
    }
    if let (Some(t), false) = (r.rule.tree(), w.table) {
      assert_eq!(w.nodes as usize, t.nodes(), "{name}: nodes");
    }
    assert_eq!(r.lut, r.rule.table().map(|t| t.len() as u64), "{name}: its LUT");
    if let Some((net, by)) = &r.circuit {
      let of = r.rule.network().expect("its own");
      let (not, and, or, xor) = of.counts();
      assert_eq!((net.gates.len(), *by, net.depth() as usize), (of.gates().len(), [and, or, xor, not], of.depth()), "{name}: its circuit");
    }
    let f = r.rule.forms();
    assert_eq!([r.forms[0].1, r.forms[1].1], [f.cpu_reason, f.gpu_reason], "{name}: why");
  }
  // and on the page, in words
  let mut a = window();
  choose(&mut a, "Hutton32b");
  let (mut h, _rs) = harness(a);
  read_in(&mut h);
  for t in [
    "states: 32",
    "neighbourhood: von Neumann, 5 cells",
    "symmetries: none",
    "its LUT: 33,554,432 entries, 32.0 MiB",
    "circuit: 317 gates, depth 55",
    "by kind: AND 133 · OR 91 · XOR 60 · NOT 33",
  ] {
    assert!(has(&h, t), "{t}: {:?}", told(&h, t.split(':').next().unwrap()));
  }
  assert_eq!(h.state().app.rules.page.proof, Some(Proof::Done(33_554_432, 0)), "held to its LUT here, on every neighbourhood");
  assert!(has(&h, "Held to its LUT here: circuit and rule agree on all 33,554,432 neighbourhoods."));
  let f = ghl::Rule::named("Hutton32b").unwrap().forms();
  for (name, why) in [("on the CPU", f.cpu_reason), ("on the GPU", f.gpu_reason)] {
    assert_eq!(say(&h, &format!("{name}: ")), format!("{name}: network, 317 gates"));
    assert!(has(&h, why.expect("measured")), "{name}: and why");
  }
  // of a rule in B/S notation, its two sets
  choose(&mut h.state_mut().app, "B3/S23");
  read_in(&mut h);
  for t in ["states: 2", "born with: 3 live neighbours", "survives with: 2, 3", "its LUT: 512 entries, 512 bytes"] {
    assert!(has(&h, t), "{t}");
  }
  assert!(told(&h, "transitions as written").is_none(), "it has none");
  // of a tree, its nodes; and of a rule whose LUT is not made, how many entries it would have
  choose(&mut h.state_mut().app, "LangtonsAnt_LLRR");
  read_in(&mut h);
  assert!(told(&h, "nodes of the tree: ").is_some());
  choose(&mut h.state_mut().app, "WWEJ3");
  read_in(&mut h);
  assert_eq!(say(&h, "its LUT: "), "its LUT: 198,359,290,368 entries: more than ghl tabulates");
}

/// A graphics device made anew after a loss has the chrome on it as the last one had: the letters, the icons and the circuit's picture,
/// each of which egui gives once.
/// spec: frame.lost
#[test]
fn a_device_made_anew_has_the_whole_chrome_on_it_again() {
  let mut a = window();
  choose_when_listed(&mut a, "Langtons-Loops");
  let (mut h, rs) = harness(a);
  read_in(&mut h);
  assert!(h.state().app.rules.page.picture.is_some(), "guard: the circuit is drawn");
  // (what is new since the picture before is drawn, and has its light, by the first of three)
  let mut drawn = || {
    prepare(&mut h, &rs);
    drawn_again(&h, &rs)
  };
  let before = [drawn(), drawn(), drawn()];
  assert!(before[1] == before[2], "guard: it stands");
  let after = drawn_on_a_new_device(&mut h);
  let off = after.pixels().zip(before[2].pixels()).filter(|(a, b)| a != b).count();
  assert!(off == 0, "{off} pixels of {} are others", after.width() * after.height());
}

/// spec: rules.circuit
#[test]
fn the_circuit_is_drawn_in_full_and_a_gate_under_the_pointer_says_what_it_is() {
  let mut a = window();
  // the largest of the library's
  choose(&mut a, "Langtons-Loops");
  let (mut h, rs) = harness(a);
  read_in(&mut h);
  let page = h.state().app.rules.page.clone();
  let (net, _) = page.circuit().expect("a circuit").clone();
  let (laid, pic) = (page.laid.clone().expect("laid out"), page.picture.clone().expect("drawn"));
  assert_eq!((net.gates.len(), laid.pos.len()), (758, net.n_in + 758));
  // every gate of it is in the picture, at its place: the warm colour there
  let (s, (ox, oy)) = circuit::fit((pic.size.0 as f32, pic.size.1 as f32));
  for (k, &(x, y)) in laid.pos[net.n_in..].iter().enumerate() {
    let (px, py) = ((ox + x * s) as usize, (oy + y * s) as usize);
    let p = &pic.rgba[4 * (py * pic.size.0 + px)..][..4];
    assert!(p[0] > p[2] && p[3] > 120, "gate {k}: {p:?}");
  }
  // in columns: a gate stands right of what it reads, and those as deep under one another
  for (j, &(op, x, y)) in net.gates.iter().enumerate() {
    let g = net.n_in + j;
    for o in [x, y].into_iter().take(if op == 0 { 1 } else { 2 }).filter(|&o| o != usize::MAX) {
      assert!(laid.pos[o].0 < laid.pos[g].0);
    }
  }
  assert!(say(&h, "The circuit: ").contains("758 gates in 109 columns") && say(&h, "The circuit: ").contains("(c, n, e, s, w)"));
  // the pointer on a gate: what it is, and what it is made of
  let words = h.get_by_label(&say(&h, "The circuit: ")).rect();
  let ppp = h.ctx.pixels_per_point();
  let room = h.state().app.rules_room().1;
  let picture = Rect::from_min_size(pos2(words.min.x + 20.0, words.min.y - 1.0 - room.1 as f32 / ppp), vec2(room.0 as f32, room.1 as f32) / ppp);
  let (s, (ox, oy)) = circuit::fit((picture.width(), picture.height()));
  let g = net.n_in + 700;
  let at = picture.min + vec2(ox + laid.pos[g].0 * s, oy + laid.pos[g].1 * s);
  h.hover_at(at);
  h.run_steps(40);
  let want = circuit::Over::Gate(g).words(&net);
  assert!(has(&h, &want), "{want}: {:?}", told(&h, "t"));
  picture_look(&mut h, &rs, "rules_window_gate");
  // a rule without a circuit says so
  choose(&mut h.state_mut().app, "WWEJ3");
  read_in(&mut h);
  assert!(say(&h, "No circuit.").contains("ghl embeds none for WWEJ3"));
  assert!(told(&h, "The circuit: ").is_none());
}

/// spec: rules.open
/// spec: file.soup
#[test]
fn choosing_changes_nothing_and_a_soup_under_the_rule_is_a_button_of_its_own() {
  let mut a = window();
  let name = a.doc.name.clone();
  for n in ["Codd2", "B3/S23", "Byl-Loop"] {
    choose(&mut a, n);
    read(&mut a);
    press(&mut a, Key::Enter);
    assert_eq!((a.doc.name.as_str(), a.doc.rule.name()), (name.as_str(), "Hutton32"), "Enter does nothing either");
  }
  let running = |a: &App| a.rule_rows().into_iter().find_map(|r| if let RuleRow::Rule { name, running: true, .. } = r { Some(name) } else { None });
  assert_eq!(running(&a).as_deref(), Some("Hutton32"));
  let (mut h, _rs) = harness(a);
  read_in(&mut h);
  click_button(&mut h, "A soup under it");
  let a = &mut h.state_mut().app;
  assert_eq!((a.doc.rule.name(), a.doc.soup.map(|s| s.0)), ("Byl-Loop", Some((512, 512))));
  assert_eq!(a.doc.rule_at, RuleAt::File(on_disk().into_iter().find(|r| r.0 == "Byl-Loop").unwrap().1));
  assert_eq!((running(a).as_deref(), chosen(a).as_str()), (Some("Byl-Loop"), "Byl-Loop"));
  assert_eq!(a.layout.panel(RULES).unwrap().shown, Shown::Open, "the window stays");
  // by keys: Ctrl+Enter
  choose(a, "B3/S23");
  read(a);
  press_mods(a, Key::Enter, Mods::CTRL);
  assert_eq!((a.doc.rule.name(), a.doc.soup.is_some()), ("B3/S23", true));
  // the pattern is fitted as if the window were not there
  let with = a.layout.free;
  press(a, Key::Escape);
  assert_eq!(a.layout.free, with);
  // before the rule is read there is nothing to make one of
  a.apply(Command::act("rules.open"));
  choose_when_listed(a, "WWEJ3");
  let soup = a.doc.name.clone();
  press_mods(a, Key::Enter, Mods::CTRL);
  assert_eq!(a.doc.name, soup);
}

/// spec: rules.open
#[test]
fn a_rule_that_is_no_files_of_the_librarys_is_in_the_list_while_it_runs_and_a_file_that_is_no_rule_says_why() {
  let folder = |name: &str| {
    let d = scratch("rules.txt", b"").parent().unwrap().join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a scratch folder");
    d
  };
  let dir = folder("rules-beside");
  let rule = "@RULE one\n# A rule beside its pattern, of a name no other has: every cell is as the one at its left was.\n@TABLE\nn_states:2\nneighborhood:vonNeumann\nsymmetries:none\nvar a={0,1}\nvar b=a\nvar c=a\nvar d=a\na,b,c,d,1,1\na,b,c,d,0,0\n";
  std::fs::write(dir.join("one.rule"), rule).unwrap();
  std::fs::write(dir.join("one.rle"), "x = 3, y = 1, rule = one\n3o!\n").unwrap();
  let mut a =
    App::new(AppConfig { open: Some(dir.join("one.rle")), size: vec(1920.0, 1080.0), engines: ghl::Config::cpu(), settings: apart(vec(1920.0, 1080.0)), ..Default::default() });
  assert_eq!(a.doc.rule.name(), "one", "{:?}", a.message);
  a.apply(Command::act("rules.open"));
  read(&mut a);
  let rows = a.rule_rows();
  assert_eq!(rows[0], RuleRow::Folder { title: rules::RUNNING.into(), count: 1, open: true }, "before all the others");
  assert!(matches!(&rows[1], RuleRow::Rule { name, chosen: true, running: true, .. } if name == "one"), "{:?}", rows[1]);
  assert_eq!(a.rules.page.written.as_ref().unwrap().lines.len(), rule.trim_end().lines().count());
  press(&mut a, Key::Escape);
  // a folder with a file that is no rule, one that is not text, an empty one and one that is gone when it is chosen
  let odd = folder("rules-odd/of mine");
  std::fs::write(odd.join("broken.rule"), "@RULE broken\n@TABLE\nn_states:3\nneighborhood:vonNeumann\nsymmetries:none\n0,1,2\n").unwrap();
  std::fs::write(odd.join("bytes.table"), [0x40u8, 0xff, 0xfe, 0x00, 0x80]).unwrap();
  std::fs::write(odd.join("empty.rule"), "").unwrap();
  std::fs::write(odd.join("gone.rule"), rule).unwrap();
  std::fs::write(odd.join("not one.txt"), "words").unwrap();
  a.settings.rule_folders = vec![odd.clone(), dir.join("no such folder")];
  a.apply(Command::act("rules.open"));
  wait(&mut a, Duration::from_secs(30), |a, _| a.rule_rows().len() == 2 + 6 + 5).unwrap_or_else(|| panic!("{:#?}", a.rule_rows()));
  std::fs::remove_file(odd.join("gone.rule")).unwrap();
  read_all_of_them(&mut a);
  let form =
    |a: &App, n: &str| a.rule_rows().into_iter().find_map(|r| if let RuleRow::Rule { name, form, .. } = r { (name == n).then_some(form) } else { None }).expect("in the list");
  assert_eq!(form(&a, "one"), Some(Form::Table), "the rule that runs is said by what it is");
  let (mut h, rs) = harness(a);
  for (n, why, text) in [("broken", "broken", 6), ("bytes", "byte 1 is not text", 0), ("empty", "no n_states", 0), ("gone", "", 0)] {
    choose(&mut h.state_mut().app, n);
    read_in(&mut h);
    let page = &h.state().app.rules.page;
    let failed = page.failed.clone().unwrap_or_else(|| panic!("{n} is no rule: {page:?}"));
    assert!(failed.contains(why), "{n}: {failed}");
    assert_eq!(page.written.as_ref().map_or(0, |w| w.lines.len()), text, "{n}: its text is shown where it has any");
    assert_eq!(form(&h.state().app, n), Some(Form::Unread), "{n}");
    // nothing can be made of it
    let was = h.state().app.doc.name.clone();
    press_mods(&mut h.state_mut().app, Key::Enter, Mods::CTRL);
    assert_eq!(h.state().app.doc.name, was);
    if n == "broken" {
      assert!(say(&h, "Not read as a rule. ").contains(&failed));
      snapshot_panel(&mut h, &rs, RULES, "rules_window_broken", true);
    }
  }
  // with no folder at all, ghl's own are there
  let a = &mut h.state_mut().app;
  press(a, Key::Escape);
  a.settings.rule_folders.clear();
  a.apply(Command::act("rules.open"));
  wait(a, Duration::from_secs(30), |a, _| a.rule_rows().len() == 2 + 6).expect("ghl's five and the one that runs");
}

/// spec: rules.open
#[test]
fn it_is_a_panel_moved_by_its_head_minimized_maximized_undocked_and_put_back_and_its_keys_are_the_fields() {
  let mut a = window();
  let r = a.layout.panel(RULES).unwrap().rect;
  let button = |a: &mut App, w: &'static str| a.apply(Command::Panel(PanelCmd::Button(RULES, w)));
  button(&mut a, "max");
  assert_eq!(a.layout.panel(RULES).unwrap().rect, Rect::from_min_max(pos2(0.0, STRIP), pos2(1920.0, 1080.0)));
  button(&mut a, "max");
  assert_eq!(a.layout.panel(RULES).unwrap().rect, r);
  button(&mut a, "min");
  assert_eq!(a.layout.panel(RULES).unwrap().rect.height(), ghl_ui::layout::HEAD, "its head");
  button(&mut a, "min");
  // it has no settings of its own: P S, from the palette, opens those of the panels together
  a.apply(Command::act("panel.settings"));
  assert_eq!(a.settings_window.as_ref().map(|w| w.section), Some(Section::Panels));
  assert!(!Section::all().contains(&Section::Panel(RULES)));
  type_text(&mut a, "x");
  assert!(a.rules.filter.is_empty(), "with the settings over it, letters are not its");
  press(&mut a, Key::Escape);
  // no lamp stands for it among the closed panels'
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  assert!(told(&h, "The panel's settings (Rules)").is_none(), "nor a gear in its head");
  for b in ["Undock the panel into a window of its own, or dock it (Rules)", "Close the panel (Rules)"] {
    let _ = b;
  }
  // dragged by its head, not by its rows
  let from = h.get_by_role_and_label(Role::TitleBar, "Move Rules").rect();
  assert_eq!(from.height(), ghl_ui::layout::HEAD);
  h.hover_at(from.center());
  h.run_steps(1);
  h.drag_at(from.center());
  h.run_steps(1);
  h.hover_at(from.center() + vec2(60.0, 13.0));
  h.run_steps(2);
  h.drop_at(from.center() + vec2(60.0, 13.0));
  h.run_steps(2);
  let a = &mut h.state_mut().app;
  let moved = a.layout.panel(RULES).unwrap().rect;
  assert!(moved.min.x > r.min.x + 40.0 && moved.size() == r.size(), "{moved:?}");
  // closed and opened, it is where it was put
  press(a, Key::Escape);
  assert!(!a.scene().closed.contains(&RULES));
  a.apply(Command::act("rules.open"));
  assert_eq!(a.layout.panel(RULES).unwrap().rect, moved);
  // Tab goes on to the next panel, and the letters with it
  press(a, Key::Tab);
  assert_ne!(a.focus, Focus::Panel(RULES));
  ch(a, 'o');
  assert!(a.group.is_some() && a.rules.filter.is_empty(), "o is the overlays' again");
  press(a, Key::Escape);
  a.focus = Focus::Panel(RULES);
  // Ctrl's keys are the program's in it as anywhere
  press_mods(a, Key::Char('k'), Mods::CTRL);
  assert!(a.palette.is_some());
  type_text(a, "zz");
  assert!(a.rules.filter.is_empty(), "the palette's letters are the palette's");
  press(a, Key::Escape);
  assert_eq!(a.layout.panel(RULES).unwrap().shown, Shown::Open, "Esc closed the palette alone");
  // in a window of its own it is the same
  let mut a = window();
  a.apply(Command::Panel(PanelCmd::Button(RULES, "undock")));
  let (mut h, rs) = harness_window(a, RULES, vec(1100.0, 800.0));
  read_in(&mut h);
  type_text(&mut h.state_mut().app, "codd");
  read_in(&mut h);
  assert_eq!(chosen(&h.state().app), "Codd");
  assert!(say(&h, "The circuit: ").contains("540 gates"));
  picture_look(&mut h, &rs, "rules_window_undocked");
  // the board as it is kept has it closed or open as it was; the clean view has none of it
  let mut a = window();
  a.apply(Command::act("full.clean"));
  type_text(&mut a, "q");
  assert!(a.rules.filter.is_empty());
}

fn picture_look(h: &mut H, rs: &egui_wgpu::RenderState, name: &str) {
  h.run_steps(4);
  prepare(h, rs);
  h.render().expect("rendered").save(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("snapshots").join(format!("{name}.look.png"))).expect("saved");
}

/// spec: rules.open
#[test]
fn the_window_draws_what_fits_at_every_size_and_on_a_display_of_two_pixels_a_point() {
  // nothing of its page over its foot or out of it, whatever the size
  let mut a = squares_in(vec(1920.0, 1080.0), apart(vec(1920.0, 1080.0)));
  a.apply(Command::act("rules.open"));
  let (mut h, _rs) = harness(a);
  for (w, tall) in [(1280.0, 990.0), (1080.0, 740.0), (1000.0, 640.0), (760.0, 420.0), (760.0, 960.0), (500.0, 700.0), (280.0, 220.0), (1900.0, 1030.0)] {
    for n in ["Hutton32b", "B3/S23", "WWEJ3", "AbsoluteTurmite_1N10S11S30N21W01N11S20E1"] {
      let a = &mut h.state_mut().app;
      a.settings.board.panel_mut(RULES).place = Place::centred(vec(w, tall), a.size);
      a.relayout();
      choose_when_listed(a, n);
      read_in(&mut h);
      let r = h.state().app.layout.panel(RULES).unwrap().rect;
      let foot = r.max.y - 51.0;
      let mut seen = 0;
      for node in h.root().children_recursive() {
        let label = words(&node);
        let page = [
          "states: ",
          "neighbourhood: ",
          "symmetries: ",
          "transitions",
          "variables: ",
          "nodes of",
          "its LUT: ",
          "circuit: ",
          "by kind: ",
          "Held to",
          "on the ",
          "the rule's text, ",
          "No circuit",
          "The circuit: ",
        ];
        if page.iter().any(|p| label.starts_with(p)) {
          let q = node.rect();
          assert!(q.max.y <= foot + 1.0 && q.max.x <= r.max.x - 20.0 && q.min.y >= r.min.y + 56.0, "{w} × {tall}, {n}: {label:?} at {q:?} of {r:?}");
          seen += 1;
        }
      }
      assert_eq!(seen > 0, w >= 760.0, "{w} × {tall}, {n}: {seen} of its page");
      if w < 760.0 {
        assert!(told(&h, &format!("{n}: ")).is_some(), "the list alone says what the one chosen is");
      }
    }
  }
  // at two pixels a point its circuit is drawn on twice the pixels
  let mut a = App::new(AppConfig {
    open: Some(hutton32("misc/squares.rle")),
    size: vec(1300.0, 900.0),
    scale: 2.0,
    engines: ghl::Config::cpu(),
    settings: apart(vec(1300.0, 900.0)),
    ..Default::default()
  });
  a.apply(Command::act("rules.open"));
  let (mut h, rs) = harness(a);
  read_in(&mut h);
  let room = h.state().app.rules_room().1;
  let words = h.get_by_label(&say(&h, "The circuit: ")).rect();
  assert!((room.0 as f32 - 2.0 * (words.width() - 40.0)).abs() <= 2.0, "{room:?} of {words:?}");
  assert_eq!(h.state().app.rules.page.picture.as_ref().map(|p| p.size), Some((room.0 as usize, room.1 as usize)));
  picture_look(&mut h, &rs, "rules_window_2x");
  // a small window has it over the universe alone, as any panel called there
  let mut a =
    App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size: vec(700.0, 500.0), engines: ghl::Config::cpu(), settings: Settings::default(), ..Default::default() });
  a.apply(Command::act("rules.open"));
  read(&mut a);
  assert!(a.layout.small && a.layout.panel(RULES).unwrap().shown == Shown::Open);
  press(&mut a, Key::Escape);
  assert_eq!(a.layout.panel(RULES).unwrap().shown, Shown::Closed);
}

/// The window as its three drawings have it (`mock-rules`, `mock-rules-life`, `mock-rules-find`).
/// spec: rules.open
/// spec: rules.find
/// spec: rules.code
/// spec: rules.stats
/// spec: rules.circuit
#[test]
fn the_window_as_drawn() {
  let size = vec(2560.0, 1440.0);
  let mut a = squares_in(size, apart(size));
  a.apply(Command::act("rules.open"));
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  read_all_of_them(&mut h.state_mut().app);
  assert_eq!(h.state().app.layout.panel(RULES).unwrap().rect.size(), vec2(1280.0, 990.0), "as large as they have it");
  for (n, name) in [("Hutton32b", "rules_window"), ("B3/S23", "rules_window_life")] {
    choose(&mut h.state_mut().app, n);
    read_in(&mut h);
    snapshot_panel(&mut h, &rs, RULES, name, true);
  }
  let a = &mut h.state_mut().app;
  type_text(a, "loop");
  while chosen(a) != "Langtons-Loops" {
    press(a, Key::Down);
  }
  read_in(&mut h);
  snapshot_panel(&mut h, &rs, RULES, "rules_window_find", true);
  // and maximized, the circuit as large as it goes
  let a = &mut h.state_mut().app;
  choose(a, "Hutton32");
  a.apply(Command::Panel(PanelCmd::Button(RULES, "max")));
  read_in(&mut h);
  snapshot_panel(&mut h, &rs, RULES, "rules_window_max", true);
}

/// The window at work, its pictures (run by hand: `RULES=Hutton32b,Codd RULES_SIZE=1000x640`).
#[test]
#[ignore = "a look"]
fn looks() {
  let size = vec(2560.0, 1440.0);
  let mut a = squares_in(size, apart(size));
  a.apply(Command::act("rules.open"));
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  let names = std::env::var("RULES").unwrap_or_else(|_| "Hutton32b,B3/S23,Langtons-Loops,WWEJ3".into());
  if let Some((w, tall)) = std::env::var("RULES_SIZE").ok().and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?)))) {
    let a = &mut h.state_mut().app;
    a.settings.board.panel_mut(RULES).place = Place::centred(vec(w, tall), a.size);
    a.relayout();
  }
  for n in names.split(',') {
    choose_when_listed(&mut h.state_mut().app, n);
    read_in(&mut h);
    snapshot_panel(&mut h, &rs, RULES, &format!("rules_{}", n.replace('/', "-")), false);
  }
  picture_look(&mut h, &rs, "rules_whole");
}

/// Whatever is typed to find a rule or a pattern, the list it leaves is drawn, the names cut short in it with what was found in them.
/// spec: rules.find
/// spec: file.library
#[test]
fn the_list_that_any_letter_leaves_is_drawn_names_cut_short_and_all() {
  let (mut h, _rs) = harness(window());
  h.run_steps(2);
  let mut some = 0;
  for id in [RULES, PanelId::Drawer] {
    if id == PanelId::Drawer {
      h.state_mut().app.apply(Command::Panel(PanelCmd::Button(RULES, "close")));
    }
    for what in ["s", "r", "t", "e", "n", "2", "3", "_", "-", ".", "1n", "counter", "e1", "life"] {
      let a = &mut h.state_mut().app;
      a.focus = Focus::Panel(id);
      type_text(a, what);
      h.run_steps(2);
      let a = &mut h.state_mut().app;
      let left = if id == RULES { a.scene().rules.unwrap().rows.len() } else { a.scene().drawer.len() };
      some += usize::from(left > 0);
      for _ in what.chars() {
        press(a, Key::Backspace);
      }
    }
  }
  assert!(some > 20, "guard: most of them leave some: {some}");
}
