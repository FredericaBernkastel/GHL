//! Editing (ui/spec.html, Editing): cells drawn, selected, copied, set down, turned and taken back, by the keys and by the pointer; a pattern made,
//! saved and read again, here and by Golly; and nothing drawn lost unasked. What each gesture did is read from the universe's own cells, never from
//! what the app says of them.

use crate::common;

use std::{
  path::{Path, PathBuf},
  time::Duration,
};

use common::{
  e2e::*,
  vis::{at_cell, move_to, press_at, release, said},
  *,
};
use egui::vec2;
use ghl::{
  live::{Frame, Pixels},
  EngineKind, Rect, Rule, Universe,
};
use ghl_ui::{
  app::{edit::Tool, save::Question, scene::MarkKind, App, AppConfig, Command, Message, Request, Scale, ViewState},
  board::{PanelId, Shown},
  compose::vis::marks::Thing,
  files,
  keys::{Key, Mods},
  patterns::{self, Remarks, Under, Writes},
  results::{harness_soup, results, suite_patterns},
};

type Cell = (i64, i64);
/// Live cells, each with its state.
type Live = Vec<(Cell, u8)>;
/// Where a turn takes a cell of a piece, by the piece's size.
type Goes = fn(Cell, Cell) -> Cell;

/// A rule under which a cell stays as it is, whatever is about it.
const STAYS: &str = "B/S012345678";
const LONG: Duration = Duration::from_secs(30);

/// A new universe under `rule`, made as a person makes one: nothing lives in it.
fn anew(rule: &str) -> App {
  let mut a = app();
  made(&mut a, rule);
  a
}

fn made(a: &mut App, rule: &str) {
  a.apply(Command::value("file.new", rule));
  assert_eq!((a.doc.name.as_str(), a.doc.rule.name()), ("untitled", rule));
  settle(a);
}

/// A key pressed and let go of.
fn tap(a: &mut App, k: Key) {
  press(a, k);
  a.apply(Command::KeyUp(k));
}

/// Keys pressed and let go of one after another while `mods` are held.
fn held(a: &mut App, mods: Mods, keys: &[Key]) {
  a.apply(Command::Mods(mods));
  for &k in keys {
    press_mods(a, k, mods);
    a.apply(Command::KeyUp(k));
  }
  a.apply(Command::Mods(Mods::NONE));
}

fn ctrl(a: &mut App, c: char) {
  held(a, Mods::CTRL, &[Key::Char(c)]);
}

/// Every live cell of the universe, all that was sent to it done.
fn live(a: &App) -> Live {
  a.session.with(|u| live_of_universe(u))
}

fn live_of_universe(u: &Universe) -> Live {
  let Some(b) = u.bounding_box() else { return Vec::new() };
  let mut out = vec![0u8; (b.w * b.h) as usize];
  u.read_region(b, &mut out);
  out.iter().enumerate().filter(|c| *c.1 != 0).map(|(i, &s)| ((b.x + (i as u64 % b.w) as i64, b.y + (i as u64 / b.w) as i64), s)).collect()
}

/// The same cells with their box's corner at (0, 0), in the order of their rows.
fn from_corner(cells: &[(Cell, u8)]) -> Live {
  let (x, y) = (cells.iter().map(|c| c.0 .0).min().unwrap_or(0), cells.iter().map(|c| c.0 .1).min().unwrap_or(0));
  let mut out: Live = cells.iter().map(|&((i, j), s)| ((i - x, j - y), s)).collect();
  out.sort_by_key(|&((i, j), _)| (j, i));
  out
}

/// The state a frame of single cells shows of one.
fn shows(f: &Frame, (x, y): Cell) -> Option<u8> {
  let Pixels::Cells(c) = &f.pixels else { return None };
  let (i, j) = (x - f.view.x, y - f.view.y);
  ((0..f.view.w as i64).contains(&i) && (0..f.view.h as i64).contains(&j)).then(|| c[(j * f.view.w as i64 + i) as usize])
}

/// What the app has asked the clipboard to take, once it has.
fn copied(a: &mut App) -> String {
  let mut text = None;
  wait(a, LONG, |a, _| {
    text = a.requests.iter().find_map(|r| if let Request::Copy(t) = r { Some(t.clone()) } else { None });
    text.is_some()
  })
  .expect("the clipboard is given the selection");
  a.requests.clear();
  text.expect("its text")
}

/// Ctrl+V with `text` on the clipboard, as the platform answers it.
fn paste(a: &mut App, text: &str) {
  a.requests.clear();
  ctrl(a, 'v');
  assert!(a.requests.contains(&Request::Paste), "the clipboard is asked for");
  a.requests.clear();
  a.apply(Command::Paste(text.into()));
}

/// The state line's words of what is in hand: its mode, its figure, what an edit belongs to.
fn hand(a: &mut App) -> Option<(String, String, String)> {
  a.tick(a.now + 0.01);
  a.readout_words().hand.map(|h| (h.mode.to_string(), h.figure, h.then.to_string()))
}

fn words(mode: &str, figure: &str, then: &str) -> Option<(String, String, String)> {
  Some((mode.into(), figure.into(), then.into()))
}

/// The run gone on by `n` generations.
fn step(a: &mut App, n: u64) {
  let to = generation(a) + n;
  a.apply(Command::value("run.step-n", &n.to_string()));
  wait(a, LONG, |a, _| a.session.status().generation == to).expect("stepped");
  // (the app sees it at its next frame)
  a.tick(a.now + 0.01);
}

// ---- drawing --------------------------------------------------------------------------------------------------------------

/// spec: edit.draw
#[test]
fn enter_sets_the_cell_under_the_cursor_and_the_next_frame_has_it() {
  let mut a = anew(STAYS);
  assert_eq!((hand(&mut a), a.cursor), (None, None));
  ch(&mut a, 'd');
  let c = a.cursor.expect("the pencil puts the cell cursor on");
  assert_eq!((a.edit.tool.clone(), live(&a)), (Some(Tool::Draw), vec![]));
  assert_eq!(hand(&mut a), words("draw", "1", "edits the start"));
  // paused
  let seq = settle(&mut a).seq;
  tap(&mut a, Key::Enter);
  let f = wait(&mut a, LONG, |_, f| shows(f, c) == Some(1)).expect("drawn");
  assert!(f.seq <= seq + 1, "the first frame after it has it, not one {} later", f.seq - seq);
  // an arrow goes on from it and draws nothing
  tap(&mut a, Key::Right);
  let n = (c.0 + 1, c.1);
  assert_eq!((a.cursor, live(&a)), (Some(n), vec![(c, 1)]));
  // while the universe plays, which goes on
  tap(&mut a, Key::Space);
  wait(&mut a, LONG, |_, f| f.generation > 0).expect("plays");
  tap(&mut a, Key::Enter);
  let f = wait(&mut a, LONG, |_, f| shows(f, n) == Some(1)).expect("drawn while it plays");
  assert!(f.generation > 0 && a.session.status().running);
  wait(&mut a, LONG, |_, g| g.generation > f.generation).expect("and it plays on");
  assert_eq!(hand(&mut a), words("draw", "1", "edits this run"));
  tap(&mut a, Key::Space);
  assert_eq!(live(&a), [(c, 1), (n, 1)]);
  // on a cell that has the state Enter clears it, and so does Delete whatever it has
  tap(&mut a, Key::Enter);
  assert_eq!(live(&a), [(c, 1)]);
  tap(&mut a, Key::Left);
  tap(&mut a, Key::Delete);
  assert_eq!(live(&a), []);
  // Esc puts the pencil away: Enter is no longer its key, and the cursor stays
  tap(&mut a, Key::Escape);
  assert_eq!((a.edit.tool.clone(), a.cursor), (None, Some(c)));
  tap(&mut a, Key::Enter);
  assert_eq!(live(&a), []);
  // D takes it and puts it away; without the cursor there is nothing to draw at
  ch(&mut a, 'd');
  ch(&mut a, 'd');
  assert_eq!(a.edit.tool, None);
  ch(&mut a, 'd');
  ch(&mut a, 'c');
  assert_eq!((a.edit.tool.clone(), a.cursor), (None, None));
}

/// spec: edit.draw
#[test]
fn an_arrow_with_shift_draws_while_it_moves_and_so_does_enter_held() {
  let mut a = anew(STAYS);
  ch(&mut a, 'd');
  let (x, y) = a.cursor.expect("the cursor");
  held(&mut a, Mods::SHIFT, &[Key::Right, Key::Right, Key::Down]);
  let l = [((x, y), 1), ((x + 1, y), 1), ((x + 2, y), 1), ((x + 2, y + 1), 1)];
  assert_eq!(live(&a), l);
  // a stroke is one step
  ctrl(&mut a, 'z');
  assert_eq!(live(&a), []);
  ctrl(&mut a, 'y');
  assert_eq!(live(&a), l);
  // with Enter held the arrows draw too, until it is let go of
  press(&mut a, Key::Enter);
  assert_eq!(live(&a).len(), 3, "it began on a cell that had the state: this stroke clears");
  tap(&mut a, Key::Up);
  a.apply(Command::KeyUp(Key::Enter));
  tap(&mut a, Key::Left);
  assert_eq!(live(&a), [((x, y), 1), ((x + 1, y), 1)]);
  ctrl(&mut a, 'z');
  assert_eq!(live(&a), l, "that stroke was one step as well");
}

/// spec: edit.draw
#[test]
fn a_press_sets_a_cell_and_a_drag_draws_a_line_while_the_other_buttons_move_the_view() {
  let mut a = anew(STAYS);
  ch(&mut a, 'd');
  let (mut h, _rs) = harness(a);
  let at = |h: &egui_kittest::Harness<'static, World>, c: Cell| at_cell(&h.state().app, c);
  let (p, q) = (at(&h, (-10, -6)), at(&h, (6, 2)));
  let view = h.state().app.view;
  press_at(&mut h, p);
  assert_eq!(live(&h.state().app), [((-10, -6), 1)], "as the button goes down");
  move_to(&mut h, p, q);
  release(&mut h, q);
  let l = live(&h.state().app);
  assert_eq!((l.len(), l[0], l[16]), (17, ((-10, -6), 1), ((6, 2), 1)));
  assert!(l.windows(2).all(|w| (w[1].0 .0 - w[0].0 .0).abs() <= 1 && (w[1].0 .1 - w[0].0 .1).abs() <= 1), "no gap in it: {l:?}");
  assert_eq!((h.state().app.view, h.state().app.cursor), (view, Some((6, 2))), "the view stands, the cursor is where the pointer left it");
  // let go of, the pointer moves and draws nothing
  let r = at(&h, (12, 12));
  common::vis::hover(&mut h, r);
  assert_eq!(live(&h.state().app).len(), 17);
  // the middle button moves the view, as without the pencil
  let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Middle, pressed, modifiers: egui::Modifiers::NONE };
  h.event(button(r, true));
  h.run_steps(1);
  h.hover_at(r + vec2(64.0, 0.0));
  h.run_steps(2);
  h.event(button(r + vec2(64.0, 0.0), false));
  h.run_steps(2);
  let a = &mut h.state_mut().app;
  assert_ne!(a.view, view, "the view moved");
  assert_eq!(live(a).len(), 17, "and nothing was drawn");
  ctrl(a, 'z');
  assert_eq!(live(a), [], "the drag was one step");
}

