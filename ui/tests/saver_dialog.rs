//! The screensaver's settings as Windows asks for them (`/c`): a window with the playlist and nothing else (ui/spec.html, Fullscreen and
//! screensaver).

use crate::common;

use std::{
  path::{Path, PathBuf},
  time::Duration,
};

use common::{e2e::*, *};
use ghl_ui::{
  app::{pages::Section, saver_dialog::DialogScene, App, AppConfig, Command, Request, SettingCmd},
  compose::chrome::saver_dialog::{fits, WIDE},
  keep::{self, Keeper, Places},
  keys::{Key, Mods, Place},
  settings::{Entry, EntryView, Fps, FrameCap, Settings},
  start::Args,
};

/// The list of the drawing.
fn as_drawn() -> Vec<Entry> {
  let of = |pattern: &str, speed: &str, minutes: u32| Entry { pattern: pattern.into(), speed: speed.into(), minutes, ..Entry::default() };
  vec![
    of("", "", 10),
    of("32x32 movie/32x32 movie.mc", "max", 10),
    of("HashLife/Metacell/metapixel-galaxy.mc.gz", "4,096", 10),
    of("16x16 movie/16x16 movie.mc", "max", 10),
    of("soup 1440 B3/S23", "1,024", 5),
  ]
}

/// The program as Windows starts it for them, with the files of a person who made `list` theirs, and more; and where those are.
fn asked_for(list: Vec<Entry>, name: &str) -> (App, PathBuf) {
  let folder = scratch("screensaver", b"").with_file_name(name);
  let _ = std::fs::remove_dir_all(&folder);
  std::fs::create_dir_all(&folder).expect("a scratch folder");
  let mut mine = app();
  mine.settings.screen.playlist = list;
  mine.settings.frames = FrameCap::At(Fps::new(144));
  mine.settings.light.hdr = false;
  Keeper::begun(Places::within(&folder), &keep::read(&Places::within(&folder)), &Settings::default()).keep(&mine.settings).expect("written");
  (begun(&folder), folder)
}

/// The same with the files as they are in `folder`.
fn begun(folder: &Path) -> App {
  let args = Args::parse(Path::new("GHL.scr"), &["/c:1234".to_string()]).expect("words of Windows'");
  let settings = args.begun(Places::within(folder));
  let size = fits(settings.0.screen.entries().len(), 1.0, vec(1920.0, 1040.0));
  let (app, refused) = App::begin(AppConfig { size, engines: ghl::Config::cpu(), ..args.app(settings) });
  assert_eq!(refused, None);
  app
}

fn scene(a: &App) -> std::sync::Arc<DialogScene> {
  a.scene().dialog.expect("the screensaver's settings")
}

/// What the keys are on: "table 2", "4: speed", "OK".
fn on(a: &App) -> String {
  let s = scene(a);
  match s.foot {
    Some(true) => "OK".into(),
    Some(false) => "Cancel".into(),
    None if s.table => format!("table {}", s.at + 1),
    None => a.page(Section::Screen)[s.settings.focused].name.clone(),
  }
}

fn read(folder: &Path) -> Settings {
  keep::read(&Places::within(folder)).settings
}

fn files(folder: &Path) -> [Vec<u8>; 2] {
  ["settings.toml", "session.toml"].map(|f| std::fs::read(folder.join(f)).unwrap_or_default())
}

/// Ticks until what was asked of the disk is there.
fn until(a: &mut App, done: impl Fn(&App) -> bool) {
  assert!(wait(a, Duration::from_secs(20), |a, _| done(a)).is_some(), "what was asked for never came");
}

/// spec: full.scr
#[test]
fn asked_for_its_settings_it_is_the_playlist_and_nothing_else_of_the_program() {
  let (mut a, _folder) = asked_for(as_drawn(), "dialog-alone");
  assert_eq!((a.doc.path.clone(), a.playing, a.requests.clone()), (None, false, vec![]), "no pattern is opened, and nothing asked of the window");
  let s = scene(&a);
  assert_eq!((s.at, s.entries.len(), s.fault.clone(), on(&a).as_str()), (0, 5, None, "table 1"));
  let words: Vec<(&str, &str)> = s.entries.iter().map(|e| (e.pattern.as_str(), e.speed.as_str())).collect();
  assert_eq!(words[0], ("the 8-bit counter", "its tick, 16 a second"));
  assert_eq!(words[4], ("soup 1440 B3/S23", "1,024"));
  assert_eq!(a.place(), Place::Settings);
  // what the program does elsewhere it does not here
  let kept = a.settings.clone();
  for k in [Key::F(1), Key::F(9), Key::F(10), Key::F(11), Key::Space] {
    press(&mut a, k);
  }
  press_mods(&mut a, Key::Char('k'), Mods::CTRL);
  press_mods(&mut a, Key::Char('f'), Mods::CTRL);
  ch(&mut a, 'g');
  a.apply(Command::act("run.play"));
  a.apply(Command::Drop(ghl_ui::patterns::counter()));
  run_for(&mut a, 0.3);
  assert!(a.palette.is_none() && a.saver.is_none() && !a.playing && !a.fullscreen && a.doc.path.is_none());
  assert_eq!((on(&a).as_str(), a.settings == kept, a.requests.len()), ("table 1", true, 0));
}

