//! The screensaver's visuals (ui/spec.html, Fullscreen and screensaver: `vis.show`): those an entry
//! of the playlist names come and go beside the universe, one or two at a time.

use crate::common;

use std::{
  sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
  },
  time::Duration,
};

use common::{e2e::*, vis::*, *};
use egui::{Rect, Vec2};
use ghl::{
  live::{GpuState, Layer},
  EngineKind,
};
use ghl_ui::{
  app::{
    overlays::{BuiltOverlay, Ov, OverlayDraw},
    pages::{Field, Section, Value},
    saver::SETTLE,
    show,
    view::{Scale, ViewState},
    App, AppConfig, Command, Focus, Message, PanelCmd, PointerCmd, Request, SettingCmd,
  },
  board::Shown,
  compose::overlay::{rects, Rect4},
  keys::{Arg, Key},
  layout::PanelId,
  settings::{Entry, EntryView, Settings},
  vis::VisId,
};

/// A soup of Life, which goes on showing something new for as long as any of these tests plays.
const SOUP: &str = "soup 256 B3/S23 7";

/// The playlist: `pattern` with `visuals` beside it for `minutes`, and after it a glider with none.
fn plays(a: &mut App, pattern: &str, speed: &str, visuals: &str, minutes: u32) {
  let glider = scratch("show-glider.rle", GLIDER.as_bytes());
  a.settings.screen.playlist = vec![
    Entry { pattern: pattern.into(), speed: speed.into(), visuals: visuals.into(), minutes, ..Entry::default() },
    Entry { pattern: glider.display().to_string(), speed: "64".into(), view: EntryView::Following, minutes, ..Entry::default() },
  ];
}

fn squares_file() -> String {
  hutton32("misc/squares.rle").display().to_string()
}

/// The screensaver playing its first entry, `visuals` beside `pattern`, in a window of `size`.
fn playing(size: Vec2, pattern: &str, speed: &str, visuals: &str, minutes: u32) -> App {
  let mut a = app_sized(size.x, size.y);
  plays(&mut a, pattern, speed, visuals, minutes);
  a.start_saver(false);
  applied(&mut a);
  a
}

/// Seconds since the entry that plays began.
fn since(a: &App) -> f64 {
  a.now - a.saver.as_ref().expect("playing").started
}

/// Which entry plays.
fn entry(a: &App) -> usize {
  a.saver.as_ref().expect("playing").at
}

/// A visual that is there: its panel's rectangle and how much of it is drawn.
type There = (VisId, Rect, f32);

/// The visuals there are now.
fn there(a: &App) -> Vec<There> {
  a.visual_draws().iter().map(|d| (d.id, d.rect, d.alpha)).collect()
}

/// The visuals that came beside the entry that plays, in turn.
fn shown(a: &App) -> Vec<VisId> {
  a.saver.as_ref().expect("playing").played.last().expect("a play").shown.clone()
}

/// The clock moved on until `n` visuals are there, at the latest `within` seconds after the entry's
/// beginning.
fn until_there(a: &mut App, n: usize, within: f64) {
  while there(a).len() < n {
    run_clock(a, 0.25, 0.25);
    assert!(entry(a) == 0 && since(a) < within, "{n} there within {within} s: {:?}", there(a));
  }
}

/// How many live cells of the universe lie under a rectangle of the window.
fn live_under(a: &App, r: Rect) -> usize {
  let ((x0, y0), (x1, y1)) = (a.cell_under(r.min), a.cell_under(r.max));
  let cells = ghl::Rect::new(x0, y0, (x1 - x0 + 1) as u64, (y1 - y0 + 1) as u64);
  a.session.with(move |u| {
    let mut out = vec![0u8; (cells.w * cells.h) as usize];
    u.read_region(cells, &mut out);
    out.iter().filter(|&&c| c != 0).count()
  })
}

/// spec: vis.show
/// spec: full.still
#[test]
fn the_visuals_an_entry_names_come_and_go_in_turn_one_or_two_at_a_time() {
  let names = [VisId::Word, VisId::Holder, VisId::Network];
  let mut a = playing(vec(2560.0, 1440.0), SOUP, "64", "Word, Holder, Network", 5);
  let window = Rect::from_min_size(egui::Pos2::ZERO, a.size);
  // what was there at each quarter of a second
  let mut seen: Vec<(f64, Vec<There>)> = Vec::new();
  while since(&a) < 92.0 {
    run_clock(&mut a, 0.25, 0.25);
    assert_eq!(entry(&a), 0, "the soup goes on, at {:.2} s", since(&a));
    let now = there(&a);
    // one or two, each whole in the window, none over another, and each drawn from its data
    assert!(now.len() <= 2, "at most two: {now:?}");
    for (i, (v, r, alpha)) in now.iter().enumerate() {
      assert!(window.shrink(16.0).contains_rect(*r), "{} inside the window: {r:?}", v.name());
      assert!(*alpha > 0.0 && *alpha <= 1.0);
      assert!(now[..i].iter().all(|o| !o.1.expand(8.0).intersects(*r)), "none over another: {now:?}");
      assert!(drawn(&a, *v).is_some_and(|d| d.got.is_some()), "{} comes with its data", v.name());
    }
    // the chrome draws these and no others
    assert_eq!(a.scene().show.iter().map(|s| s.0).collect::<Vec<_>>(), now.iter().map(|n| vis(n.0)).collect::<Vec<_>>());
    seen.push((since(&a), now));
  }
  // none while the entry's name shows
  let first = seen.iter().find(|s| !s.1.is_empty()).expect("one came").0;
  assert!((show::FIRST..show::FIRST + 0.6).contains(&first), "the first at {first:.2} s");
  // in the entry's order, one after another, and round again
  let order = shown(&a);
  assert!(order.len() >= 5, "in 92 s: {order:?}");
  assert_eq!(order, names.iter().cycle().take(order.len()).copied().collect::<Vec<_>>());
  // most of the time two are there
  let two = seen.iter().filter(|s| s.1.len() == 2).count() as f64 / seen.iter().filter(|s| !s.1.is_empty()).count() as f64;
  assert!(two > 0.5, "two at a time for {:.0} % of it", 100.0 * two);
  for v in names {
    // the first stay of it, from the first moment it is drawn to the last
    let from = seen.iter().position(|(_, n)| n.iter().any(|x| x.0 == v)).unwrap_or_else(|| panic!("{} came", v.name()));
    let s: Vec<(f64, Rect, f32)> = seen[from..].iter().map_while(|(t, n)| n.iter().find(|x| x.0 == v).map(|x| (*t, x.1, x.2))).collect();
    let lasted = s.last().unwrap().0 - s[0].0;
    assert!((show::STAYS - 1.5..show::STAYS + 0.5).contains(&lasted), "{} was there for {lasted:.2} s", v.name());
    // it comes within a second and goes within one, without a jump, and is whole between
    let whole: Vec<bool> = s.iter().map(|x| x.2 == 1.0).collect();
    let (from, to) = (whole.iter().position(|&w| w).unwrap(), whole.iter().rposition(|&w| w).unwrap());
    assert!(whole[from..=to].iter().all(|&w| w), "{}: whole from when it has come until it goes", v.name());
    let goes = s.len() - 1 - to;
    assert!((2..=4).contains(&from) && (2..=4).contains(&goes), "{}: {from} quarters of a second to come, {goes} to go", v.name());
    assert!(s[..=from].windows(2).all(|w| w[0].2 < w[1].2) && s[to..].windows(2).all(|w| w[0].2 > w[1].2), "{}: more and more of it, then less and less", v.name());
    assert!(s.windows(2).all(|w| (w[0].2 - w[1].2).abs() < 0.4), "{}: no jump", v.name());
    // it stands on no pixels for longer than ten seconds, and moves by one at a time
    let mut still = s[0].0;
    for w in s.windows(2) {
      let d = w[1].1.min - w[0].1.min;
      assert_eq!(w[0].1.size(), w[1].1.size());
      assert!(d.abs().max_elem() <= 1.0, "{} moved by {d:?}", v.name());
      if d != Vec2::ZERO {
        still = w[1].0;
      }
      assert!(w[1].0 - still <= 10.3, "{} on the same pixels for {:.1} s", v.name(), w[1].0 - still);
    }
  }
}