// ---- the state ------------------------------------------------------------------------------------------------------------

/// spec: edit.state
#[test]
fn the_state_chosen_is_what_the_next_cell_takes() {
  let mut a = anew("Hutton32b");
  ch(&mut a, 'e');
  let shown = |a: &mut App| a.build().palette.clone().and_then(|p| p.comb).expect("the rule's states");
  let c = shown(&mut a);
  assert_eq!((c.colours.len(), c.drawn, c.at, c.unknown), (32, 1, 1, false));
  assert_eq!(c.colours[9], a.settings.palettes.of(&a.doc.rule)[9][..3], "each in the colour it has in the universe");
  // by its number
  type_text(&mut a, "12");
  assert_eq!((shown(&mut a).at, shown(&mut a).drawn), (12, 1));
  tap(&mut a, Key::Enter);
  assert_eq!((a.edit.state, a.edit.tool.clone(), a.palette.is_none()), (12, None, true), "choosing does not take the pencil");
  ch(&mut a, 'd');
  assert_eq!(hand(&mut a), words("draw", "12", "edits the start"));
  tap(&mut a, Key::Enter);
  let at = a.cursor.expect("the cursor");
  assert_eq!(live(&a), [(at, 12)]);
  // by the arrows: a row down is sixteen on, one to the left one back
  ch(&mut a, 'e');
  for k in [Key::Down, Key::Left] {
    tap(&mut a, k);
  }
  assert_eq!(shown(&mut a).at, 27);
  tap(&mut a, Key::Enter);
  tap(&mut a, Key::Down);
  tap(&mut a, Key::Enter);
  assert_eq!(live(&a), [(at, 12), ((at.0, at.1 + 1), 27)]);
  // the one under the cursor, with a key
  tap(&mut a, Key::Up);
  held(&mut a, Mods::SHIFT, &[Key::Char('e')]);
  assert_eq!(a.edit.state, 12);
  // a number the rule has not
  ch(&mut a, 'e');
  type_text(&mut a, "32");
  assert!(shown(&mut a).unknown);
  tap(&mut a, Key::Enter);
  assert_eq!(a.edit.state, 12, "nothing is chosen by it");
  // with the pointer
  a.palette = None;
  let (mut h, _rs) = harness(a);
  apply(&mut h, Command::act("edit.state"));
  click(&mut h, "state 17");
  assert_eq!((h.state().app.edit.state, h.state().app.palette.is_none()), (17, true));
}

/// spec: edit.state
#[test]
fn a_state_is_found_by_the_name_the_rule_gives_it() {
  let rule = "@RULE NamedWire2\n@TABLE\nn_states:4\nneighborhood:Moore\nsymmetries:permute\nvar a={0,1,2,3}\n1,a,a,a,a,a,a,a,a,2\n2,a,a,a,a,a,a,a,a,3\n@NAMES\n0 empty\n1 electron head\n2 electron tail\n3 copper wire\n";
  scratch("NamedWire2.rule", rule.as_bytes());
  let mut a = app_with(scratch("named.rle", b"x = 1, y = 1, rule = NamedWire2\nC!\n"));
  ch(&mut a, 'e');
  type_text(&mut a, "tail");
  let c = a.build().palette.clone().and_then(|p| p.comb).expect("the rule's states");
  assert_eq!((c.at, c.name(2)), (2, Some("electron tail")));
  tap(&mut a, Key::Enter);
  assert_eq!(a.edit.state, 2);
  assert!(said(&a).contains("electron tail"), "{}", said(&a));
}

// ---- the selection --------------------------------------------------------------------------------------------------------

/// spec: edit.select
#[test]
fn the_rectangle_between_two_corners_is_selected_and_its_size_is_shown() {
  let mut a = anew("B3/S23");
  ch(&mut a, 's');
  let (x, y) = a.cursor.expect("the cursor");
  for k in [Key::Right, Key::Right, Key::Right, Key::Down, Key::Down] {
    tap(&mut a, k);
  }
  assert_eq!(a.selected, Some(Rect::new(x, y, 4, 3)));
  assert_eq!(hand(&mut a), words("select", "4 × 3", ""));
  let framed = |a: &App| marks(a).frames.iter().map(|f| (f.hand, f.words.clone())).collect::<Vec<_>>();
  assert_eq!(framed(&a), [(false, "4 × 3".to_string())], "its size at its frame");
  // ten cells at a time, and to the other side of the corner that stays
  held(&mut a, Mods::SHIFT, &[Key::Right, Key::Down]);
  assert_eq!(a.selected, Some(Rect::new(x, y, 14, 13)));
  held(&mut a, Mods::SHIFT, &[Key::Left, Key::Left]);
  assert_eq!(a.selected, Some(Rect::new(x - 7, y, 8, 13)));
  // Enter keeps it: the arrows move the cursor alone from here on
  tap(&mut a, Key::Enter);
  tap(&mut a, Key::Up);
  assert_eq!((a.edit.tool.clone(), a.selected), (None, Some(Rect::new(x - 7, y, 8, 13))));
  // out of view it is pointed to by its size as well: the cursor may lie the same way
  let (view, (cx, cy)) = (a.view, a.cursor.expect("the cursor"));
  a.view = ViewState::centred(x + 4000, y, Scale::Px(8));
  let away = a.away_marks().into_iter().map(|m| (m.kind, m.words)).collect::<Vec<_>>();
  assert_eq!(away, [(MarkKind::Cursor, format!("x {cx}, y {cy}")), (MarkKind::Selected, format!("8 × 13 at x {}, y {y}", x - 7))]);
  a.view = view;
  tap(&mut a, Key::Escape);
  assert_eq!(a.selected, None, "Esc lets go of it");
  // Esc while it is being made drops it
  ch(&mut a, 's');
  tap(&mut a, Key::Right);
  tap(&mut a, Key::Escape);
  assert_eq!((a.edit.tool.clone(), a.selected), (None, None));
  // a selection changed nothing
  assert_eq!((live(&a), a.unsaved()), (vec![], None));
}

/// spec: edit.select
#[test]
fn the_box_of_the_live_cells_is_selected_with_one_key_and_a_rectangle_with_a_drag() {
  let mut a = app_with(scratch("glider-all.rle", GLIDER.as_bytes()));
  ctrl(&mut a, 'a');
  assert_eq!(a.selected, Some(Rect::new(0, 0, 3, 3)));
  tap(&mut a, Key::Escape);
  let (mut h, _rs) = harness(a);
  apply(&mut h, Command::act("edit.select"));
  let (p, q) = (at_cell(&h.state().app, (4, 5)), at_cell(&h.state().app, (-3, 1)));
  let view = h.state().app.view;
  press_at(&mut h, p);
  move_to(&mut h, p, q);
  assert_eq!(h.state().app.selected, Some(Rect::new(-3, 1, 8, 5)));
  release(&mut h, q);
  let a = &h.state().app;
  assert_eq!((a.edit.tool.clone(), a.selected, a.view), (None, Some(Rect::new(-3, 1, 8, 5)), view));
  assert_eq!(live(a).len(), 5, "the universe is as it was");
}

/// The size of a selection has the ground under it: live cells do not read through it, and over empty ones nothing is seen of that. Alike on
/// a display's target in linear light and on one of sRGB values.
/// spec: edit.select
#[test]
fn words_among_the_cells_stand_on_the_ground() {
  let size = vec2(900.0, 600.0);
  // (how much of a live cell's value there may be: 18 % of its sRGB value, or what light that is, and the ground's own)
  for (format, through) in [(wgpu::TextureFormat::Rgba16Float, 0.05), (wgpu::TextureFormat::Rgba8Unorm, 0.3)] {
    let mut a = App::new(AppConfig { size, settings: apart(size), engines: ghl::Config::cpu(), ..Default::default() });
    made(&mut a, STAYS);
    a.session.edit((-20..0).flat_map(|x| (-10..10).map(move |y| ((x, y), 1))).collect());
    settle(&mut a);
    let mut gpu = gpu::Offscreen::new(&a, format).with_marks();
    let before = gpu.render(&mut a);
    for (r, lives) in [(Rect::new(-12, 0, 5, 3), true), (Rect::new(4, 0, 5, 3), false)] {
      a.selected = Some(r);
      let with = gpu.render(&mut a);
      // the row of pixels between the frame's corner and the words, from under the words' first figure to their last one
      let (w, h) = a.viewport_px();
      let (cx, cy) = a.view.pixel_of(w, h, r.x + r.w as i64 - 1, r.y + r.h as i64 - 1);
      let (x1, y1) = ((cx + 8.0).round() as u32, (cy + 8.0).round() as u32);
      // (where the lattice has its lines, there are none under the words)
      for x in (x1 - 30..x1).filter(|x| (x1 - x) % 16 != 0) {
        let of = |p: &gpu::Picture| p.at(x, y1 + 4)[..3].iter().fold(0.0f32, |m, &v| m.max(v));
        let (was, is) = (of(&before), of(&with));
        if lives {
          assert!(was > 0.5 && is < through * was, "{format:?}, at {x}: {was} of a live cell, {is} under the words");
        } else {
          // (a step of an sRGB value either way, which is rounded twice)
          assert!((was - is).abs() <= 0.05 * was, "{format:?}, at {x}: the ground is {was}, {is} under the words");
        }
      }
    }
  }
}