/// spec: full.scr
#[test]
fn the_playlist_is_changed_without_a_mouse() {
  let (mut a, _folder) = asked_for(as_drawn(), "dialog-keys");
  let keys = |a: &mut App, of: &[(Key, &str)]| {
    for (k, want) in of {
      press(a, *k);
      assert_eq!(on(a), *want, "after {k:?}");
    }
  };
  // the table, and into the fields of an entry
  keys(&mut a, &[(Key::Down, "table 2"), (Key::End, "table 5"), (Key::Down, "table 5"), (Key::Home, "table 1"), (Key::PageDown, "table 2"), (Key::Enter, "2: pattern")]);
  keys(&mut a, &[(Key::Down, "2: speed"), (Key::PageDown, "3: speed"), (Key::PageUp, "2: speed")]);
  // a speed typed; a wrong one says why, and in the table too
  press(&mut a, Key::Enter);
  press_mods(&mut a, Key::Char('a'), Mods::CTRL);
  type_text(&mut a, "fast");
  assert!(scene(&a).fields[1].1.wrong.is_some(), "while it is typed");
  press(&mut a, Key::Enter);
  assert_eq!(scene(&a).entries[1].wrong, (false, true));
  press(&mut a, Key::Enter);
  press_mods(&mut a, Key::Char('a'), Mods::CTRL);
  type_text(&mut a, "2^10 a frame");
  press(&mut a, Key::Enter);
  assert_eq!((a.settings.screen.playlist[1].speed.as_str(), scene(&a).entries[1].wrong), ("2^10 a frame", (false, false)));
  // the view from its list; how long, a step at a time
  keys(&mut a, &[(Key::Down, "2: view"), (Key::Enter, "2: view")]);
  assert!(scene(&a).settings.list.is_some(), "its list is open");
  press(&mut a, Key::Down);
  press(&mut a, Key::Enter);
  assert_eq!(a.settings.screen.playlist[1].view, EntryView::CHOICES[1]);
  keys(&mut a, &[(Key::Down, "2: visuals"), (Key::Down, "2: minutes"), (Key::Right, "2: minutes")]);
  assert_eq!(a.settings.screen.playlist[1].minutes, 11);
  // one more, and it taken out again: that before it is in hand then, for it was the last
  keys(&mut a, &[(Key::Down, "Add the open pattern"), (Key::Enter, "6: pattern")]);
  assert_eq!((a.settings.screen.playlist.len(), a.settings.screen.playlist[5].clone()), (6, Entry::default()), "an entry to be filled in");
  keys(&mut a, &[(Key::End, "Shuffle"), (Key::Up, "6: remove"), (Key::Enter, "5: remove"), (Key::Down, "Shuffle"), (Key::Space, "Shuffle")]);
  assert_eq!((a.settings.screen.playlist.len(), a.settings.screen.shuffle), (5, true));
  // Tab goes round, and Delete in the table takes an entry out: the next has its place
  keys(&mut a, &[(Key::Tab, "OK"), (Key::Right, "Cancel"), (Key::Left, "OK"), (Key::Tab, "Cancel"), (Key::Tab, "table 5"), (Key::Home, "table 1"), (Key::Delete, "table 1")]);
  assert_eq!((a.settings.screen.playlist.len(), scene(&a).entries[0].pattern.as_str()), (4, "32x32 movie/32x32 movie.mc"));
  let back = |a: &mut App, want: &str| {
    press_mods(a, Key::Tab, Mods::SHIFT);
    assert_eq!(on(a), want);
  };
  back(&mut a, "Cancel");
  back(&mut a, "OK");
  back(&mut a, "Shuffle");
  back(&mut a, "table 1");
  // the last one stays
  keys(&mut a, &[(Key::Delete, "table 1"), (Key::Delete, "table 1"), (Key::Delete, "table 1"), (Key::Delete, "table 1")]);
  assert_eq!(a.settings.screen.playlist.len(), 1);
  assert!(scene(&a).out.1.enabled.is_err());
  assert!(a.requests.is_empty() && !a.quit);
}