/// spec: vis.show
#[test]
fn one_named_alone_comes_again_after_a_while_and_not_beside_itself() {
  let mut a = playing(vec(1920.0, 1080.0), SOUP, "64", "holder", 5);
  let mut spells: Vec<(bool, f64)> = vec![(false, 0.0)];
  while since(&a) < 75.0 {
    run_clock(&mut a, 0.5, 0.5);
    let n = there(&a).len();
    assert!(n <= 1);
    if (n == 1) != spells.last().unwrap().0 {
      spells.push((n == 1, since(&a)));
    }
  }
  assert_eq!(shown(&a), [VisId::Holder; 2]);
  let away = spells[3].1 - spells[2].1;
  assert!((8.0..16.0).contains(&away), "the universe alone for a while between: {spells:?}");
}

/// spec: vis.show
#[test]
fn one_with_nothing_to_show_is_passed_over_and_never_drawn() {
  // Run lengths has no timing, Machine is not drawn yet, and Events is about a rule without a
  // gate network
  let mut a = playing(vec(1920.0, 1080.0), SOUP, "64", "Run lengths, Machine, Events, Word", 5);
  let mut came = None;
  while since(&a) < 40.0 {
    run_clock(&mut a, 0.25, 0.25);
    let now = there(&a);
    assert!(now.iter().all(|n| n.0 == VisId::Word), "{now:?}");
    if came.is_none() && !now.is_empty() {
      came = Some(since(&a));
    }
  }
  assert_eq!(shown(&a), [VisId::Word]);
  assert!(came.is_some_and(|t| t < 13.0), "the one that has something comes soon after: {came:?}");
  // where none of them has anything, the universe is alone
  let mut a = playing(vec(1920.0, 1080.0), SOUP, "64", "Run lengths, Machine", 5);
  while since(&a) < 40.0 {
    run_clock(&mut a, 0.5, 0.5);
    assert!(there(&a).is_empty() && a.scene().show.is_empty());
  }
  assert!(shown(&a).is_empty());
  // and one that loses what it showed goes: Tiles, once the recursion holds the state
  let mut a = playing(vec(1920.0, 1080.0), SOUP, "64", "Tiles", 5);
  hold(&mut a, EngineKind::HostCells);
  until_there(&mut a, 1, 20.0);
  run_clock(&mut a, 2.0, 0.25);
  assert_eq!(there(&a).len(), 1);
  hold(&mut a, EngineKind::Host);
  let t = a.now;
  while !there(&a).is_empty() {
    run_clock(&mut a, 0.25, 0.25);
    assert!(a.now - t < 6.0, "it goes a few seconds after it has nothing more to show");
  }
}

/// spec: vis.show
#[test]
fn the_visuals_are_gone_when_their_entry_is_over() {
  // what was there at each quarter of a second, until the next entry
  fn to_the_next(a: &mut App, mut on: impl FnMut(&mut App)) -> Vec<Vec<(VisId, Rect, f32)>> {
    let mut seen = Vec::new();
    while entry(a) == 0 {
      seen.push(there(a));
      on(a);
      assert!(since(a) < 61.0);
    }
    assert!(there(a).is_empty() && a.saver.as_ref().unwrap().show.turns.is_empty(), "nothing of them over the next universe");
    seen
  }
  let gone_in_the_last_second = |seen: &[Vec<(VisId, Rect, f32)>]| {
    let last = &seen[seen.len() - 7..];
    assert!(last[0].iter().any(|v| v.2 == 1.0), "whole a second and a half before: {last:?}");
    assert!(last.iter().any(|l| l.iter().any(|v| v.2 < 1.0)) && last[6].is_empty(), "faded out before the universe changes: {last:?}");
  };
  let left = |a: &App| a.saver.as_ref().unwrap().left.last().copied();
  // by its minutes
  let mut a = playing(vec(1920.0, 1080.0), SOUP, "64", "Word, Holder", 1);
  let seen = to_the_next(&mut a, |a| run_clock(a, 0.25, 0.25));
  assert_eq!(left(&a), Some((0, "its minutes")));
  gone_in_the_last_second(&seen);
  // the next names none: none comes
  applied(&mut a);
  assert_eq!(a.doc.name, "show-glider.rle");
  run_clock(&mut a, 15.0, 0.5);
  assert!(there(&a).is_empty() && shown(&a).is_empty());

  // by standing still: none is taken up once nothing new is seen
  let block = scratch("show-block.rle", b"x = 2, y = 2, rule = B3/S23\n2o$2o!\n");
  let mut a = playing(vec(1920.0, 1080.0), &block.display().to_string(), "64", "Word, Holder", 1);
  let seen = to_the_next(&mut a, |a| run_clock(a, 0.25, 0.25));
  assert!(seen.iter().all(|s| s.is_empty()), "a block shows nothing new");
  // and those there go before the next entry opens (the run stopped by a person)
  let mut a = playing(vec(1920.0, 1080.0), SOUP, "64", "Word", 5);
  until_there(&mut a, 1, 20.0);
  run_clock(&mut a, 2.0, 0.25);
  a.session.pause();
  a.session.settle();
  let seen = to_the_next(&mut a, |a| {
    let t = a.now + 0.25;
    a.tick(t);
    std::thread::sleep(Duration::from_millis(5));
  });
  assert_eq!(left(&a), Some((0, "settled")));
  gone_in_the_last_second(&seen);
}