/// spec: edit.clear
#[test]
fn every_cell_of_the_rectangle_is_dead_and_nothing_outside_it_has_changed() {
  let mut a = app_with(hutton32("misc/squares.rle"));
  let before = live(&a);
  let b = a.session.with(|u| u.bounding_box()).expect("live cells");
  let r = Rect::new(b.x + b.w as i64 / 3, b.y + b.h as i64 / 4, b.w / 3, b.h / 2);
  let inside = |c: &(Cell, u8)| (r.x..r.x + r.w as i64).contains(&c.0 .0) && (r.y..r.y + r.h as i64).contains(&c.0 .1);
  assert!(before.iter().filter(|c| inside(c)).count() > 100, "guard: there is something to clear");
  a.selected = Some(r);
  tap(&mut a, Key::Delete);
  let f = settle(&mut a);
  let now = live(&a);
  assert_eq!(now.iter().filter(|c| inside(c)).count(), 0);
  assert!(now.iter().eq(before.iter().filter(|c| !inside(c))), "outside it: {} cells, {} before", now.len(), before.iter().filter(|c| !inside(c)).count());
  let (cells, uni) = frame_and_universe(&a, &f);
  assert_eq!(cells, uni, "and the frame shows it");
  assert_eq!(a.selected, Some(r), "the selection stays");
  ctrl(&mut a, 'z');
  assert_eq!(live(&a), before);
  // with nothing selected there is nothing to clear
  tap(&mut a, Key::Escape);
  tap(&mut a, Key::Delete);
  assert_eq!(live(&a), before);
}

// ---- the clipboard --------------------------------------------------------------------------------------------------------

/// spec: edit.copy
#[test]
fn a_copy_is_rle_with_its_rule_that_golly_reads_as_the_same_cells() {
  let mut a = app_with(hutton32("misc/squares.rle"));
  let b = a.session.with(|u| u.bounding_box()).expect("live cells");
  // a piece with empty cells at its edges, and states on both sides of RLE's 24
  let r = Rect::new(b.x + 196, b.y - 1, 60, 40);
  a.selected = Some(r);
  ctrl(&mut a, 'c');
  let text = copied(&mut a);
  assert!(text.starts_with("x = 60, y = 40, rule = Hutton32\n"), "{}", text.lines().next().unwrap_or_default());
  let want: Live = live(&a).into_iter().filter(|c| (r.x..r.x + 60).contains(&c.0 .0) && (r.y..r.y + 40).contains(&c.0 .1)).map(|((x, y), s)| ((x - r.x, y - r.y), s)).collect();
  assert!(want.iter().any(|c| c.1 > 24) && want.iter().any(|c| c.1 < 24) && want.len() > 100, "guard: {} cells", want.len());
  assert_eq!(golly::cells(&text), want, "every cell, the empty ones about them too");
  // as Golly reads it
  assert_eq!(from_corner(&golly::run(&text, "copy", 0)), from_corner(&want));
  // two states are Golly's o and b
  let mut a = app_with(scratch("glider-copied.rle", GLIDER.as_bytes()));
  ctrl(&mut a, 'a');
  ctrl(&mut a, 'c');
  assert_eq!(copied(&mut a), "x = 3, y = 3, rule = B3/S23\nbo$2bo$3o!\n");
  assert!(said(&a).contains("3 × 3") && said(&a).contains('5'), "{}", said(&a));
  // a rule from a file is named by that, as a program that reads the text finds it, whatever name it has inside
  scratch("FiledUnder.rule", b"@RULE Inside\n@TABLE\nn_states:3\nneighborhood:vonNeumann\nsymmetries:none\n1,0,0,0,0,2\n");
  let mut b = app_with(scratch("filed-under.rle", b"x = 2, y = 1, rule = FiledUnder\nAB!\n"));
  assert_eq!(b.doc.rule.name(), "Inside", "guard: the two names differ");
  ctrl(&mut b, 'a');
  ctrl(&mut b, 'c');
  assert_eq!(copied(&mut b), "x = 2, y = 1, rule = FiledUnder\nAB!\n");
  // with nothing selected the clipboard keeps what it has
  tap(&mut a, Key::Escape);
  ctrl(&mut a, 'c');
  assert!(matches!(a.message, Some(Message::Refusal(_))) && !a.requests.iter().any(|r| matches!(r, Request::Copy(_))));
}

/// spec: edit.paste
#[test]
fn what_is_on_the_clipboard_is_in_hand_at_the_cursor_and_set_down_on_enter() {
  let mut a = anew("B3/S23");
  // something that lies under it: a full square of nine
  a.session.edit((0..9).map(|i| ((i % 3, i / 3), 1)).collect());
  a.cursor = Some((0, 0));
  let before = live(&a);
  paste(&mut a, GLIDER);
  assert_eq!(hand(&mut a), words("paste", "3 × 3", "edits the start"));
  // the arrows move it, ten cells at a time with Shift; the universe is as it was
  tap(&mut a, Key::Right);
  held(&mut a, Mods::SHIFT, &[Key::Down, Key::Up]);
  let p = a.pattern_in_hand().expect("in hand");
  assert_eq!((p.at, p.grid.w, p.grid.h), ((1, 0), 3, 3));
  assert_eq!((live(&a), a.unsaved()), (before.clone(), None));
  assert!(marks(&a).frames.iter().any(|f| f.hand && f.words == "3 × 3"));
  // set down: what lives of it is there, what is empty of it left what was
  tap(&mut a, Key::Enter);
  let glider = [(1, 0), (2, 1), (0, 2), (1, 2), (2, 2)].map(|(x, y)| (x + 1, y));
  let mut want: Vec<Cell> = before.iter().map(|c| c.0).chain(glider).collect();
  want.sort_by_key(|c| (c.1, c.0));
  want.dedup();
  assert_eq!(live(&a).iter().map(|c| c.0).collect::<Vec<_>>(), want);
  assert_eq!((a.edit.tool.clone(), a.pattern_in_hand().is_none()), (None, true), "and it is out of hand");
  // dropped with Esc it was never there
  paste(&mut a, GLIDER);
  tap(&mut a, Key::Escape);
  tap(&mut a, Key::Enter);
  assert_eq!((a.edit.tool.clone(), live(&a).len()), (None, want.len()));
}

/// spec: edit.paste
#[test]
fn what_is_in_hand_goes_with_the_pointer_and_a_press_sets_it_down() {
  let mut a = anew("B3/S23");
  paste(&mut a, GLIDER);
  let (mut h, _rs) = harness(a);
  let at = at_cell(&h.state().app, (7, -4));
  let view = h.state().app.view;
  common::vis::hover(&mut h, at);
  assert_eq!(h.state().app.pattern_in_hand().map(|p| p.at), Some((7, -4)));
  assert_eq!(live(&h.state().app), []);
  press_at(&mut h, at);
  let set = [((8, -4), 1), ((9, -3), 1), ((7, -2), 1), ((8, -2), 1), ((9, -2), 1)];
  assert_eq!(live(&h.state().app), set);
  // the rest of that press moves nothing
  let to = at + vec2(90.0, 40.0);
  move_to(&mut h, at, to);
  release(&mut h, to);
  assert_eq!((h.state().app.view, live(&h.state().app)), (view, set.to_vec()));
  // and the next one moves the view, as with nothing in hand
  press_at(&mut h, at);
  move_to(&mut h, at, to);
  release(&mut h, to);
  assert_ne!(h.state().app.view, view);
}

/// spec: edit.paste
#[test]
fn a_pattern_in_hand_is_drawn_over_the_cells_before_it_is_set_down() {
  let size = vec2(900.0, 600.0);
  let mut a = App::new(AppConfig { size, settings: apart(size), engines: ghl::Config::cpu(), ..Default::default() });
  made(&mut a, "Hutton32b");
  // under it a row of a state of its own; of the pattern the first cell is empty
  a.session.edit((0..6).map(|x| ((x, 0), 25)).collect());
  settle(&mut a);
  let mut gpu = gpu::Offscreen::new(&a, wgpu::TextureFormat::Rgba16Float).with_marks();
  let px = |a: &App, p: &gpu::Picture, (x, y): Cell| {
    // (the middle of a cell, where its icon has its colour and no frame about it reaches)
    let ([left, top, w, h], _) = (a.universe_box(), a.scale);
    let (cx, cy) = a.view.pixel_of(w, h, x, y);
    let (cx, cy) = ((left + cx) as i64, (top + cy) as i64);
    (-5..5).flat_map(|j| (-5..5).map(move |i| (i, j))).map(|(i, j)| p.at((cx + i) as u32, (cy + j) as u32)).fold([0.0f32; 3], |s, c| [s[0] + c[0], s[1] + c[1], s[2] + c[2]])
  };
  let before = gpu.render(&mut a);
  a.cursor = Some((2, 0));
  paste(&mut a, "x = 3, y = 1, rule = Hutton32b\n.IL!\n");
  let over = gpu.render(&mut a);
  tap(&mut a, Key::Enter);
  tap(&mut a, Key::Escape);
  a.cursor = None;
  settle(&mut a);
  let set = gpu.render(&mut a);
  assert_eq!(live(&a).iter().map(|c| c.1).collect::<Vec<_>>(), [25, 25, 25, 9, 12, 25]);
  // (over what is in hand lies a wash of the warm colour, 7 % of it)
  let near = |a: [f32; 3], b: [f32; 3], most: f32| a.iter().zip(&b).all(|(a, b)| (a - b).abs() <= most * a.max(*b) + 0.6);
  for c in [(3, 0), (4, 0)] {
    let (was, seen, then) = (px(&a, &before, c), px(&a, &over, c), px(&a, &set, c));
    assert!(near(seen, then, 0.08) && !near(seen, was, 0.08), "{c:?}: {was:?} before, {seen:?} in hand, {then:?} set down");
  }
  // where it is empty what lies there is seen, and beside it nothing is changed
  for (c, most) in [((2, 0), 0.5), ((0, 0), 0.01), ((5, 0), 0.01)] {
    let (was, seen) = (px(&a, &before, c), px(&a, &over, c));
    assert!(near(seen, was, most), "{c:?}: {was:?} before, {seen:?} with it in hand");
  }
}

/// spec: edit.paste
#[test]
fn a_clipboard_that_holds_no_pattern_of_this_rule_is_refused_and_says_why() {
  let mut a = anew("B3/S23");
  for (text, why) in [
    ("", "holds no text"),
    ("Dear all", "is no pattern"),
    ("x = 2, y = 1, rule = Hutton32b\nIL!\n", "13 states of Hutton32b"),
    ("x = 9, y = 1\n99999999999999999999o!\n", "edge"),
    ("x = 9, y = 1\n9999999999o!\n", "more than 67,108,864"),
  ] {
    paste(&mut a, text);
    assert!(matches!(a.message, Some(Message::Refusal(_))) && said(&a).contains(why), "{text:?}: {}", said(&a));
    assert_eq!((a.edit.tool.clone(), live(&a)), (None, vec![]));
  }
  // another rule's of states this one has is taken
  paste(&mut a, "x = 2, y = 1, rule = B36/S23\n2o!\n");
  tap(&mut a, Key::Enter);
  assert_eq!(live(&a).len(), 2);
}