/// spec: full.scr
#[test]
fn ok_keeps_the_playlist_and_nothing_else_and_cancel_keeps_nothing() {
  let (mut a, folder) = asked_for(as_drawn(), "dialog-ok");
  let (before, was) = (read(&folder), files(&folder));
  let change = |a: &mut App| {
    press(a, Key::Delete);
    press(a, Key::Enter);
    press(a, Key::Enter);
    press_mods(a, Key::Char('a'), Mods::CTRL);
    type_text(a, "soup 300");
  };
  // Esc leaves the field, and then the window; so do its close button, Windows', and Cancel
  change(&mut a);
  press(&mut a, Key::Escape);
  assert!(!a.quit && scene(&a).settings.typing.is_none());
  press(&mut a, Key::Escape);
  assert!(a.quit && a.requests == [Request::Quit]);
  a.keep_last();
  assert_eq!(files(&folder), was, "nothing is written");
  for leave in [Command::Window(Request::Quit), Command::Setting(SettingCmd::Close(false)), Command::act("own.cancel"), Command::act("frame.quit")] {
    let mut a = begun(&folder);
    change(&mut a);
    a.apply(leave.clone());
    assert!(a.quit && a.requests.last() == Some(&Request::Quit), "{leave:?}");
    a.keep_last();
    assert_eq!(files(&folder), was, "{leave:?}");
  }
  // OK takes what is still being typed, keeps it, and is over with that
  let mut a = begun(&folder);
  change(&mut a);
  press_mods(&mut a, Key::Enter, Mods::CTRL);
  until(&mut a, |a| a.quit);
  assert_eq!(a.requests, [Request::Quit]);
  a.keep_last();
  let after = read(&folder);
  assert_eq!((after.screen.playlist.len(), after.screen.playlist[0].pattern.as_str()), (4, "soup 300"));
  assert_eq!(Settings { screen: before.screen.clone(), ..after }, before, "and of the settings the playlist alone is another");
  assert_eq!(files(&folder)[1], was[1], "what this machine remembers is as it was");
}