/// spec: vis.show
#[test]
fn a_pattern_is_fitted_beside_the_visuals_and_they_stand_over_the_fewest_live_cells() {
  for size in [vec(2560.0, 1440.0), vec(1920.0, 1080.0), vec(1280.0, 720.0), vec(1080.0, 1920.0)] {
    let mut a = playing(size, &squares_file(), "1,024", "Word, Holder, Gate rows", 5);
    // the pattern whole in the window, as large as beside no visual or a step smaller
    let b = a.session.with(|u| u.bounding_box()).expect("live cells");
    let ((x0, y0), (x1, y1)) = (a.cell_under(egui::Pos2::ZERO), a.cell_under(a.size.to_pos2() - vec(1.0, 1.0)));
    assert!(x0 <= b.x && y0 <= b.y && x1 >= b.x + b.w as i64 - 1 && y1 >= b.y + b.h as i64 - 1, "{size:?}: the pattern whole in the window");
    let mut alone = playing(size, &squares_file(), "1,024", "", 5);
    let ratio = alone.view.scale.cells_per_px() / a.view.scale.cells_per_px();
    assert!((0.6..=1.0).contains(&ratio), "{size:?}: at {ratio} of its size alone");
    alone.stop_saver();
    let mut came = Vec::new();
    while since(&a) < 31.0 && entry(&a) == 0 {
      run_clock(&mut a, 0.25, 0.25);
      for (v, r, _) in there(&a) {
        if !came.contains(&v) {
          came.push(v);
          let (live, cells) = (live_under(&a, r), r.area() as f64 * a.view.scale.cells_per_px().powi(2));
          assert!(live as f64 <= 0.01 * cells, "{size:?}: {} at {r:?} comes over {live} live cells of {cells:.0}", v.name());
        }
      }
    }
    assert!(!came.is_empty(), "{size:?}: they come; {:.1} s into entry {}", since(&a), entry(&a));
  }
  // where nearly every place has live cells under it, the one with the fewest is taken: a plane
  // alive but for its upper left
  let row = |from: usize| format!("{}{}o$", if from > 0 { format!("{from}b") } else { String::new() }, 400 - from);
  let rle = format!("x = 400, y = 240, rule = B/S012345678\n{}{}!\n", row(120).repeat(60), row(0).repeat(180));
  let plane = scratch("show-plane.rle", rle.as_bytes());
  let mut a = playing(vec(1600.0, 960.0), &plane.display().to_string(), "64", "Holder", 5);
  while a.layout.there().is_empty() {
    // (it lives on as it is: a cell more each time, in the middle of its empty part, is news)
    let t = a.now + 0.1;
    let i = (t * 10.0) as i64;
    a.session.with(move |u| u.set_cells(&[((110 + i % 7, 55 - i / 7 % 5), 1)]));
    a.tick(t);
    std::thread::sleep(Duration::from_millis(15));
    assert!(since(&a) < 9.0, "taken up");
  }
  let r = a.layout.there()[0].rect;
  assert!(r.min.x < 100.0 && r.min.y < 100.0, "in the upper left, where hardly a cell lives: {r:?}");
}

/// spec: vis.show
#[test]
fn a_kept_view_stays_as_it_was_kept_and_one_that_follows_goes_on_following() {
  let mut a = app_sized(1920.0, 1080.0);
  let file = squares_file();
  a.apply(Command::value("file.open", &file));
  wait(&mut a, Duration::from_secs(20), |a, _| a.doc.name == "squares.rle").expect("open");
  let kept = ViewState::centred(200, 120, Scale::Px(5));
  a.view = kept;
  a.cursor = Some((200, 120));
  a.send_view();
  a.apply(Command::arg("view.keep", Arg::Digit(4)));
  a.cursor = None;
  plays(&mut a, &file, "1,024", "Word, Holder", 5);
  a.settings.screen.playlist[0].view = EntryView::Kept(4);
  a.start_saver(false);
  applied(&mut a);
  assert_eq!(a.view, kept, "the view as it was kept");
  assert_eq!(a.cursor, None, "with no cursor over it");
  until_there(&mut a, 1, 15.0);
  assert_eq!(a.view, kept, "whatever comes beside it");
  a.apply(Command::Resize(vec(1600.0, 900.0), 1.0));
  assert_eq!(a.view, kept, "and in a window of another size, about the same cell");
  a.stop_saver();
  // one that follows: a glider, which its view goes with
  plays(&mut a, "", "64", "", 5);
  a.settings.screen.playlist.rotate_left(1);
  a.settings.screen.playlist[0].visuals = "Word".into();
  a.start_saver(false);
  applied(&mut a);
  assert_eq!(a.doc.name, "show-glider.rle");
  let v0 = a.view;
  until_there(&mut a, 1, 15.0);
  assert!(a.follow.is_some() && a.view.x.c > v0.x.c, "it moved with the glider: {v0:?} to {:?}", a.view);
  // (in a window that changes its size the glider is fitted anew, and followed on)
  for size in [vec(1280.0, 720.0), vec(1920.0, 1080.0)] {
    a.apply(Command::Resize(size, 1.0));
    for _ in 0..2 {
      // (the session stands meanwhile: it goes on in real time, the app's clock only as fast as this
      // machine draws, and a busy one would see the glider ever further off)
      a.session.pause();
      a.session.settle();
      let mut off = egui::Vec2::ZERO;
      let there = (0..40).any(|_| {
        run_clock(&mut a, 0.05, 0.025);
        let b = a.session.with(|u| u.bounding_box()).expect("a glider");
        off = at_cell(&a, (b.x + b.w as i64 / 2, b.y + b.h as i64 / 2)) - (size / 2.0).to_pos2();
        off.x.abs() < 0.2 * size.x && off.y.abs() < 0.2 * size.y
      });
      assert!(a.follow.is_some() && there, "{size:?}: about the middle: {off:?} off it");
      a.session.play();
      run_clock(&mut a, 1.0, 0.25);
    }
  }
  // and the word its visuals follow goes with it: the glider leaves each behind in half a second
  let mut words = Vec::new();
  while words.len() < 4 {
    run_clock(&mut a, 0.25, 0.25);
    assert!(entry(&a) == 0 && since(&a) < 45.0, "{words:?}");
    if let Some(l) = shows(&a, VisId::Word).filter(|l| words.last() != Some(l)) {
      words.push(l);
    }
  }
  assert!(words.windows(2).all(|w| w[1].x >= w[0].x && w[1].y >= w[0].y), "down and to the right, as it flies: {words:?}");
  assert_eq!(shown(&a), [VisId::Word], "one stay of it, and never without a word");
}