// ---- turning --------------------------------------------------------------------------------------------------------------

/// spec: edit.turn
#[test]
fn a_selection_turned_runs_on_as_the_cells_did_turned() {
  let turns: [(Key, Mods, Goes); 4] = [
    (Key::Char('r'), Mods::NONE, |(x, y), (_, h)| (h - 1 - y, x)),
    (Key::Char('r'), Mods::SHIFT, |(x, y), (w, _)| (y, w - 1 - x)),
    (Key::Char('h'), Mods::SHIFT, |(x, y), (w, _)| (w - 1 - x, y)),
    (Key::Char('v'), Mods::SHIFT, |(x, y), (_, h)| (x, h - 1 - y)),
  ];
  // its cells after some generations, as they are
  let part = hutton32("misc/squares.rle");
  let ran = |a: &mut App, n: u64| {
    step(a, n);
    live(a)
  };
  let whole = {
    let mut a = app_with(part.clone());
    ran(&mut a, 96)
  };
  let states = |a: &App, k: usize| a.doc.rule.turned(ghl_ui::app::turn::KEYED[k].1).expect("it turns").states.clone();
  for (k, (key, mods, goes)) in turns.into_iter().enumerate() {
    let mut a = app_with(part.clone());
    ctrl(&mut a, 'a');
    let b = a.selected.expect("the pattern's box");
    held(&mut a, mods, &[key]);
    wait(&mut a, LONG, |a, _| !a.edit.works()).expect("turned");
    let r = a.selected.expect("still selected");
    assert_eq!((r.w, r.h), if k < 2 { (b.h, b.w) } else { (b.w, b.h) });
    let to = states(&a, k);
    let size = (b.w as i64, b.h as i64);
    // each of its cells where the turn takes it, about the box as it was then
    let want: Live = whole.iter().map(|&((x, y), s)| (goes((x - b.x, y - b.y), size), to[s as usize])).collect();
    assert_eq!(from_corner(&ran(&mut a, 96)), from_corner(&want), "turn {k}");
  }
}

/// spec: edit.turn
#[test]
fn what_is_in_hand_is_turned_before_the_selection_and_four_quarters_bring_it_back() {
  let mut a = anew("Hutton32b");
  a.session.edit(vec![((0, 0), 9), ((1, 0), 9)]);
  a.selected = Some(Rect::new(0, 0, 2, 1));
  let clip = "x = 3, y = 1, rule = Hutton32b\n2IL!\n";
  a.cursor = Some((10, 10));
  paste(&mut a, clip);
  let grid = |a: &App| a.pattern_in_hand().map(|p| (p.grid.w, p.grid.h, p.grid.cells.clone())).expect("in hand");
  let was = grid(&a);
  assert_eq!(was, (3, 1, vec![9, 9, 12]));
  let quarter = |a: &mut App| {
    ch(a, 'r');
    wait(a, LONG, |a, _| !a.edit.works()).expect("turned");
  };
  quarter(&mut a);
  // right becomes down, down left; the first cell is at the top
  assert_eq!(grid(&a), (1, 3, vec![12, 12, 11]));
  assert_eq!(live(&a), [((0, 0), 9), ((1, 0), 9)], "the selection was not turned");
  (0..3).for_each(|_| quarter(&mut a));
  assert_eq!(grid(&a), was);
  // put away, the key is the selection's: 2 × 1 stands up about its middle
  tap(&mut a, Key::Escape);
  quarter(&mut a);
  assert_eq!((live(&a), a.selected), (vec![((0, 0), 12), ((0, 1), 12)], Some(Rect::new(0, 0, 1, 2))));
  ctrl(&mut a, 'z');
  assert_eq!(live(&a), [((0, 0), 9), ((1, 0), 9)]);
}

/// A tile picked in a visual is a selection like any other: copied, cleared and turned.
/// spec: edit.select, edit.copy, edit.clear, edit.turn
#[test]
fn a_tile_picked_in_a_visual_is_a_selection_too() {
  let mut a = app_with(hutton32("misc/squares.rle"));
  let of = |cells: Live| -> (Live, Live) { cells.into_iter().partition(|c| (512..576).contains(&c.0 .0) && (256..320).contains(&c.0 .1)) };
  let (inside, outside) = of(live(&a));
  assert!(inside.len() > 100, "guard: {} cells", inside.len());
  a.pick(Thing::Tile(512, 256));
  assert_eq!((a.selected, marks(&a).frames.iter().map(|f| f.words.as_str()).collect::<Vec<_>>()), (Some(Rect::new(512, 256, 64, 64)), vec!["64 × 64"]));
  ctrl(&mut a, 'c');
  let text = copied(&mut a);
  assert_eq!(golly::cells(&text), inside.iter().map(|&((x, y), s)| ((x - 512, y - 256), s)).collect::<Vec<_>>());
  ch(&mut a, 'r');
  wait(&mut a, LONG, |a, _| !a.edit.works()).expect("turned");
  let (turned, about) = of(live(&a));
  assert_eq!((turned.len(), about), (inside.len(), outside.clone()));
  let to = a.doc.rule.turned(ghl::Turn::Right).expect("it turns").states.clone();
  assert!(inside.iter().all(|&((x, y), s)| turned.contains(&((512 + 319 - y, 256 + x - 512), to[s as usize]))));
  tap(&mut a, Key::Delete);
  assert_eq!(of(live(&a)), (vec![], outside));
}

/// The right button over the cells offers what can be done with what is in hand or selected before what it offers of the view.
/// spec: edit.turn, edit.clear, edit.state
#[test]
fn the_right_button_offers_first_what_is_done_with_what_is_in_hand() {
  let mut a = anew("Hutton32b");
  a.session.edit(vec![((0, 0), 9), ((1, 0), 9), ((2, 0), 9)]);
  a.selected = Some(Rect::new(0, 0, 3, 1));
  let (mut h, _rs) = harness(a);
  let at = at_cell(&h.state().app, (1, 0));
  let offered = |h: &mut egui_kittest::Harness<'static, World>, n: usize| -> Vec<String> {
    move_to(h, at, at);
    for pressed in [true, false] {
      h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: Default::default() });
      h.run_steps(1);
    }
    h.run_steps(2);
    h.state().app.palette_rows().iter().take(n).map(|r| r.action.clone().expect("a command")).collect()
  };
  assert_eq!(offered(&mut h, 4), ["edit.copy", "edit.clear", "edit.turn-right", "edit.turn-left"]);
  // and a press on a row does it
  click(&mut h, "Turn right");
  wait(&mut h.state_mut().app, LONG, |a, _| !a.edit.works() && a.selected == Some(Rect::new(1, -1, 1, 3))).expect("turned about its middle");
  assert_eq!(live(&h.state().app), [((1, -1), 12), ((1, 0), 12), ((1, 1), 12)]);
  apply(&mut h, Command::act("edit.draw"));
  assert_eq!(offered(&mut h, 3), ["edit.take", "edit.state", "edit.draw"]);
  tap(&mut h.state_mut().app, Key::Escape);
  paste(&mut h.state_mut().app, "x = 1, y = 1, rule = Hutton32b\nI!\n");
  assert_eq!(offered(&mut h, 2), ["edit.set", "edit.turn-right"]);
  for _ in 0..3 {
    tap(&mut h.state_mut().app, Key::Escape);
  }
  assert_eq!(offered(&mut h, 1), ["view.cursor"], "with nothing in hand and nothing selected, the view's");
}

/// At the universe's edge, 2^61 cells from the origin, what would reach past it is refused, and what lies in it is done.
/// spec: edit.paste, edit.turn, edit.clear, edit.draw
#[test]
fn at_the_universes_edge_nothing_is_lost_without_a_word() {
  let mut a = anew("B3/S23");
  let end = (1i64 << 61) - 1;
  a.cursor = Some((end, end));
  a.apply(Command::act("view.follow"));
  a.apply(Command::act("view.follow"));
  ch(&mut a, 'd');
  tap(&mut a, Key::Enter);
  // (no farther than its last cell)
  held(&mut a, Mods::SHIFT, &[Key::Right, Key::Down]);
  assert_eq!((a.cursor, live(&a)), (Some((end, end)), vec![((end, end), 1)]));
  tap(&mut a, Key::Escape);
  paste(&mut a, GLIDER);
  tap(&mut a, Key::Enter);
  assert!(said(&a).contains("past the universe's edge") && a.pattern_in_hand().is_some(), "{}", said(&a));
  held(&mut a, Mods::SHIFT, &[Key::Left, Key::Up]);
  tap(&mut a, Key::Enter);
  assert_eq!((live(&a).len(), a.pattern_in_hand().is_none()), (6, true), "{}", said(&a));
  // a selection three cells high at the edge, turned: it would be nine high
  let r = Rect::new(end - 8, end - 2, 9, 3);
  a.selected = Some(r);
  let was = live(&a);
  ch(&mut a, 'r');
  wait(&mut a, LONG, |a, _| !a.edit.works()).expect("answered");
  assert_eq!((said(&a).contains("past the universe's edge"), live(&a), a.selected), (true, was, Some(r)), "{}", said(&a));
  tap(&mut a, Key::Delete);
  assert!(live(&a).iter().all(|c| c.0 .1 < end - 2));
  // from one corner of the universe to the other
  a.selected = Some(Rect::new(-(1 << 61), -(1 << 61), 1 << 62, 1 << 62));
  a.edit.tool = None;
  ctrl(&mut a, 'c');
  assert!(said(&a).contains("4,611,686,018,427,387,904"), "{}", said(&a));
  tap(&mut a, Key::Delete);
  assert_eq!(live(&a), []);
  ctrl(&mut a, 'z');
  ctrl(&mut a, 'z');
  assert_eq!(live(&a).len(), 6);
}