/// Before this version's file is there: all of the one before is read, and with OK written with the playlist, for it is not read again.
/// spec: full.scr, own.settings
#[test]
fn with_the_settings_of_the_version_before_cancel_writes_nothing_and_ok_all_of_them() {
  let folder = scratch("screensaver", b"").with_file_name("dialog-before");
  let _ = std::fs::remove_dir_all(&folder);
  std::fs::create_dir_all(&folder).expect("a scratch folder");
  std::fs::write(folder.join("settings.json"), r#"{ "version": 1, "pointer_off": true, "frames": { "At": 144 } }"#).unwrap();
  let mut a = begun(&folder);
  assert_eq!((a.settings.frames, a.settings.pointer_off), (FrameCap::At(Fps::new(144)), true), "guard: it is read");
  press(&mut a, Key::Delete);
  press(&mut a, Key::Escape);
  a.keep_last();
  assert!(a.quit && !folder.join("settings.toml").exists() && !folder.join("session.toml").exists());
  let mut a = begun(&folder);
  press(&mut a, Key::Delete);
  press_mods(&mut a, Key::Enter, Mods::CTRL);
  until(&mut a, |a| a.quit);
  a.keep_last();
  let after = read(&folder);
  assert_eq!((after.frames, after.pointer_off, after.screen.playlist.len()), (FrameCap::At(Fps::new(144)), true, 4));
}

/// spec: full.scr
#[test]
fn a_playlist_that_cannot_be_kept_keeps_the_window_open_and_says_why() {
  let (mut a, folder) = asked_for(as_drawn(), "dialog-fault");
  let file = folder.join("settings.toml");
  press(&mut a, Key::Delete);
  // (a hand was at the file meanwhile, and it is no settings' file now)
  std::fs::write(&file, "version = 2\n[screen\n").unwrap();
  press(&mut a, Key::Tab);
  press(&mut a, Key::Tab);
  press(&mut a, Key::Enter);
  until(&mut a, |a| scene(a).fault.is_some());
  assert!(!a.quit && a.requests.is_empty(), "it stays, with what was changed");
  assert_eq!((on(&a).as_str(), a.settings.screen.playlist.len()), ("OK", 4));
  assert!(scene(&a).fault.as_ref().unwrap().starts_with("Not kept: settings.toml: line 2"), "{:?}", scene(&a).fault);
  press(&mut a, Key::Escape);
  a.keep_last();
  assert!(a.quit);
  assert_eq!(std::fs::read_to_string(&file).unwrap(), "version = 2\n[screen\n", "the file stays as the hand left it");
  // where it cannot be read from the start, that is said from the start
  let a = begun(&folder);
  assert!(scene(&a).fault.is_some());
  let (h, _rs) = harness(a);
  let said = scene(&h.state().app).fault.clone().unwrap();
  assert!(has(&h, &said), "{said}");
}

/// spec: full.scr
#[test]
fn its_window_is_as_high_as_its_list_and_no_larger_than_the_display() {
  let room = vec(1920.0, 1040.0);
  let of = |n: usize| fits(n, 1.0, room);
  assert_eq!(of(5).x, WIDE);
  assert_eq!((of(1), of(5), of(8).y - of(5).y), (of(5), of(5), 72.0), "as high as five entries at the least, 24 more for each");
  assert_eq!(of(40), of(12), "and then they scroll");
  let large = fits(5, 1.25, room);
  assert_eq!(large, of(5) * 1.25, "as large as the settings have the chrome");
  // a small display: fewer rows, and then all of it smaller
  for (asked, room) in [(2.0, vec(1366.0, 768.0)), (1.0, vec(1229.0, 648.0)), (1.0, vec(615.0, 346.0)), (1.0, vec(400.0, 900.0))] {
    let s = fits(12, asked, room);
    assert!(s.x <= room.x + 0.01 && s.y <= room.y + 0.01 && s.x > 0.5 * room.x.min(room.y), "{asked} in {room:?}: {s:?}");
  }
  // whatever size it is made in, it is drawn as wide as that
  let (mut a, _folder) = asked_for(as_drawn(), "dialog-size");
  a.apply(Command::Resize(fits(5, 1.5, room), 1.25));
  assert_eq!((a.size.x, a.scale), (WIDE, 1.875));
}

/// spec: full.scr
#[test]
fn it_is_worked_by_the_pointer_and_moved_by_its_head() {
  let (a, _folder) = asked_for(as_drawn(), "dialog-pointer");
  let (mut h, _rs) = harness(a);
  let now = |h: &egui_kittest::Harness<'static, World>| on(&h.state().app);
  click(&mut h, "Entry 3: 10 minutes of the round");
  assert_eq!(now(&h), "table 3");
  click(&mut h, "Entry 5: soup 1440 B3/S23");
  assert_eq!(now(&h), "table 5");
  click(&mut h, "Take entry 5 out");
  assert_eq!((now(&h).as_str(), scene(&h.state().app).entries.len()), ("4: remove", 4));
  click(&mut h, "Add an entry");
  assert_eq!((now(&h).as_str(), scene(&h.state().app).entries.len()), ("5: pattern", 5));
  click(&mut h, "Shuffle");
  assert!(h.state().app.settings.screen.shuffle);
  // its head moves it, where nothing else is
  let from = egui::pos2(300.0, 26.0);
  h.drag_at(from);
  h.run_steps(1);
  h.hover_at(from + vec(30.0, 10.0));
  h.run_steps(2);
  assert!(h.state().app.requests.contains(&Request::DragWindow), "{:?}", h.state().app.requests);
  h.drop_at(from + vec(30.0, 10.0));
  h.run_steps(1);
  h.state_mut().app.requests.clear();
  click(&mut h, "OK: keep the playlist");
  until(&mut h.state_mut().app, |a| a.quit);
}

/// The window as it is drawn: the second of its entries in hand.
pub fn drawn(name: &str) -> App {
  let (mut a, _folder) = asked_for(as_drawn(), name);
  press(&mut a, Key::Down);
  until(&mut a, App::playlist_ready);
  a
}

/// spec: full.scr
#[test]
fn the_screensavers_settings_as_drawn() {
  let (mut h, rs) = harness(drawn("dialog-drawn"));
  h.run_steps(3);
  snapshot(&mut h, &rs, "saver_dialog");
}

/// More of them than its table has room for, one with a file that is not there and one with a speed that is none; its list open; at another size.
#[test]
fn the_screensavers_settings_look() {
  let mut list = as_drawn();
  list.extend(as_drawn());
  list.extend(as_drawn());
  list[12].pattern = "no such file.rle".into();
  list[13].speed = "fast".into();
  list[13].minutes = 240;
  let (mut a, _folder) = asked_for(list, "dialog-look");
  press(&mut a, Key::End);
  press(&mut a, Key::Up);
  press(&mut a, Key::Enter);
  until(&mut a, App::playlist_ready);
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  look(&mut h, &rs, "saver_dialog_many");
  for k in [Key::Down, Key::Down, Key::Enter] {
    press(&mut h.state_mut().app, k);
  }
  h.run_steps(3);
  look(&mut h, &rs, "saver_dialog_list");
  let (mut a, _folder) = asked_for(as_drawn(), "dialog-small");
  a.apply(Command::Resize(fits(5, 1.0, vec(1229.0, 560.0)), 1.5));
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  look(&mut h, &rs, "saver_dialog_small");
}