/// spec: vis.show
#[test]
fn a_window_of_another_size_has_them_placed_anew_and_a_tiny_one_has_none() {
  let mut a = playing(vec(1920.0, 1080.0), SOUP, "64", "Word, Holder", 5);
  until_there(&mut a, 2, 40.0);
  run_clock(&mut a, 7.0, 0.25);
  for (size, scale) in [(vec(1280.0, 720.0), 1.0), (vec(2560.0, 1440.0), 1.0), (vec(1280.0, 720.0), 1.5), (vec(640.0, 360.0), 1.0), (vec(1920.0, 1080.0), 1.0)] {
    a.apply(Command::Resize(size, scale));
    let now = there(&a);
    assert!(!now.is_empty(), "{size:?}: a place for one at least");
    for (i, (v, r, _)) in now.iter().enumerate() {
      assert!(Rect::from_min_size(egui::Pos2::ZERO, size).shrink(12.0).contains_rect(*r), "{size:?}: {} inside: {r:?}", v.name());
      assert!(now[..i].iter().all(|o| !o.1.intersects(*r)), "{size:?}: none over another: {now:?}");
      let whole = |v: f32| ((v * scale).round() - v * scale).abs() < 1e-3;
      assert!(whole(r.min.x) && whole(r.min.y), "{size:?}: on whole pixels: {r:?}");
    }
    // (as it stood when its entry began: how far the soup has spread since is this machine's to say)
    let ((x0, _), (x1, _)) = (a.cell_under(egui::Pos2::ZERO), a.cell_under(a.size.to_pos2()));
    assert!((x1 - x0) as u64 >= a.doc.size.0, "{size:?}: the pattern fitted anew: {} of its {} cells across", x1 - x0, a.doc.size.0);
  }
  // Windows' own little window: the universe alone
  let mut a = playing(vec(152.0, 112.0), SOUP, "64", "Word, Holder", 5);
  run_clock(&mut a, 20.0, 0.5);
  assert!(there(&a).is_empty() && shown(&a).is_empty());
}

/// spec: vis.show
/// spec: full.saver
#[test]
fn the_window_is_as_it_was_after_the_screensaver_with_visuals() {
  let mut a = app_sized(1920.0, 1080.0);
  open(&mut a, VisId::Word);
  open(&mut a, VisId::Holder);
  a.settings.board.panel_mut(vis(VisId::Holder)).shown = Shown::Undocked;
  a.relayout();
  let at = a.session.with(|u| u.bounding_box()).map(|b| (b.x + 40, b.y + 3)).unwrap();
  let picked = ghl::Rect::new(at.0, at.1, 20, 10);
  (a.cursor, a.selected) = (Some(at), Some(picked));
  a.focus = Focus::Panel(vis(VisId::Word));
  wait(&mut a, Duration::from_secs(20), |a, _| shows(a, VisId::Word).is_some()).expect("its data");
  a.toggle_lock(vis(VisId::Word));
  let lock = a.lock_of(VisId::Word).expect("locked");
  a.view.zoom_to(Scale::Px(3), 300.0, 300.0, 1920.0, 1080.0);
  a.send_view();
  a.settings_at(Section::Screen);
  let (board, panels, name, view) = (a.settings.board.clone(), a.layout.panels.clone(), a.doc.name.clone(), a.view);
  a.apply(Command::act("keys.help"));
  plays(&mut a, SOUP, "64", "Word, Gate rows", 5);
  a.apply(Command::act("full.saver"));
  assert!(a.saver.is_some() && a.palette.is_none() && a.keys_panel().is_none(), "what was open over the window is put away");
  assert_eq!((a.cursor, a.selected), (None, None), "the visuals follow the universe, not a cursor of another");
  applied(&mut a);
  until_there(&mut a, 1, 15.0);
  run_clock(&mut a, 6.0, 0.25);
  // it is the soup's word, at its own place, and not the board's panel; nor is the undocked one there
  assert_eq!(there(&a).len(), 1);
  assert_ne!(there(&a)[0].1, panels.iter().find(|p| p.id == vis(VisId::Word)).unwrap().rect);
  assert!(a.layout.there().iter().all(|p| p.id == vis(VisId::Word)), "{:?}", a.layout.there());
  // the board's padlocks are not turned by it, and that is said
  for keys in ["pk", "fk", "pg"] {
    a.message = None;
    common::vis::keys(&mut a, keys);
    assert!(matches!(&a.message, Some(Message::Refusal(r)) if r.sentence().contains("screensaver")), "{keys}: {:?}", a.message.as_ref().map(|m| m.text()));
  }
  a.message = None;
  // a hold of its visuals ends with it
  a.apply(Command::act("vis.hold"));
  assert!(a.visuals.still.is_some());
  press(&mut a, Key::Escape);
  assert!(a.saver.is_none() && !a.clean && !a.fullscreen, "Esc ends it");
  wait(&mut a, Duration::from_secs(10), |a, _| a.doc.name == name).expect("the pattern before it is back");
  assert!(a.visuals.still.is_none(), "nothing held still that was not before");
  assert_eq!(a.settings.board, board, "the board as it was");
  assert_eq!((&a.layout.panels, &a.layout.clean), (&panels, &None));
  assert_eq!((a.cursor, a.selected, a.focus, a.view), (Some(at), Some(picked), Focus::Panel(PanelId::Settings), view));
  assert_eq!(a.settings_window.as_ref().map(|w| w.at), Some(ghl_ui::app::settings_tree::Spot::Page(Section::Screen)), "the settings at the page they were at");
  assert_eq!(a.lock_of(VisId::Word), Some(lock), "its padlock shut on the same cells");
  let r = wait(&mut a, Duration::from_secs(20), |a, _| shows(a, VisId::Word) == Some(lock));
  assert!(r.is_some(), "the word it was locked on again: {:?}", shows(&a, VisId::Word));
  assert!(a.visual_draws().iter().all(|d| d.alpha == 1.0));
}