/// spec: edit.turn
#[test]
fn a_rule_that_has_no_such_turn_refuses_and_changes_nothing() {
  scratch("W110u.rule", b"@RULE W110u\n@TABLE\nn_states:2\nneighborhood:oneDimensional\nsymmetries:none\n1,1,1,0\n0,0,1,1\n");
  let mut a = app_with(scratch("oneway.rle", b"x = 3, y = 1, rule = W110u\nobo!\n"));
  ctrl(&mut a, 'a');
  let before = live(&a);
  ch(&mut a, 'r');
  wait(&mut a, LONG, |a, _| !a.edit.works()).expect("an answer");
  assert!(matches!(a.message, Some(Message::Refusal(_))) && said(&a).contains("W110u"), "{}", said(&a));
  assert_eq!((live(&a), a.unsaved()), (before, None));
}

// ---- back and forward -----------------------------------------------------------------------------------------------------

/// spec: edit.undo
#[test]
fn the_cells_and_the_generation_before_an_edit_come_back_and_forward_again() {
  let mut a = app_with(scratch("glider-undo.rle", GLIDER.as_bytes()));
  let mut then = vec![(0, live(&a))];
  // an edit at the start, one after a run, one after another
  let mut after = Vec::new();
  for (i, run) in [0u64, 40, 25].into_iter().enumerate() {
    if run > 0 {
      step(&mut a, run);
      then.push((generation(&mut a), live(&a)));
    }
    a.cursor = Some((60 + 5 * i as i64, -30));
    ch(&mut a, 'd');
    held(&mut a, Mods::SHIFT, &[Key::Right, Key::Right]);
    tap(&mut a, Key::Escape);
    after.push((generation(&mut a), live(&a)));
  }
  step(&mut a, 7);
  for i in (0..3).rev() {
    ctrl(&mut a, 'z');
    assert_eq!((generation(&mut a), live(&a)), then[i], "taken back, edit {i}");
    assert!(said(&a).contains("3 cells of state 1 drawn"), "{}", said(&a));
  }
  assert_eq!(a.unsaved(), None, "the pattern is as its file has it");
  ctrl(&mut a, 'z');
  assert!(said(&a).contains("nothing to undo"), "{}", said(&a));
  for (i, want) in after.iter().enumerate() {
    ctrl(&mut a, 'y');
    assert_eq!((generation(&mut a), live(&a)), *want, "done again, edit {i}");
  }
  ctrl(&mut a, 'y');
  assert!(said(&a).contains("nothing to redo"), "{}", said(&a));
  // the view, the speed and what is open are no part of it
  let (view, state) = (a.view, a.edit.state);
  ch(&mut a, '-');
  ctrl(&mut a, 'z');
  assert_ne!(a.view, view);
  assert_eq!(a.edit.state, state);
}

/// spec: edit.undo
#[test]
fn the_last_hundred_edits_come_back_and_what_was_learned_is_kept() {
  let mut a = app_with(hutton32("misc/squares.rle"));
  hold(&mut a, EngineKind::Host);
  let made = |a: &App| a.session.with(|u| u.work().nodes);
  let none = made(&a);
  step(&mut a, 512);
  let first = made(&a) - none;
  assert!(first > 1000, "guard: {first} nodes");
  a.cursor = Some((-40, -40));
  ch(&mut a, 'd');
  let mut states = vec![live(&a)];
  for _ in 0..104 {
    tap(&mut a, Key::Enter);
    tap(&mut a, Key::Right);
    states.push(live(&a));
  }
  for i in (4..104).rev() {
    ctrl(&mut a, 'z');
    if i % 9 == 4 {
      assert_eq!(live(&a), states[i], "after {i} edits");
    }
  }
  ctrl(&mut a, 'z');
  assert!(said(&a).contains("nothing to undo"), "a hundred, and no more: {}", said(&a));
  (0..100).for_each(|_| ctrl(&mut a, 'y'));
  assert_eq!((generation(&mut a), live(&a)), (512, states[104].clone()), "and forward again to the last");
  // the run up to there again: its nodes are memoized still
  a.apply(Command::act("run.rewind"));
  let before = made(&a);
  step(&mut a, 512);
  let again = made(&a) - before;
  assert!(again * 10 < first, "{again} nodes made anew, {first} the first time");
}

/// The states kept have a share of the memory: where it is full the oldest go, and undo says so in place of doing nothing.
/// spec: edit.undo
#[test]
fn where_the_oldest_steps_had_to_go_undo_says_so() {
  let mut engines = ghl::Config { host_memory_limit: 64 << 20, ..ghl::Config::cpu() };
  engines.tuning.memory.kept_share = 0.005;
  let mut a = App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), engines, settings: settings(), ..Default::default() });
  a.apply(Command::value("file.soup", "260x220 B3/S23 7"));
  hold(&mut a, EngineKind::HostCells);
  a.cursor = Some((-9, -9));
  ch(&mut a, 'd');
  for i in 0..41 {
    if i == 40 {
      // (what a state takes is known once a thread of the engine's has it: with all of them there the next one kept makes room)
      let newest = a.edit.steps.newest().expect("a step").after.clone();
      a.session.copy_of(&newest).expect("the newest state is kept");
    }
    step(&mut a, 6);
    tap(&mut a, Key::Enter);
  }
  settle(&mut a);
  let mut back = 0;
  while a.can("edit.undo").is_ok() {
    ctrl(&mut a, 'z');
    settle(&mut a);
    back += 1;
    assert_eq!(generation(&mut a), 6 * (42 - back), "{back} taken back");
  }
  // (how many that thread had room made for is its own pace's affair)
  assert!(back < 41, "guard: all of them were still there");
  let there = (generation(&mut a), live(&a));
  ctrl(&mut a, 'z');
  assert!(said(&a).contains("Not undone") && said(&a).contains("more memory than is kept for them"), "{}", said(&a));
  assert_eq!((generation(&mut a), live(&a)), there, "and nothing else happens");
  // those there are go forward again to the last
  (0..back).for_each(|_| ctrl(&mut a, 'y'));
  assert_eq!(generation(&mut a), 246, "{}", said(&a));
}

/// spec: edit.start
#[test]
fn an_edit_at_the_start_belongs_to_it_and_one_of_the_run_does_not() {
  let mut a = app_with(scratch("glider-start.rle", GLIDER.as_bytes()));
  a.cursor = Some((40, 0));
  ch(&mut a, 'd');
  held(&mut a, Mods::SHIFT, &[Key::Right, Key::Right]);
  let start = live(&a);
  assert_eq!(start.len(), 5 + 3);
  assert_eq!(hand(&mut a), words("draw", "1", "edits the start"));
  step(&mut a, 30);
  assert_eq!(hand(&mut a), words("draw", "1", "edits this run"));
  // drawn in the run, it is gone with the run
  a.cursor = Some((80, 0));
  held(&mut a, Mods::SHIFT, &[Key::Down, Key::Down]);
  tap(&mut a, Key::Escape);
  a.apply(Command::act("run.rewind"));
  assert_eq!((generation(&mut a), live(&a)), (0, start.clone()));
  // and undo goes back to before the start's own edit, which a rewind then has
  for _ in 0..2 {
    ctrl(&mut a, 'z');
  }
  assert_eq!((generation(&mut a), live(&a).len()), (0, 5));
  step(&mut a, 9);
  a.apply(Command::act("run.rewind"));
  assert_eq!((generation(&mut a), live(&a).len()), (0, 5));
}

// ---- a new universe, and files --------------------------------------------------------------------------------------------

/// spec: edit.new
#[test]
fn a_new_universe_is_empty_at_generation_0_under_the_rule_chosen() {
  let mut a = app();
  let old = a.doc.rule.name().to_string();
  step(&mut a, 5);
  // the rule that runs is offered first
  ctrl(&mut a, 'n');
  let rows = a.palette_rows();
  assert!(rows[0].label.contains(&old), "{:?}", rows[0]);
  tap(&mut a, Key::Enter);
  settle(&mut a);
  assert_eq!((generation(&mut a), live(&a), a.doc.rule.name(), a.doc.path.clone()), (0, vec![], old.as_str(), None));
  assert_eq!((a.view.scale, a.unsaved()), (Scale::Px(16), None));
  // another by its name
  ctrl(&mut a, 'n');
  type_text(&mut a, "B36/S23");
  tap(&mut a, Key::Enter);
  settle(&mut a);
  assert_eq!((generation(&mut a), live(&a), a.doc.rule.name()), (0, vec![], "B36/S23"));
  // it runs, and what is drawn in it lives by that rule
  a.cursor = Some((0, 0));
  paste(&mut a, "x = 3, y = 2\n3o$3o!\n");
  tap(&mut a, Key::Enter);
  step(&mut a, 1);
  let mut u = Universe::new(Rule::named("B36/S23").unwrap(), ghl::Config::cpu()).unwrap();
  u.set_cells(&[0, 1, 2, 3, 4, 5].map(|i| ((i % 3, i / 3), 1)));
  u.step(1);
  assert_eq!(live(&a), live_of_universe(&u));
  // a name no rule has leaves the universe as it is
  a.apply(Command::value("file.new", "NoSuchRule"));
  assert!(matches!(a.message, Some(Message::Refusal(_))));
  assert_eq!(generation(&mut a), 1);
}

/// Saved by the keys as `path`.
fn save_as(a: &mut App, path: &Path) {
  save_as_begun(a, path);
  wait(a, LONG, |a, _| !a.saving.writes()).expect("written");
}
/// The same, and nobody waits for it to be written.
fn save_as_begun(a: &mut App, path: &Path) {
  ctrl(a, 's');
  let p = a.palette.as_mut().expect("a name is asked for");
  p.text = path.display().to_string().into();
  tap(a, Key::Enter);
}

/// spec: edit.save
#[test]
fn the_file_holds_the_universe_on_screen_and_opening_it_gives_the_same_cells() {
  let dir = scratch("saved.txt", b"").parent().expect("a folder").to_path_buf();
  for (pattern, steps) in [(hutton32("misc/squares.rle"), 77), (scratch("glider-saved.rle", GLIDER.as_bytes()), 400)] {
    for ending in ["rle", "mc", "rle.gz", "mc.gz"] {
      let mut a = app_with(pattern.clone());
      a.cursor = Some((-9, -3));
      ch(&mut a, 'd');
      tap(&mut a, Key::Enter);
      step(&mut a, steps);
      let want = live(&a);
      let to = dir.join(format!("saved-{steps}.{ending}"));
      save_as(&mut a, &to);
      assert!(said(&a).contains(&format!("saved-{steps}.{ending}, generation {steps}")), "{}", said(&a));
      assert_eq!((a.doc.path.clone(), a.doc.name.clone(), a.unsaved()), (Some(to.clone()), format!("saved-{steps}.{ending}"), None));
      assert_eq!((generation(&mut a), live(&a)), (steps, want.clone()), "the run goes on from where it was");
      let mut b = app_with(to.clone());
      assert_eq!((live(&b), b.doc.rule.name()), (want.clone(), a.doc.rule.name()), "{ending}: the same cells, in their places");
      // and from there both are one universe
      step(&mut a, 33);
      step(&mut b, 33);
      assert_eq!(live(&a), live(&b), "{ending}: run on");
    }
  }
}