/// spec: vis.show
/// spec: vis.freeze
#[test]
fn held_still_the_visuals_beside_the_universe_keep_what_they_show_and_go_in_their_time() {
  let mut a = playing(vec(1920.0, 1080.0), SOUP, "64", "Word, Gate rows", 5);
  until_there(&mut a, 1, 15.0);
  run_clock(&mut a, 2.0, 0.25);
  a.apply(Command::act("vis.hold"));
  let g = drawn(&a, VisId::Word).and_then(|d| d.got).expect("its data").generation;
  run_clock(&mut a, 5.0, 0.25);
  assert!(a.session.status().generation > g + 5, "the universe goes on");
  let d = drawn(&a, VisId::Word).expect("there");
  assert!(d.still && d.got.expect("its data").generation == g, "held at generation {g}");
  let marked: Vec<_> = a.stills().into_iter().map(|s| (s.panel, s.generation)).collect();
  assert_eq!(marked, [(vis(VisId::Word), Some(ghl_ui::app::values::group(g)))], "and marked so");
  // its time over, it goes all the same
  let mut last = since(&a);
  while there(&a).iter().any(|t| t.0 == VisId::Word) {
    run_clock(&mut a, 0.5, 0.5);
    last = since(&a);
    assert!(last < 50.0);
  }
  assert!(last > show::STAYS, "at {last:.1} s");
}

/// spec: vis.show
/// spec: frame.engines-stopped
#[test]
fn engines_that_stop_end_the_screensaver_and_that_is_said() {
  let fails = Arc::new(AtomicBool::new(false));
  let f = fails.clone();
  let failing = BuiltOverlay {
    name: "Fails when told to".into(),
    f: Arc::new(move |_: &mut ghl::Universe, _: &ghl::live::View| {
      assert!(!f.load(Ordering::SeqCst), "a fault of the overlay's own");
      Layer::default()
    }),
  };
  let size = vec(1920.0, 1080.0);
  let mut a =
    App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size, engines: ghl::Config::cpu(), settings: apart(size), own_overlays: vec![failing], ..Default::default() });
  a.apply(Command::Overlay(Ov::Built(0)));
  plays(&mut a, SOUP, "64", "Holder", 5);
  a.start_saver(false);
  applied(&mut a);
  until_there(&mut a, 1, 15.0);
  a.requests.clear();
  fails.store(true, Ordering::SeqCst);
  wait(&mut a, Duration::from_secs(10), |a, _| a.stopped.is_some()).expect("the stop seen");
  assert!(a.saver.is_none() && !a.clean && !a.fullscreen, "the window as it was before, with what is said in it");
  assert!(a.message.as_ref().is_some_and(|m| m.text().starts_with("The engines stopped")), "{:?}", a.message.as_ref().map(|m| m.text()));
  assert!(a.layout.clean.is_none() && there(&a).is_empty());
  assert!(a.requests.contains(&Request::Fullscreen(false)) && a.requests.contains(&Request::Pointer(true)));
}

/// spec: full.clean
#[test]
fn in_the_clean_view_the_keys_are_the_universes_and_no_panel_is_worked_out() {
  let mut a = app_sized(1920.0, 1080.0);
  open(&mut a, VisId::Word);
  open(&mut a, VisId::Holder);
  a.apply(Command::Panel(PanelCmd::Open(PanelId::Dial)));
  wait(&mut a, Duration::from_secs(20), |a, _| drawn(a, VisId::Word).is_some_and(|d| d.got.is_some())).expect("its data");
  a.focus = Focus::Panel(PanelId::Readout);
  let s0 = a.view.scale;
  ch(&mut a, '=');
  assert_eq!(a.view.scale, s0, "a panel has the keys");
  press(&mut a, Key::F(10));
  assert!(a.clean);
  assert!(a.open_visuals().is_empty() && a.visual_draws().is_empty(), "no visual is fetched or drawn");
  assert!(a.scene().dial.is_none() && a.glow_rects().is_empty());
  assert_eq!(a.regions(), [Focus::Universe]);
  ch(&mut a, '=');
  assert_ne!(a.view.scale, s0, "the universe has them");
  // the pointer where one of the board's panels would be is over the cells
  let r = a.layout.panel(PanelId::Readout).unwrap().rect;
  a.apply(Command::Pointer(PointerCmd::Move(Some(r.center()), true)));
  assert!(!a.buttons_shown(PanelId::Readout));
  press(&mut a, Key::F(10));
  assert!(!a.clean && a.focus == Focus::Panel(PanelId::Readout), "back, and the focus where it was");
  assert_eq!(a.open_visuals(), [VisId::Word, VisId::Holder]);
  let g = a.session.status().generation;
  wait(&mut a, Duration::from_secs(20), |a, _| drawn(a, VisId::Word).and_then(|d| d.got).is_some_and(|x| x.generation >= g)).expect("its data again");
  // typing in the drawer ends where the drawer is not seen
  a.apply(Command::act("file.library"));
  type_text(&mut a, "gl");
  assert!(a.library.typing);
  press(&mut a, Key::F(10));
  let filter = a.library.filter.clone();
  type_text(&mut a, "x");
  assert_eq!(a.library.filter, filter, "nothing is typed unseen");
  // a panel in a window of its own is still seen, and still fetched
  press(&mut a, Key::F(10));
  a.settings.board.panel_mut(vis(VisId::Holder)).shown = Shown::Undocked;
  a.relayout();
  press(&mut a, Key::F(10));
  assert_eq!(a.open_visuals(), [VisId::Holder]);
}

/// spec: full.clean
/// spec: full.still
#[test]
fn the_clean_view_draws_nothing_at_all_over_the_cells() {
  let size = vec(640.0, 400.0);
  let mut s = apart(size);
  s.light.ground = false;
  let glider = scratch("show-far-glider.rle", GLIDER.as_bytes());
  let mut a = App::new(AppConfig { open: Some(glider), size, engines: ghl::Config::cpu(), settings: s, ..Default::default() });
  a.view = ViewState::centred(5000, 5000, Scale::Px(1));
  a.send_view();
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  apply(&mut h, Command::key(Key::F(10)));
  let t = h.state().app.now + 2.0;
  h.state_mut().t = t;
  h.run_steps(3);
  assert_eq!(h.state().app.focus, Focus::Universe);
  prepare(&mut h, &rs);
  let img = h.render().expect("rendered");
  let lit = img.pixels().filter(|p| p.0[..3] != [0, 0, 0]).count();
  assert_eq!(lit, 0, "no pixel is lit where no cell lives");
}

/// spec: vis.show
#[test]
fn a_playlists_visuals_are_named_as_one_likes() {
  use VisId::*;
  let a = app();
  let is = |t: &str, of: &[VisId], text: &str| {
    let n = a.visuals_named(t);
    assert_eq!((n.of.as_slice(), n.text.as_str(), n.unknown.len()), (of, text, 0), "{t:?}: {n:?}");
  };
  is("", &[], "");
  is(" none ", &[], "");
  is("Holder, races", &[Holder, Races], "Holder, Races");
  is("word and GATE ROWS; bit planes", &[Word, GateRows, BitPlanes], "Word, Gate rows, Bit-planes");
  is("word, Word,, word", &[Word], "Word");
  // a name whole is that one's, though another begins so; and as much of one as tells it
  is("gate", &[Gate], "Gate");
  is("netw, lightc", &[Network, LightCone], "Network, Light cone");
  // a board, by its number or its name
  is("board 3", &[Selection, Tiles, Strips, Events], "board 3");
  is("the race", &[Holder, Races, Film], "board 5");
  is("plain cells", &[Selection, Tiles, Strips, Events], "board 3");
  is("Word, board 1", &[Word, Network, GateRows], "Word, board 1");
  // what is none is said, with why, beside those that are
  let why = |t: &str, part: &str, says: &str| {
    let n = a.visuals_named(t);
    assert!(n.unknown.iter().any(|u| u.0 == part && u.1.contains(says)), "{t:?}: {n:?}");
    n
  };
  assert_eq!(why("Word, wurst", "wurst", "no visual or board").of, [Word]);
  why("board 7", "board 7", "nothing is kept as board 7");
  why("board 12", "board 12", "nothing is kept as board 12");
  why("l", "l", "Light cone and Lanes begin so");
  why("rac", "rac", "Races begins so, and board 5, The race");
  // one kept under a digit is that board's
  let mut a = app();
  open(&mut a, Paths);
  a.keep_board(7);
  assert_eq!(a.visuals_named("board 7").of, [Paths]);
}

/// spec: vis.show
/// spec: full.playlist
#[test]
fn an_entrys_visuals_are_set_in_the_settings_by_keys_alone() {
  let mut a = app();
  plays(&mut a, SOUP, "64", "", 10);
  a.settings_at(Section::Screen);
  let page = a.page(Section::Screen);
  let row = page.iter().position(|s| s.name == "1: visuals").expect("a row for them");
  assert_eq!((&page[row].field, page[row].empty), (&Field::Text(String::new()), "none"), "none, at first");
  assert!(page[row - 1].name == "1: view" && page[row + 1].name == "1: minutes");
  while a.settings_window.as_ref().unwrap().focused < row {
    press(&mut a, Key::Down);
  }
  press(&mut a, Key::Enter);
  type_text(&mut a, "holder, gate rows");
  press(&mut a, Key::Enter);
  assert_eq!(a.settings.screen.playlist[0].visuals, "Holder, Gate rows", "in full, as they are called");
  let about = |a: &App| a.page(Section::Screen)[row].about.clone();
  assert!(about(&a).contains("Gate rows and Holder") || about(&a).contains("Holder and Gate rows"), "{}", about(&a));
  // what is none stays as it was typed, and the page says so
  press(&mut a, Key::Enter);
  type_text(&mut a, ", gaet");
  press(&mut a, Key::Enter);
  assert_eq!(a.settings.screen.playlist[0].visuals, "Holder, Gate rows, gaet");
  let wrong = |a: &App| a.scene().settings.expect("the window").page.groups.iter().flat_map(|g| &g.rows).find(|r| r.0 == row).expect("the row").1.wrong.clone();
  assert!(wrong(&a).is_some_and(|w| w.starts_with("gaet: ")), "{:?}", wrong(&a));
  let set = |a: &mut App, i: usize, v: Value| a.apply(Command::Setting(SettingCmd::Set(Section::Screen, i, v)));
  set(&mut a, row, Value::Text("machine, run lengths".into()));
  assert_eq!(wrong(&a), None, "each is one");
  assert!(about(&a).contains("Not drawn by the program yet: Machine") && about(&a).contains("passed over"), "{}", about(&a));
  set(&mut a, row, Value::Text(String::new()));
  assert_eq!(a.settings.screen.playlist[0].visuals, "");
  // the entry's other fields are where they were
  set(&mut a, row + 1, Value::Num(25.0));
  assert_eq!(a.settings.screen.playlist[0].minutes, 25);
  set(&mut a, row + 2, Value::Press);
  assert_eq!(a.settings.screen.playlist.len(), 1, "and the last removes it");
  // a list kept before there were any names none, and nor does the one shipped
  let kept = r#"{"pattern":"soup 64","speed":"64","view":"Fitted","minutes":10}"#;
  let e: Entry = serde_json::from_str(kept).expect("an entry as it was kept");
  assert_eq!((e.visuals.as_str(), e.minutes), ("", 10));
  assert!(Entry::shipped().iter().all(|e| e.visuals.is_empty()));
}