/// The universes of the paper's suite, off the origin and on from their start, saved and opened again: every live cell of each by its place and its
/// state, in both kinds of file.
/// spec: edit.save
#[test]
fn every_universe_of_the_suite_saved_and_opened_again_has_the_same_cells() {
  let dirs = patterns::known_folders().1;
  let dir = scratch("suite.txt", b"").parent().expect("a folder").to_path_buf();
  let (all, mut as_rle) = (suite_patterns(), 0);
  for &k in &all {
    let c = &results().suite[k];
    let rule = patterns::find_rule(&c.rule, None, &dirs).unwrap_or_else(|r| panic!("{}: {}", c.rule, r.sentence())).0;
    let pattern = match c.soup() {
      Some((side, seed)) => ghl::Pattern::Cells(harness_soup(side, seed)),
      None => {
        let p = c.found().unwrap_or_else(|| panic!("{} is not in the library", c.file));
        patterns::open_under(&p, Some(&Under::Named(c.rule.clone())), &dirs, &Default::default()).unwrap_or_else(|r| panic!("{}", r.sentence())).pattern
      }
    };
    let mut u = Universe::new(rule, ghl::Config::cpu()).expect("a universe");
    u.load(&pattern, (-777, 12_345)).expect("loaded");
    drop(pattern);
    // (an even number of them: a rule whose generations alternate is saved at those alone)
    u.step(64);
    let b = u.bounding_box().unwrap_or_else(|| panic!("{} lives", c.name));
    let was = (u.generation(), b, u.fingerprint());
    // (the engine writes an RLE from the whole of its box, a byte a cell: the two largest would take most of a computer's memory here)
    let rows = b.w * b.h <= 1 << 28;
    as_rle += usize::from(rows);
    for ending in ["mc", "rle"].into_iter().take(1 + usize::from(rows)) {
      let to = dir.join(format!("suite.{ending}"));
      let bytes = Writes { of: &u, rule: &c.rule, remarks: &Remarks::default() }.bytes(patterns::kind(&to)).unwrap_or_else(|why| panic!("{}, {ending}: {why}", c.name));
      std::fs::write(&to, bytes).expect("written");
      let o = patterns::open(&to, &dirs, &Default::default()).unwrap_or_else(|r| panic!("{}: {}", c.name, r.sentence()));
      let mut v = Universe::new(o.rule, ghl::Config::cpu()).expect("a universe");
      v.load(&o.pattern, o.at).expect("loaded");
      assert_eq!((64, v.bounding_box().expect("it lives"), v.fingerprint()), was, "{}, {ending}", c.name);
      assert_eq!(v.rule().name(), u.rule().name(), "{}, {ending}", c.name);
    }
  }
  assert_eq!((all.len(), as_rle), (38, 36));
}

/// A universe whose box is too large to be written row by row is refused as RLE, with its size and what helps, and no file is made; the same name
/// for a macrocell takes it.
/// spec: edit.save
#[test]
fn a_box_too_large_for_rle_is_refused_by_its_size_and_saved_as_macrocell() {
  let mut a = anew(STAYS);
  a.session.edit(vec![((0, 0), 1), (((1 << 20) - 1, 99_999), 1)]);
  settle(&mut a);
  let to = scratch("large.rle", b"");
  std::fs::remove_file(&to).expect("a name with no file");
  save_as(&mut a, &to);
  let Some(Message::Refusal(r)) = &a.message else { panic!("refused: {}", said(&a)) };
  assert_eq!(
    r.sentence(),
    "Not saved: large.rle: its box is 1,048,576 × 100,000 cells, and an RLE is written of 1,073,741,824 at the most. Give it a name that ends in .mc: macrocell has room for it."
  );
  assert!(!files::exists(&to) && a.unsaved().is_none() && a.doc.path.is_none(), "no file, and the pattern is as it was");
  let to = to.with_extension("mc");
  save_as(&mut a, &to);
  let want = live_at_corners(&a);
  assert_eq!(live_at_corners(&app_with(to)), want);
}

/// How many cells live, and the first and the last of their box: of one too large to be read whole.
fn live_at_corners(a: &App) -> (u128, Option<Rect>, [u8; 2]) {
  a.session.with(|u| {
    let b = u.bounding_box();
    let at = |x: i64, y: i64| {
      let mut out = [0u8; 1];
      u.read_region(Rect::new(x, y, 1, 1), &mut out);
      out[0]
    };
    (u.population(), b, b.map_or([0; 2], |b| [at(b.x, b.y), at(b.x + b.w as i64 - 1, b.y + b.h as i64 - 1)]))
  })
}

/// What a person added to a pattern is in their settings, and a file of its cells has none of it: the same bytes with it and without, and no
/// folder's name in them.
/// spec: edit.save
#[test]
fn nothing_of_a_persons_settings_is_in_a_file_saved() {
  let saved = |name: &str, own: &dyn Fn(&mut App)| {
    let mut a = app_with(scratch(name, GLIDER.as_bytes()));
    own(&mut a);
    step(&mut a, 4);
    ["rle", "mc"].map(|ending| {
      let to = scratch(name, GLIDER.as_bytes()).with_file_name(format!("of-{name}.{ending}"));
      save_as(&mut a, &to);
      std::fs::read_to_string(to).expect("text")
    })
  };
  let plain = saved("plain.rle", &|_| {});
  let own = saved("own.rle", &|a| {
    a.apply(Command::value("run.set-tick", "98765"));
    ch(a, 'm');
    ch(a, '3');
    a.settings.folders.rules.push(std::env::temp_dir());
    let notes = a.settings.patterns.values().next().expect("something is kept of the pattern");
    assert!(notes.tick == Some(98765) && notes.kept.len() == 1, "guard: {notes:?}");
    // a colour of a state, of the program's own, an arrangement with a name, a key
    let (rule, odd) = (a.doc.rule.clone(), ghl_ui::settings::Rgb([0x12, 0xab, 0x9c]));
    a.settings.palettes.give(&rule, 1, odd);
    a.settings.theme.accent = Some(odd);
    assert!(a.keep_arrangement("Of my own"));
    a.settings.keys.insert("run.step".into(), "Ctrl+9".into());
    assert_eq!(a.settings.palettes.one(&rule, 1), [0x12, 0xab, 0x9c, 255], "guard: the state is drawn in it");
  });
  assert_eq!(plain, own);
  for t in &own {
    let person = files::home().file_name().expect("a folder of a person's own").to_string_lossy().into_owned();
    assert!(!t.contains(&person) && !t.contains('\\') && !t.contains("98765"), "{t}");
    assert!(!t.to_lowercase().contains("12ab9c") && !t.contains("Of my own"), "{t}");
  }
}

/// spec: edit.save
#[test]
fn what_is_saved_is_what_was_there_as_saving_was_asked_for() {
  let mut a = anew(STAYS);
  a.session.edit(vec![((0, 0), 1)]);
  ch(&mut a, 'd');
  tap(&mut a, Key::Enter);
  let want = live(&a);
  // the name is typed while the run goes on, and something is drawn meanwhile
  tap(&mut a, Key::Space);
  wait(&mut a, LONG, |_, f| f.generation > 0).expect("plays");
  tap(&mut a, Key::Space);
  let at = generation(&mut a);
  ctrl(&mut a, 's');
  let file = scratch("meanwhile.rle", b"");
  std::fs::remove_file(&file).expect("a name with no file");
  a.session.play();
  a.session.edit(vec![((9, 9), 1)]);
  wait(&mut a, LONG, |_, f| f.generation > at).expect("plays on");
  a.palette.as_mut().expect("a name is asked for").text = file.display().to_string().into();
  tap(&mut a, Key::Enter);
  wait(&mut a, LONG, |a, _| !a.saving.writes()).expect("written");
  a.session.pause();
  let b = app_with(file);
  assert_eq!(live(&b), want);
  assert!(said(&a).contains(&format!("generation {}", ghl_ui::app::values::group(at))), "{}", said(&a));
}

/// spec: edit.save
#[test]
fn a_file_that_is_there_is_asked_about_before_it_is_replaced() {
  let mut a = app_with(scratch("glider-over.rle", GLIDER.as_bytes()));
  a.cursor = Some((9, 9));
  ch(&mut a, 'd');
  tap(&mut a, Key::Enter);
  let other = scratch("other.rle", b"x = 1, y = 1, rule = B3/S23\no!\n");
  let bytes = || std::fs::read(&other).expect("it is there");
  let was = bytes();
  ctrl(&mut a, 's');
  a.palette.as_mut().expect("a name is asked for").text = other.display().to_string().into();
  tap(&mut a, Key::Enter);
  assert!(matches!(&a.question, Some(Question::Replace(p)) if *p == other), "{:?}", a.question);
  // Esc leaves it as it is, and asks for another name
  tap(&mut a, Key::Escape);
  a.tick(a.now + 0.1);
  assert_eq!((a.question.is_none(), a.palette.is_some(), a.saving.writes(), bytes()), (true, true, false, was.clone()));
  assert!(a.unsaved().is_some());
  tap(&mut a, Key::Escape);
  // R replaces it; saved there once in this sitting, it is this pattern's and nobody is asked again
  ctrl(&mut a, 's');
  a.palette.as_mut().expect("a name is asked for").text = other.display().to_string().into();
  tap(&mut a, Key::Enter);
  ch(&mut a, 'r');
  wait(&mut a, LONG, |a, _| !a.saving.writes()).expect("written");
  assert!(bytes() != was && a.unsaved().is_none());
  let one = bytes();
  a.cursor = Some((20, 20));
  tap(&mut a, Key::Enter);
  save_as(&mut a, &other);
  assert!(a.question.is_none() && bytes() != one);
}

/// spec: edit.save
#[test]
fn a_name_asked_for_one_universe_never_names_another() {
  let other = scratch("block-other.rle", b"x = 2, y = 2, rule = B3/S23\n2o$2o!\n");
  let there = scratch("there.rle", b"x = 1, y = 1, rule = B3/S23\no!\n");
  let (new, kept) = (there.with_file_name("not-there.rle"), std::fs::read(&there).expect("it is there"));
  let _ = std::fs::remove_file(&new);
  // the palette with a name, the question about a file that is there, Windows' dialog: another pattern dropped on the window meanwhile
  for how in ["the palette", "the question", "the dialog"] {
    let mut a = app_with(scratch("glider-named.rle", GLIDER.as_bytes()));
    ctrl(&mut a, 's');
    match how {
      "the question" => a.palette.as_mut().expect("a name is asked for").text = there.display().to_string().into(),
      _ => a.palette.as_mut().expect("a name is asked for").text = new.display().to_string().into(),
    }
    match how {
      "the question" => tap(&mut a, Key::Enter),
      "the dialog" => ctrl(&mut a, 's'),
      _ => {}
    }
    match how {
      "the palette" => assert!(a.palette.is_some()),
      "the question" => assert!(matches!(a.question, Some(Question::Replace(_)))),
      _ => assert!(a.requests.iter().any(|r| matches!(r, Request::SaveDialog(p) if *p == new)), "{:?}", a.requests),
    }
    a.apply(Command::Drop(other.clone()));
    wait(&mut a, LONG, |a, _| a.doc.name == "block-other.rle").expect("opened");
    assert_eq!((a.palette.is_none(), a.question.is_none()), (true, true), "{how}");
    a.apply(Command::SaveTo(Some(new.clone())));
    assert!(said(&a).contains("no longer on screen"), "{how}: {}", said(&a));
    a.tick(a.now + 0.1);
    assert_eq!((a.saving.writes(), new.exists(), std::fs::read(&there).expect("it is there")), (false, false, kept.clone()), "{how}");
  }
  // and while another is being read there is nothing to save
  let mut a = app_with(scratch("glider-named.rle", GLIDER.as_bytes()));
  a.apply(Command::value("file.open", &other.display().to_string()));
  assert_eq!(a.doc.name, "glider-named.rle", "guard: it is being read");
  ctrl(&mut a, 's');
  assert!(a.palette.is_none() && said(&a).contains("another pattern is being read"), "{}", said(&a));
}

/// spec: edit.save
#[test]
fn nothing_ends_while_a_file_is_written() {
  let mut a = app_with(hutton32("misc/squares.rle"));
  let want = from_corner(&live(&a));
  let to = scratch("squares-whole.mc", b"");
  std::fs::remove_file(&to).expect("it was there");
  save_as_begun(&mut a, &to);
  // (its rule changed at once, which is another session, and the window closed)
  a.apply(Command::value("file.rule", "Hutton32b"));
  a.apply(Command::Window(Request::Quit));
  wait(&mut a, LONG, |a, _| a.quit).expect("it ends");
  assert_eq!(from_corner(&live(&app_with(to))), want);
}

// ---- nothing lost unasked -------------------------------------------------------------------------------------------------

/// A glider's file with one cell drawn beside it, not saved.
fn drawn_beside(name: &str) -> (App, PathBuf) {
  let file = scratch(name, GLIDER.as_bytes());
  let mut a = app_with(file.clone());
  a.cursor = Some((9, 9));
  ch(&mut a, 'd');
  tap(&mut a, Key::Enter);
  tap(&mut a, Key::Escape);
  assert_eq!(live(&a).len(), 6);
  (a, file)
}

/// spec: edit.unsaved
#[test]
fn another_pattern_opened_over_edits_asks_once_and_takes_one_key() {
  let other = scratch("block.rle", b"x = 2, y = 2, rule = B3/S23\n2o$2o!\n");
  let open = |a: &mut App| a.apply(Command::value("file.open", &other.display().to_string()));
  // Esc stays
  let (mut a, file) = drawn_beside("glider-ask.rle");
  assert!(a.build().unsaved, "its name is marked");
  open(&mut a);
  let q = a.build().question.clone().expect("a question");
  assert!(q.title.contains("glider-ask.rle") && q.words.contains("block.rle") && q.bold.contains("1 edit"), "{q:?}");
  assert_eq!(q.answers.iter().map(|a| (a.label, a.key)).collect::<Vec<_>>(), [("Save", "S"), ("Discard", "D"), ("Stay", "Esc")]);
  // until it is answered the keys are its own, and the universe goes on under it
  tap(&mut a, Key::Space);
  assert!(!a.session.status().running && a.question.is_some());
  tap(&mut a, Key::Escape);
  settle(&mut a);
  assert_eq!((a.question.is_none(), a.doc.path.as_deref(), live(&a).len()), (true, Some(file.as_path()), 6));
  // D goes on without them
  open(&mut a);
  ch(&mut a, 'd');
  wait(&mut a, LONG, |a, _| a.doc.name == "block.rle").expect("opened");
  assert_eq!((live(&a).len(), a.unsaved(), a.build().unsaved), (4, None, false));
  assert_eq!(std::fs::read(&file).expect("its file"), GLIDER.as_bytes(), "and the file is as it was");
  // S saves and goes on
  let (mut a, file) = drawn_beside("glider-save.rle");
  let want = live(&a);
  open(&mut a);
  ch(&mut a, 's');
  wait(&mut a, LONG, |a, _| a.doc.name == "block.rle").expect("saved, and opened");
  assert_eq!(live(&app_with(file)), want);
  // with nothing unsaved nobody is asked
  open(&mut a);
  assert!(a.question.is_none());
}

/// spec: edit.unsaved
#[test]
fn quitting_and_reading_the_file_again_ask_too_and_a_new_universe() {
  for (what, by) in [("file.reload", Command::act("file.reload")), ("quit", Command::Window(Request::Quit)), ("file.new", Command::value("file.new", "B3/S23"))] {
    let (mut a, _) = drawn_beside("glider-leave.rle");
    a.apply(by.clone());
    assert!(matches!(a.question, Some(Question::Unsaved(_))), "{what}");
    assert!(!a.quit && live(&a).len() == 6, "{what}: nothing has gone yet");
    // (an edit taken back leaves nothing to ask about)
    tap(&mut a, Key::Escape);
    ctrl(&mut a, 'z');
    assert_eq!(a.unsaved(), None);
    a.apply(by);
    assert!(a.question.is_none(), "{what}");
    match what {
      "quit" => assert!(a.quit),
      "file.new" => assert_eq!(live(&a), []),
      _ => {
        wait(&mut a, LONG, |a, _| live(a).len() == 5).expect("read again");
      }
    }
  }
}

/// spec: edit.unsaved
#[test]
fn the_question_is_drawn_with_its_answers_and_a_press_gives_one() {
  let (a, _) = drawn_beside("glider-press.rle");
  let (mut h, _rs) = harness(a);
  let other = scratch("block-press.rle", b"x = 2, y = 2, rule = B3/S23\n2o$2o!\n");
  apply(&mut h, Command::value("file.open", &other.display().to_string()));
  assert!(has(&h, "Save") && has(&h, "Discard") && has(&h, "Stay"));
  click(&mut h, "Stay");
  assert!(h.state().app.question.is_none() && h.state().app.doc.name == "glider-press.rle");
  apply(&mut h, Command::value("file.open", &other.display().to_string()));
  click(&mut h, "Discard");
  wait(&mut h.state_mut().app, LONG, |a, _| a.doc.name == "block-press.rle").expect("opened");
}

// ---- on the GPU -----------------------------------------------------------------------------------------------------------

/// spec: edit.on-gpu
#[test]
fn a_cell_drawn_while_the_gpu_runs_is_in_the_next_frame_and_the_gpu_keeps_the_state() {
  let (_rs, mut hooks) = gpu_render_state();
  // (its frames are cut to the host, where a test reads them)
  let session = hooks.session.take().expect("the session's hook");
  hooks.session = Some(std::sync::Arc::new(move |s: &ghl::live::Session| {
    session(s);
    s.set_frame_device(None);
  }));
  let size = vec2(1280.0, 720.0);
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, hooks, settings: apart(size), ..Default::default() });
  wait(&mut a, Duration::from_secs(300), |a, _| !matches!(a.session.status().gpu, ghl::live::GpuState::Compiling | ghl::live::GpuState::None))
    .expect("the kernels are ready or have failed");
  if !matches!(a.session.status().gpu, ghl::live::GpuState::Ready { .. }) {
    return;
  }
  hold(&mut a, EngineKind::GpuSharedTile);
  let b = a.session.with(|u| u.bounding_box()).expect("live cells");
  a.view = ViewState::centred(b.x - 10, b.y - 10, Scale::Px(8));
  a.send_view();
  tap(&mut a, Key::Space);
  wait(&mut a, LONG, |_, f| f.generation > 100 && f.holder.on_gpu()).expect("the GPU runs it");
  a.cursor = Some((b.x - 20, b.y - 20));
  ch(&mut a, 'd');
  ch(&mut a, 'e');
  // (a state that stays where nothing is about it)
  type_text(&mut a, "9");
  tap(&mut a, Key::Enter);
  for i in 0..20 {
    let c = a.cursor.expect("the cursor");
    tap(&mut a, Key::Enter);
    // (one frame may have been on its way as the edit was sent: every one after it has the cell, and is the GPU's)
    let seq = a.session.frame().seq;
    let mut without = Vec::new();
    let f = wait(&mut a, LONG, |_, f| {
      if f.seq > seq + 1 && shows(f, c) != Some(9) {
        without.push(f.seq - seq);
      }
      f.seq > seq + 1 && shows(f, c) == Some(9)
    });
    assert_eq!((f.is_some(), without), (true, vec![]), "cell {i}: the frames that lack it");
    assert!(f.is_some_and(|f| f.holder.on_gpu()), "cell {i}: the frame that has it is not the GPU's");
    tap(&mut a, Key::Right);
    tap(&mut a, Key::Right);
  }
  assert!(a.session.status().running && a.session.status().holder.on_gpu());
}

// ---- the whole of it ------------------------------------------------------------------------------------------------------

/// Golly's side of it. What `bgolly` (5.1) makes of a file is kept beside the tests (`golly/`), so that they need no Golly; where it is
/// installed it is asked again, and has to say the same.
mod golly {
  use super::*;

  const PROGRAM: &str = "C:/Program Files/golly-5.1-win-64bit/bgolly.exe";