/// An app on the engines of the GPU the test renders with, on the board of [`apart`].
fn on_gpu(size: Vec2) -> (App, egui_wgpu::RenderState) {
  let (rs, hooks) = gpu_render_state();
  (App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size, settings: apart(size), hooks, ..Default::default() }), rs)
}

/// spec: vis.show
/// spec: viseng.epoch
/// spec: viseng.cone
#[test]
fn epoch_and_light_cone_come_and_go_over_the_cells_on_the_gpu() {
  let (mut a, _rs) = on_gpu(vec(1920.0, 1080.0));
  plays(&mut a, SOUP, "4096", "Epoch, Light cone", 5);
  a.start_saver(false);
  applied(&mut a);
  wait(&mut a, Duration::from_secs(120), |a, _| matches!(a.session.status().gpu, GpuState::Ready { .. } | GpuState::Failed(_))).expect("the GPU's kernels made, or refused");
  if let GpuState::Failed(why) = a.session.status().gpu {
    eprintln!("no GPU's engines here ({why}): skipped");
    return;
  }
  a.session.hold(Some(EngineKind::GpuSharedTile));
  // how many marks of it an overlay draws in part, having looked at each: as much of it as the
  // overlay has come, where it would be drawn whole
  let in_part = |a: &App, ov: Ov, v: VisId| {
    let (f, p, (w, h)) = (a.session.frame(), a.placed(), a.window_px());
    let Some(d) = a.overlay_draws().into_iter().find(|d| d.ov == ov) else { return 0 };
    assert!(d.alpha > 0.0 && d.alpha <= 1.0 && d.alpha == a.vis_alpha(v));
    let made = |alpha: f32| -> Vec<Rect4> {
      let d = [OverlayDraw { alpha, ..d.clone() }];
      rects(&f, &p, &d, [w as u32, h as u32], &mut |_, _, _, _| {}).into_iter().flat_map(|o| o.1).collect()
    };
    let (part, whole) = (made(d.alpha), made(1.0));
    assert_eq!(part.len(), whole.len());
    assert!(part.iter().zip(&whole).all(|(a, b)| (a.x, a.y, a.w, a.h) == (b.x, b.y, b.w, b.h) && (a.rgba[3] - d.alpha * b.rgba[3]).abs() < 1e-5));
    if d.alpha < 1.0 {
      whole.len()
    } else {
      0
    }
  };
  let (mut seen, mut both) = ([0usize; 2], false);
  while since(&a) < 60.0 {
    run_clock(&mut a, 0.25, 0.25);
    assert!(there(&a).is_empty() && a.layout.there().is_empty(), "drawn over the cells, with no panel");
    for (i, (ov, v)) in [(Ov::Epoch, VisId::Epoch), (Ov::Cone, VisId::LightCone)].into_iter().enumerate() {
      seen[i] += in_part(&a, ov, v);
    }
    both |= a.overlays.on(Ov::Epoch) && a.overlays.on(Ov::Cone);
  }
  assert_eq!(&shown(&a)[..2], [VisId::Epoch, VisId::LightCone], "in turn");
  assert!(both, "and for a while both");
  assert!(seen.iter().all(|&n| n > 0), "marks of both drawn in part as they came: {seen:?}");
  a.stop_saver();
  assert!(!a.overlays.on(Ov::Epoch) && !a.overlays.on(Ov::Cone), "off again after it");
}

/// spec: vis.show
#[test]
fn an_overlay_a_person_has_on_stays_on_and_takes_no_turn() {
  let (mut a, _rs) = on_gpu(vec(1920.0, 1080.0));
  open(&mut a, VisId::Epoch);
  assert!(a.overlays.on(Ov::Epoch));
  plays(&mut a, SOUP, "4096", "Epoch, Holder", 5);
  a.start_saver(false);
  applied(&mut a);
  until_there(&mut a, 1, 20.0);
  run_clock(&mut a, 25.0, 0.25);
  assert_eq!(shown(&a), [VisId::Holder], "the universe has its overlays as it had them");
  assert_eq!(a.vis_alpha(VisId::Epoch), 1.0);
  a.stop_saver();
  assert!(a.overlays.on(Ov::Epoch), "it was not the screensaver's to turn off");
}