  /// The live cells of an RLE as Golly writes one, read by nothing of the program's: rows and columns from its corner.
  pub fn cells(rle: &str) -> Live {
    let body: String = rle.lines().filter(|l| !l.starts_with('#') && !l.starts_with('x')).collect();
    let (mut out, mut x, mut y, mut n, mut high) = (Vec::new(), 0i64, 0i64, 0i64, 0u8);
    for c in body.chars() {
      match c {
        '0'..='9' => n = n * 10 + (c as i64 - '0' as i64),
        'p'..='y' => high = c as u8 - b'p' + 1,
        '$' => (x, y, n) = (0, y + n.max(1), 0),
        '!' => break,
        _ => {
          let s = match c {
            '.' | 'b' => 0,
            'o' => 1,
            c => high * 24 + (c as u8 - b'A') + 1,
          };
          (0..n.max(1)).filter(|_| s != 0).for_each(|i| out.push(((x + i, y), s)));
          (x, n, high) = (x + n.max(1), 0, 0);
        }
      }
    }
    out
  }

  fn kept(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golly").join(name)
  }

  /// The live cells of `file` after `n` generations of Golly's, from the corner of their box: an RLE of `bgolly`'s says nothing of where it lies.
  /// `name`: what it is kept as. A file that is another than the one kept has to be run by Golly once more: with `GHL_RECORD_GOLLY` set what it
  /// says is kept.
  pub fn run(file: &str, name: &str, n: u64) -> Live {
    let (given, made) = (kept(&format!("{name}.rle")), kept(&format!("{name}-at-{n}.rle")));
    let now = Path::new(PROGRAM).is_file().then(|| bgolly(file, n));
    if let (Some(now), true) = (&now, std::env::var_os("GHL_RECORD_GOLLY").is_some()) {
      std::fs::create_dir_all(kept("")).expect("the folder");
      std::fs::write(&given, file).expect("kept");
      std::fs::write(&made, now).expect("kept");
    }
    let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display())).replace("\r\n", "\n");
    assert_eq!(read(&given), file, "the file Golly was given is another now: run it again with GHL_RECORD_GOLLY=1");
    let made = read(&made);
    if let Some(now) = now {
      assert_eq!(cells(&now), cells(&made), "what Golly makes of it now, and what is kept");
    }
    cells(&made)
  }

  /// `bgolly` on `file` for `n` generations: the RLE it writes.
  fn bgolly(file: &str, n: u64) -> String {
    let given = scratch("given.rle", file.as_bytes());
    let made = given.with_file_name("made.rle");
    let _ = std::fs::remove_file(&made);
    let rules = ghl_ui::files::repo().join("research/hutton32-computer/doc");
    // (Hutton32 is one of its own rules, Hutton32b a file's)
    let by = if file.contains("rule = Hutton32\n") { "JvN" } else { "RuleLoader" };
    let mut c = std::process::Command::new(PROGRAM);
    c.args(["-q", "-q", "-a", by, "-m", &n.to_string(), "-s"]).arg(format!("{}/", rules.display())).arg("-o").arg(&made).arg(&given);
    let out = c.output().expect("bgolly starts");
    std::fs::read_to_string(&made).unwrap_or_else(|e| panic!("{e}: {}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
  }
}

/// The end of the phase: a pattern drawn with the keyboard alone, saved, and run by Golly gives the cells this program gives at the same
/// generation.
///
/// spec: edit.draw
/// spec: edit.save
/// spec: edit.new
#[test]
fn a_pattern_drawn_with_the_keyboard_alone_is_run_by_golly_as_it_is_here() {
  let mut a = app();
  let keys = |a: &mut App, s: &str| {
    s.chars().for_each(|c| {
      ch(a, c);
      a.apply(Command::KeyUp(Key::Char(c)));
    })
  };
  let state = |a: &mut App, s: &str| {
    keys(a, "e");
    type_text(a, s);
    tap(a, Key::Enter);
  };
  let draw = |a: &mut App, k: Key, n: usize| held(a, Mods::SHIFT, &vec![k; n]);
  // a new universe under Hutton32b
  ctrl(&mut a, 'n');
  type_text(&mut a, "Hutton32b");
  tap(&mut a, Key::Enter);
  settle(&mut a);
  // a loop of wire: right, down, left, up, a state for each way
  keys(&mut a, "d");
  for (s, k) in [("9", Key::Right), ("12", Key::Down), ("11", Key::Left), ("10", Key::Up)] {
    state(&mut a, s);
    draw(&mut a, k, 6);
  }
  // a signal of three on it, and a way out of it where a confluent cell splits it
  tap(&mut a, Key::Right);
  state(&mut a, "13");
  draw(&mut a, Key::Right, 1);
  state(&mut a, "25");
  (0..4).for_each(|_| tap(&mut a, Key::Right));
  tap(&mut a, Key::Enter);
  state(&mut a, "9");
  tap(&mut a, Key::Right);
  draw(&mut a, Key::Right, 9);
  tap(&mut a, Key::Escape);
  let drawn = live(&a);
  assert!(drawn.len() > 30, "{} cells", drawn.len());
  // saved by a name typed
  let file = scratch("drawn.rle", b"");
  std::fs::remove_file(&file).expect("a name with no file");
  ctrl(&mut a, 's');
  held(&mut a, Mods::CTRL, &[Key::Char('a')]);
  type_text(&mut a, &file.display().to_string());
  tap(&mut a, Key::Enter);
  wait(&mut a, LONG, |a, _| !a.saving.writes()).expect("written");
  assert_eq!(a.unsaved(), None, "{}", said(&a));
  let text = std::fs::read_to_string(&file).expect("the file");
  assert_eq!(from_corner(&golly::run(&text, "drawn", 0)), from_corner(&drawn), "as Golly reads it");
  step(&mut a, 500);
  let ran = live(&a);
  assert_ne!(ran, drawn, "guard: it runs");
  assert_eq!(from_corner(&golly::run(&text, "drawn", 500)), from_corner(&ran));
}

/// The three states of the drawings (ui/tools/mock_edit.py), made as a person makes them: a part of Hutton32-Computer's sheet set down in a new
/// universe and a wire drawn from it, with the state for the way down being chosen; a piece of it selected and its copy turned in hand; and another
/// pattern opened over them.
///
/// spec: edit.draw
/// spec: edit.state
/// spec: edit.select
/// spec: edit.paste
/// spec: edit.unsaved
#[test]
fn editing_looks_as_it_is_drawn() {
  let part = {
    let sheet = ghl::Pattern::load(hutton32("component-basis.rle")).expect("the sheet of parts");
    let mut u = Universe::new(Rule::named("Hutton32b").unwrap(), ghl::Config::cpu()).unwrap();
    u.load(&sheet.pattern, (0, 0)).unwrap();
    let r = Rect::new(362, 142, 43, 23);
    let mut g = ghl::Grid::new(43, 23);
    u.read_region(r, &mut g.cells);
    ghl::io::write_rle(&g, "Hutton32b", false)
  };
  let at = |w: f32, h: f32, corner: Cell| {
    // (the readout where the drawing of the main window has it, and nothing else)
    let mut settings = apart(vec2(2560.0, 1440.0));
    settings.board.panels.iter_mut().filter(|p| p.id != PanelId::Readout).for_each(|p| p.shown = Shown::Closed);
    let mut a = App::new(AppConfig { size: vec2(w, h), settings, engines: ghl::Config::cpu(), ..Default::default() });
    made(&mut a, "Hutton32b");
    // the part in it, and the wire from its way out in one stroke
    a.cursor = Some((0, 0));
    paste(&mut a, &part);
    tap(&mut a, Key::Enter);
    a.edit.state = 9;
    a.cursor = Some((43, 9));
    ch(&mut a, 'd');
    held(&mut a, Mods::SHIFT, &[Key::Right; 12]);
    assert_eq!((a.cursor, live(&a).len()), (Some((55, 9)), 368));
    // the view, by the cell at the window's upper left
    a.view = ViewState::centred(0, 0, Scale::Px(16));
    let (vw, vh) = a.viewport_px();
    let (x, y) = a.view.pixel_of(vw, vh, corner.0, corner.1);
    a.view.pan_px(x - 8.0, y - 8.0);
    a.send_view();
    a
  };
  let picture = |mut a: App, name: &str| {
    settle(&mut a);
    opened_long_ago(&mut a);
    a.message = None;
    let v = a.view.placed(a.viewport_px().0, a.viewport_px().1).view;
    // (the readout's size counted of the cells as they are now: a new universe's box, of no cells, was there before)
    let size = a.session.read(|u| u.bounding_box()).map_or((0, 0), |b| (b.w, b.h));
    wait(&mut a, LONG, |a, f| f.view == v && a.doc.size == size && !a.edit.works()).expect("its cells, and their size");
    let (mut h, rs) = harness(a);
    snapshot(&mut h, &rs, name);
  };
  // drawing
  let mut a = at(1760.0, 990.0, (-14, -22));
  ch(&mut a, 'e');
  type_text(&mut a, "12");
  picture(a, "edit_draw");
  // the way down drawn, a piece selected, and its copy in hand, turned
  let on = |a: &mut App, hand: Cell| {
    a.edit.state = 12;
    a.cursor = Some((56, 9));
    held(a, Mods::SHIFT, &[Key::Down; 3]);
    tap(a, Key::Escape);
    a.selected = Some(Rect::new(15, 16, 13, 7));
    ctrl(a, 'c');
    let copy = copied(a);
    a.cursor = Some(hand);
    paste(a, &copy);
    ch(a, 'r');
    wait(a, LONG, |a, _| !a.edit.works()).expect("turned");
  };
  let mut a = at(1760.0, 990.0, (-14, -22));
  on(&mut a, (59, 3));
  assert_eq!(live(&a).len(), 372);
  picture(a, "edit_paste");
  // set down, and another pattern opened
  let mut a = at(2560.0, 1440.0, (-100, -6));
  on(&mut a, (59, 3));
  tap(&mut a, Key::Enter);
  tap(&mut a, Key::Escape);
  a.cursor = None;
  (a.doc.name, a.doc.path) = ("rendezvous.rle".into(), Some(PathBuf::from("rendezvous.rle")));
  a.apply(Command::value("file.open", &hutton32("misc/squares.rle").display().to_string()));
  let q = a.build().question.clone().expect("a question");
  assert_eq!((q.title.as_str(), q.bold.as_str()), ("rendezvous.rle has edits not saved", "4 edits,"));
  assert_eq!(q.words, "the last at generation 0. Opening squares.rle lets go of them.");
  picture(a, "edit_ask");
}