/// spec: vis.show
#[test]
fn a_visual_half_come_is_half_drawn_its_plate_its_words_and_its_pictures() {
  let size = vec(1920.0, 1080.0);
  let mut settings: Settings = apart(size);
  (settings.light.halo, settings.light.ground) = (false, false);
  let mut a = App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size, engines: ghl::Config::cpu(), settings, ..Default::default() });
  plays(&mut a, &squares_file(), "1,024", "Network, Word", 5);
  a.start_saver(false);
  let (mut h, rs) = harness(a);
  let a = &mut h.state_mut().app;
  applied(a);
  // (what is new of the squares is their population alone, which the session counts four times a
  // second of the wall's clock, and this one is faster: they are not left as settled for that)
  let go_on = |a: &mut App| {
    run_clock(a, 0.25, 0.25);
    a.saver.as_mut().expect("playing").last_new = a.now;
  };
  while there(a).len() < 2 || there(a).iter().any(|t| t.2 < 1.0) {
    go_on(a);
    assert!(entry(a) == 0 && since(a) < 60.0, "two there: {:?}", there(a));
  }
  // the run stopped: the same cells and the same data from here on. (Stopped at a moment from which
  // the ten seconds end between two of the visuals' steps of a pixel, five seconds apart)
  let ends_between = |a: &App| {
    let turns = &a.saver.as_ref().unwrap().show.turns;
    turns.iter().all(|t| (0.5..2.7).contains(&(a.now + SETTLE - show::FADE - t.came.expect("there")).rem_euclid(5.0)))
  };
  while !ends_between(a) {
    go_on(a);
  }
  a.session.pause();
  a.session.settle();
  let g = a.session.status().generation;
  wait(a, Duration::from_secs(20), |a, _| there(a).iter().all(|t| drawn(a, t.0).and_then(|d| d.got).is_some_and(|x| x.generation == g))).expect("of the last generation");
  // (the last box of the run is in, and counted)
  for _ in 0..3 {
    std::thread::sleep(Duration::from_millis(60));
    run_clock(a, 0.3, 0.3);
  }
  let last_new = a.saver.as_ref().unwrap().last_new;
  // (the harness moves the clock by a sixtieth of a second at each step)
  let at = |h: &mut H, t: f64, steps: usize| {
    h.state_mut().t = t - steps as f64 / 60.0;
    h.run_steps(steps);
    prepare(h, &rs);
    (h.render().expect("rendered"), there(&h.state().app))
  };
  let (whole, t1) = at(&mut h, last_new + SETTLE - show::FADE - 0.1, 3);
  let (half, t2) = at(&mut h, last_new + SETTLE - 0.6, 1);
  at(&mut h, last_new + SETTLE - 0.1, 1);
  let (none, t0) = at(&mut h, last_new + SETTLE - 0.01, 1);
  assert!(t1.len() == 2 && t1.iter().all(|t| t.2 == 1.0) && t0.is_empty(), "{t1:?} {t0:?}");
  assert!(t2.iter().all(|t| (0.3..0.7).contains(&t.2)), "{t2:?}");
  assert_eq!(entry(&h.state().app), 0);
  let [rects, meanwhile] = [&t1, &t2].map(|t| t.iter().map(|x| x.1).collect::<Vec<Rect>>());
  assert_eq!(rects, meanwhile, "on the same pixels");
  // how much of each pixel's change has come at half, where there is a change to speak of
  let (mut n, mut sum, mut beyond) = (0, 0.0f64, 0);
  for r in &rects {
    for y in r.min.y as u32..r.max.y as u32 {
      for x in r.min.x as u32..r.max.x as u32 {
        let [p, q, z] = [&whole, &half, &none].map(|i| i.get_pixel(x, y).0);
        for c in 0..3 {
          let (p, q, z) = (p[c] as f64, q[c] as f64, z[c] as f64);
          if (p - z).abs() < 24.0 {
            continue;
          }
          let k = (q - z) / (p - z);
          n += 1;
          sum += k;
          beyond += !(0.1..0.9).contains(&k) as usize;
        }
      }
    }
  }
  let (mean, drawn) = (sum / n as f64, t2[0].2 as f64);
  println!("{n} values, {mean:.3} of the way on average at {drawn:.3}, {beyond} beyond");
  assert!(n > 20_000, "enough to tell: {n}");
  assert!((mean - drawn).abs() < 0.12, "{mean:.3} of the way at {drawn:.3}");
  assert!((beyond as f64) < 0.02 * n as f64, "{beyond} of {n} values are not on the way");
}

/// The screensaver with both visuals of its entry there, about the squares of the drawings: the run
/// is stepped by hand, a generation at every quarter of a second, so that the generations, the
/// places and what the visuals kept of the run are the same each time.
/// spec: vis.show
#[test]
fn the_screensaver_with_its_visuals_as_drawn() {
  for (w, tall) in [(2560.0, 1440.0), (1920.0, 1080.0)] {
    let mut a = playing(vec(w, tall), &squares_file(), "1", "Word, Gate rows", 5);
    a.session.pause();
    a.session.settle();
    let began = a.saver.as_ref().unwrap().started;
    // (the app's clock stands meanwhile: how long the steps take is this machine's)
    let to = |a: &mut App, g: u64| {
      a.session.step(g - a.session.status().generation);
      let until = std::time::Instant::now() + Duration::from_secs(60);
      while a.session.frame().generation != g {
        assert!(std::time::Instant::now() < until, "stepped to {g}");
        std::thread::sleep(Duration::from_millis(1));
        a.tick(a.now);
      }
    };
    hold(&mut a, EngineKind::Host);
    to(&mut a, 2045);
    hold(&mut a, EngineKind::HostCells);
    for g in 2046..=2048 {
      to(&mut a, g);
    }
    assert!(a.now < began + show::FIRST - 1.0, "guard: nothing has come yet");
    let mut t = began + show::FIRST - 1.0;
    while there(&a).len() < 2 || a.saver.as_ref().unwrap().show.turns.iter().any(|x| x.came.is_none_or(|c| t < c + 2.0)) {
      a.tick(t);
      let g = a.session.status().generation + 1;
      a.session.step(1);
      let here = |a: &App| a.session.frame().generation == g && a.open_visuals().iter().all(|&v| a.shown_of(v).0.is_some_and(|x| x.generation == g));
      let until = std::time::Instant::now() + Duration::from_secs(10);
      while !here(&a) {
        assert!(std::time::Instant::now() < until, "generation {g} in every visual");
        std::thread::sleep(Duration::from_millis(1));
        a.tick(t);
      }
      a.saver.as_mut().unwrap().last_new = t;
      t += 0.25;
      assert!(t < began + 40.0, "two there: {:?}", there(&a));
    }
    pin_fetches(&mut a);
    let (mut h, rs) = harness(a);
    h.run_steps(1);
    assert!(h.state().app.saver_name().is_none(), "the entry's name has gone");
    snapshot(&mut h, &rs, &format!("vis_show_{w}x{tall}"));
  }
}

/// The playlist's page of the settings with an entry whose visuals are named at length: the words
/// stay in their field.
/// spec: vis.show
/// spec: full.playlist
#[test]
fn the_playlists_page_as_drawn() {
  let mut a = app_sized(1920.0, 1080.0);
  a.settings.screen.playlist = vec![
    Entry {
      pattern: "soup 256 B3/S23 7".into(),
      speed: "1,024".into(),
      visuals: "Network, Gate rows, Word, Bit-planes, Table loads, Selection, Plain cells' strips, Events".into(),
      ..Entry::default()
    },
    Entry { visuals: "board 3".into(), view: EntryView::Following, ..Entry::default() },
  ];
  a.settings_at(Section::Screen);
  let (mut h, rs) = harness(a);
  h.run_steps(2);
  snapshot(&mut h, &rs, "settings_screen");
}
