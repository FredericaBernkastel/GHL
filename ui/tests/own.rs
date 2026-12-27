//! Making it one's own (ui/spec.html): what a person changes is kept as text, comes back at the next start and goes with them to another machine.

use std::{
  collections::BTreeMap,
  path::{Path, PathBuf},
  time::Duration,
};

use egui::vec2;
use ghl::EngineKind;
use ghl_ui::{
  app::{
    colours::Palettes,
    overlays::{On, Ov, OwnField, OwnOverlay, Ramp, Style},
    probe::ProbeSettings,
    rate::{Cost, Costs},
    vis_results::Measured,
    pages::Section,
    settings_window::SettingCmd,
    App, Asked, Command, PanelCmd, Scale, Start, ViewState,
  },
  board::{Board, BoardVis, Lock, Overlap, PanelId, Shown, VisBoard, SHIPPED},
  compose::kit::hive,
  keep::{self, Keeper, Places, Roots},
  keys::{Key, Mods},
  results::{First, Kind},
  settings::*,
  start::Args,
  vis::VisId,
  vis_set,
};

use crate::common::{self, *};

/// A folder of the test's own for a person's files.
fn folder(name: &str) -> PathBuf {
  let f = scratch("own", b"").with_file_name(name);
  let _ = std::fs::remove_dir_all(&f);
  std::fs::create_dir_all(&f).expect("a scratch folder");
  f
}

fn text(p: &Path) -> String {
  std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// Settings of which none is as shipped, and none of what a machine remembers.
fn everything() -> Settings {
  let size = vec2(1920.0, 1080.0);
  let vis = |v| PanelId::Vis(v);
  let on = |ov, strength| On { ov, strength };
  let kept = Kept { cx: -7, cy: 1 << 60, fx: 0.25, fy: 0.1, scale: -3, cursor: Some((i64::MIN, 4)) };
  let mut board = Board::shipped_in(size);
  board.panels.reverse();
  for p in &mut board.panels {
    (p.touched, p.paper) = (p.touched + 100, !p.paper);
    (p.place.dx, p.place.w) = (p.place.dx + 1.5, p.place.w + 0.1);
    p.shown = if p.shown == Shown::Open { Shown::Min } else { Shown::Open };
    p.lock = Some(Lock::word(-64, 3));
  }
  (board.links, board.called, board.middle) = (vec![(PanelId::Readout, vis(VisId::Word))], Some(PanelId::Log), Some(VisId::Epoch));
  let mut own = VisSettings { lengths_minutes: 30, ..Default::default() };
  own.boards.insert(3, VisBoard { name: Some("mine".into()), visuals: vec![BoardVis { vis: VisId::Word, place: Some(board.panel(PanelId::Log).place), max: true, lock: Some(Lock::word(32, 0)), paper: true }] });
  own.set(VisId::Word, &vis_set::HISTORY, 0);
  let layout = Arrangement { board: Board { links: Vec::new(), ..Board::shipped_in(size) }, board_as_shipped: SHIPPED, overlays: vec![on(Ov::Tiles, 0.4)], legend: true };
  Settings {
    here: Here {
      window: Some((-8, 12, 1600, 900, true)),
      last: Some(Last { cells: LastCells::Soup { size: (64, 32), seed: u64::MAX }, rule: Some("B36/S23".into()), view: kept, speed: "2^10 a frame".into() }),
      last_folder: Some("C:\\patterns".into()),
      open_folders: vec!["C:\\patterns\\a".into()],
      locks_of: Some("C:\\patterns\\a.rle Hutton32".into()),
      recent: vec![Recent { path: "C:\\patterns\\a.rle".into(), rule: "Hutton32".into() }],
      measured: vec![Measured { date: "2026-12-27".into(), name: "a".into(), file: Some("patterns/a.rle".into()), rule: "Life".into(), kind: Kind::LifeLike, gens: 1 << 40, boxed: (3, 4), cpu: Some((0.1 + 0.2, First::of(EngineKind::Host, false))), gpu: None, beside: true }],
    },
    pointer_off: true,
    frames: FrameCap::At(Fps::new(144)),
    theme: Theme { accent: Some(Rgb([0x8F, 0x7B, 0xFF])), size: 1.1, glow: 2.3, halo: false, ground: false },
    dressing: Dressing { dust: false, floor: false, rings: false, corners: false },
    keys: [("run.max".to_string(), "Ctrl+J".to_string()), ("view.fit".into(), String::new())].into(),
    palettes: Palettes([("Hutton32".to_string(), BTreeMap::from([(9, Rgb([1, 2, 3])), (31, Rgb([255, 255, 255]))]))].into()),
    light: LightSettings { hdr: false, paper: Some(203.5), peak: Some(600.0), mean: 400.0, afterglow: false, fall: 0.3, sparks: true, flash_guard: false, dark_states: [("Life".to_string(), vec![1])].into() },
    scale: ScaleSettings { grid: false, icons: false, blend: true },
    engines: EngineSettings { leave_one: true, host_memory_mb: Some(1024) },
    screen: ScreenSettings {
      display: Some("\\\\.\\DISPLAY2".into()),
      playlist: vec![Entry { pattern: "soup 512 B3/S23 7".into(), speed: "64".into(), view: EntryView::Kept(3), visuals: "board 3".into(), minutes: 7 }, Entry { minutes: 240, view: EntryView::Following, ..Entry::default() }],
      shuffle: true,
    },
    folders: Folders { patterns: vec!["D:\\mine".into()], rules: Vec::new() },
    readout: ReadoutSettings { ticks: false, population: false },
    dial: DialSettings { needle_glows: false },
    drawer: DrawerSettings { rules: false },
    probe: ProbeSettings { strip_secs: 30.0, race_pause_ms: Some(16.0), log_hidden: vec!["race".into()] },
    panels: PanelSettings { overlap: Overlap::GiveWay },
    overlays: ghl_ui::app::overlays::OverlaySettings {
      styles: vec![(Ov::Bbox, Style { fill: 0.7, line: 2.5, least: 3, marks: false })],
      sets: [(1, vec![on(Ov::Tiles, 0.3), on(Ov::Own(0), 1.0)]), (9, Vec::new())].into(),
      own: vec![OwnOverlay { name: "Population of a \"node\"".into(), field: OwnField::NodeLive, ramp: Ramp::Accent, level: 7 }],
      nodes_level: 9,
      legend: true,
    },
    vis: own,
    layouts: [("Work \u{2013} \"two\"".to_string(), layout)].into(),
    overlays_on: vec![on(Ov::Bbox, 1.0), on(Ov::Nodes, 0.35)],
    board,
    board_as_shipped: SHIPPED,
    patterns: [
      ("C:\\patterns\\a.rle".to_string(), Notes { tick: Some(272), kept: [(1, kept)].into() }),
      ("untitled".into(), Notes { tick: Some(u64::MAX), kept: BTreeMap::new() }),
    ]
    .into(),
    frame_costs: Costs {
      of: "a".into(),
      file: Some("C:\\patterns\\a.rle".into()),
      rule: "Life".into(),
      on: ghl_ui::app::rate::On { px: (2560, 1440), hdr: true, held: Some("tiles".into()), left_out: vec!["events".into()] },
      costs: vec![Cost { fps: 60, drawn: 59.9, speed: 1.25e5, share: 1.0, spread: 0.01, day: "2026-12-27".into() }],
      uneven: vec![2000],
    },
  }
}

/// The fields of `a` that are what `b` has, by their names.
fn unchanged(at: &str, a: &serde_json::Value, b: &serde_json::Value, out: &mut Vec<String>) {
  match (a, b) {
    // (what is under names of a person's is changed where there is anything)
    (serde_json::Value::Object(a), serde_json::Value::Object(b)) if a.keys().eq(b.keys()) => {
      a.iter().for_each(|(k, v)| unchanged(&format!("{at}.{k}"), v, &b[k], out));
    }
    _ if a == b => out.push(at.to_string()),
    _ => {}
  }
}

/// spec: own.settings
#[test]
fn each_setting_is_in_its_file_as_text_and_is_read_back_as_it_was() {
  let all = everything();
  let json = |s: &Settings| (serde_json::to_value(s).unwrap(), serde_json::to_value(&s.here).unwrap());
  let (mut same, (a, b)) = (Vec::new(), (json(&all), json(&Settings::default())));
  unchanged("", &a.0, &b.0, &mut same);
  unchanged("here", &a.1, &b.1, &mut same);
  assert_eq!(same, [".board_as_shipped"; 0], "guard: a field this test forgot");
  let back = common::reopened(&all);
  assert_eq!(back, all);
  // a file has nothing that is as shipped: as shipped it has nothing but what it says of itself
  let roots = Roots::here();
  for (name, text) in [("settings", keep::settings_text(&Settings::default(), &roots)), ("session", keep::here_text(&Here::default()))] {
    let text = text.unwrap();
    let lines: Vec<&str> = text.lines().filter(|l| !l.starts_with('#') && !l.is_empty()).collect();
    assert_eq!(lines, ["version = 2"], "{name}");
  }
  let mut one = Settings::default();
  one.light.fall = 0.3;
  one.vis.set(VisId::Word, &vis_set::HISTORY, 0);
  let text = keep::settings_text(&one, &roots).unwrap();
  assert!(text.ends_with("\nversion = 2\n\n[light]\nfall = 0.3\n\n[vis.own]\n\"visrule.cells\" = { history = 0 }\n"), "{text}");
  // and the two files say apart what is the person's and what is this machine's
  let (mine, here) = (keep::settings_text(&all, &roots).unwrap(), keep::here_text(&all.here).unwrap());
  assert!(!mine.contains("1600") && !mine.contains("recent") && !here.contains("accent") && here.contains("window = [-8, 12, 1600, 900, true]"), "{mine}\n{here}");
}

/// The file of one person, their folders elsewhere on the other machine.
/// spec: own.settings
#[test]
fn a_file_written_on_one_account_is_read_on_another_with_its_paths() {
  let roots = |home: &str, ghl: &str| Roots { home: home.into(), ghl: ghl.into() };
  let (one, two) = (roots("C:\\Users\\Ada", "C:\\Users\\Ada\\src\\ghl"), roots("D:\\people\\Ada L", "E:\\ghl"));
  let mut s = Settings::default();
  s.folders.patterns = vec!["C:\\Users\\ada\\Patterns".into(), "C:\\Users\\Ada\\src\\ghl\\research\\golly".into(), "C:\\Users\\Ada2\\x".into(), "C:\\Users\\Ada".into()];
  s.folders.rules = vec!["Z:\\rules".into()];
  s.screen.playlist = vec![Entry { pattern: "C:\\Users\\Ada\\a.rle".into(), ..Entry::default() }, Entry { pattern: "32x32 movie/32x32 movie.mc".into(), ..Entry::default() }];
  s.patterns.insert("C:\\Users\\Ada\\a.rle".into(), Notes { tick: Some(9), ..Notes::default() });
  s.frame_costs.file = Some("C:\\Users\\Ada\\src\\ghl\\b.mc".into());
  let text = keep::settings_text(&s, &one).unwrap();
  assert!(!text.to_lowercase().contains("ada\\"), "whose it is, is in no path of it:\n{text}");
  let (back, strangers) = keep::settings_of(&text, &two).unwrap();
  let paths = |v: &[PathBuf]| -> Vec<String> { v.iter().map(|p| p.display().to_string()).collect() };
  assert_eq!(paths(&back.folders.patterns), ["D:\\people\\Ada L\\Patterns", "E:\\ghl\\research\\golly", "C:\\Users\\Ada2\\x", "D:\\people\\Ada L"]);
  assert_eq!((paths(&back.folders.rules), strangers.len()), (vec!["Z:\\rules".to_string()], 0));
  assert_eq!(back.screen.playlist.iter().map(|e| e.pattern.as_str()).collect::<Vec<_>>(), ["D:\\people\\Ada L\\a.rle", "32x32 movie/32x32 movie.mc"]);
  assert_eq!(back.patterns.keys().collect::<Vec<_>>(), ["D:\\people\\Ada L\\a.rle"]);
  assert_eq!(back.frame_costs.file.as_deref(), Some("E:\\ghl\\b.mc"));
  // the program's own folders are as shipped on either
  let shipped = keep::settings_text(&Settings::default(), &Roots::here()).unwrap();
  assert_eq!(keep::settings_of(&shipped, &Roots::here()).unwrap().0.folders, Folders::default());
}

/// spec: own.settings
#[test]
fn what_a_hand_wrote_in_the_file_stays_and_only_what_changed_is_written() {
  let places = Places::within(&folder("hand"));
  let hand = "\u{feff}# mine\r\nversion = 2   # yes\r\nframes = 120 # half\r\n\r\n[theme]\r\nhalo   = false\r\nglow = 2 # bright\r\n\r\n[lihgt]\r\nmean = 3\r\n\r\n[light]\r\n# not too long\r\nfall = 0.5\r\n\r\n[keys]\r\n\"run.max\" = \"Ctrl+J\"\r\n";
  std::fs::write(&places.settings, hand).unwrap();
  let found = keep::read(&places);
  assert_eq!(found.unread, None);
  assert_eq!(found.strangers, [(9, "lihgt".to_string())]);
  let mut s = found.settings.clone();
  assert_eq!((s.frames, s.theme.halo, s.theme.glow, s.light.fall), (FrameCap::At(Fps::new(120)), false, 2.0, 0.5));
  let mut k = Keeper::begun(places.clone(), &found, &s);
  assert_eq!(k.keep(&s), Ok(false), "nothing changed");
  assert_eq!(text(&places.settings), hand);
  // one changed, one put back to the shipped value, one new, and a table that empties
  s.theme.glow = 0.5;
  s.theme.halo = true;
  s.scale.blend = true;
  s.keys.clear();
  assert_eq!(k.keep(&s), Ok(true));
  let want = "\u{feff}# mine\r\nversion = 2   # yes\r\nframes = 120 # half\r\n\r\n[theme]\r\nglow = 0.5 # bright\r\n\r\n[lihgt]\r\nmean = 3\r\n\r\n[light]\r\n# not too long\r\nfall = 0.5\r\n\r\n[scale]\r\nblend = true\r\n";
  assert_eq!(text(&places.settings), want);
  // a hand changes another meanwhile: it stays, and what the program does not know of it is not undone
  std::fs::write(&places.settings, want.replace("0.5\r\n\r\n[scale]", "0.25\r\n\r\n[scale]")).unwrap();
  s.pointer_off = true;
  assert_eq!(k.keep(&s), Ok(true));
  let after = keep::read(&places).settings;
  assert_eq!((after.light.fall, after.pointer_off, after.theme.glow), (0.25, true, 0.5));
}

/// spec: own.settings
#[test]
fn two_of_the_programs_windows_keep_what_each_changed() {
  let places = Places::within(&folder("two"));
  let begun = || {
    let f = keep::read(&places);
    (Keeper::begun(places.clone(), &f, &f.settings), f.settings)
  };
  let ((mut a, mut one), (mut b, mut two)) = (begun(), begun());
  one.theme.glow = 0.0;
  one.palettes.0.insert("Life".into(), [(1, Rgb([1, 1, 1]))].into());
  a.keep(&one).unwrap();
  two.dressing.dust = false;
  two.palettes.0.insert("Hutton32".into(), [(2, Rgb([2, 2, 2]))].into());
  b.keep(&two).unwrap();
  one.light.fall = 1.0;
  a.keep(&one).unwrap();
  let s = keep::read(&places).settings;
  assert_eq!((s.theme.glow, s.dressing.dust, s.light.fall), (0.0, false, 1.0));
  assert_eq!(s.palettes.0.keys().collect::<Vec<_>>(), ["Hutton32", "Life"]);
}

/// A setting that is wrong is named with its line, and none is guessed at.
/// spec: own.settings
#[test]
fn a_file_that_is_wrong_is_refused_by_its_line_and_says_what_would_be_right() {
  let of = |text: &str| keep::settings_of(text, &Roots::here()).map(|_| ()).unwrap_err();
  for (text, line, why) in [
    ("[light]\nfall = 0.3\n", None, "it does not say its version: version = 2, on a line of its own before the first [table]"),
    ("version = 3\n", Some(1), "it is of version 3, and this program reads up to 2"),
    ("version = 1\n", Some(1), "version is 1, and this program reads version 2"),
    ("version = \"2\"\n", Some(1), "version is \"2\", and this program reads version 2"),
    ("version = 2\n\n[light]\nfall = 5\n", Some(4), "light.fall is 5, and goes from 0.05 to 1"),
    ("version = 2\n[light]\nmean = nan\n", Some(3), "light.mean is NaN, and goes from 100 to 1000"),
    ("version = 2\n[light]\npaper = 900\n", Some(3), "light.paper is 900, and goes from 80 to 400"),
    ("version = 2\n[light]\nhdr = 1\n", Some(3), "light.hdr is 1, and has to be true or false"),
    ("version = 2\n[light]\nfall = \"slow\"\n", Some(3), "light.fall is \"slow\", and has to be a number"),
    ("version = 2\nlight = 3\n", Some(2), "light is 3, and has to be a table"),
    ("version = 2\n[theme]\naccent = \"teal\"\n", Some(3), "theme.accent is \"teal\", and is a colour as #45E6D6"),
    ("version = 2\n[theme]\naccent = \"#FF4D6A\"\n", Some(3), "theme.accent is #FF4D6A, and "),
    ("version = 2\n[theme]\nsize = 4.0\n", Some(3), "theme.size is 4, and goes from 0.75 to 2"),
    ("version = 2\n[panels]\noverlap = \"Never\"\n", Some(3), "panels.overlap is \"Never\", and has to be one of Overlap, GiveWay"),
    ("version = 2\n[engines]\nhost_memory_mb = 77\n", Some(3), "engines.host_memory_mb is 77, and has to be one of 512, 1024, 2048, 4096, 8192"),
    ("version = 2\n[keys]\n\"run.max\" = \"Ctrl+S\"\n\"view.fit\" = \"Ctrl+S\"\n", Some(3), "keys.\"run.max\" is \"Ctrl+S\", which view.fit has in the same place"),
    ("version = 2\n[palettes.Life]\n0 = \"#FFFFFF\"\n", Some(3), "palettes.Life.0 is the empty state's, which is the dark of the universe"),
    ("version = 2\n[palettes.Life]\nx = \"#FFFFFF\"\n", Some(3), "palettes.Life.x is under a key that has to be a number"),
    ("version = 2\n[palettes.Life]\n300 = \"#FFFFFF\"\n", Some(3), "palettes.Life.300 is under a key that has to be a number"),
    ("version = 2\n[overlays.sets]\n0 = []\n", Some(3), "overlays.sets.0 is under none of the digits 1 to 9"),
    ("version = 2\n[screen]\nplaylist = [\n  { pattern = \"\", speed = \"\", view = \"Fitted\", minutes = 0 },\n]\n", Some(4), "screen.playlist.0.minutes is 0, and goes from 1 to 240"),
    ("version = 2\n[screen]\nplaylist = [{ pattern = \"\" }]\n", Some(3), "screen.playlist.0 has no speed"),
    ("version = 2\n[vis.own]\n\"visrule.cells\" = { history = 9 }\n", Some(3), "vis.own.\"visrule.cells\".history is 9, and goes from 0 to 1"),
    ("version = 2\nframes = 120\nframes = 60\n", Some(3), "not TOML: "),
    ("version = 2\n[light\n", Some(2), "not TOML: "),
    ("version = 2\n[layouts.\" \"]\nlegend = true\n", Some(2), "layouts.\" \" is an arrangement without a name"),
    ("version = 2\n[patterns.a.kept]\n12 = { cx = 0, cy = 0, fx = 0.0, fy = 0.0, scale = 1 }\n", Some(3), "patterns.a.kept.12 is under none of the digits 1 to 9"),
  ] {
    let (at, said) = of(text);
    assert_eq!((at, said.starts_with(why)), (line, true), "{text}\n{said}\n(wanted {line:?}: {why})");
    assert!(!said.ends_with('.') && !said.contains('\n') && !said.contains('`'), "{said}");
  }
}

/// A file of the version before, as the program wrote one: read, and written as this version's files as the program ends, itself left as it is. A start
/// that comes to nothing has written none.
/// spec: own.settings
#[test]
fn the_file_of_the_version_before_is_read_and_left_as_it_is() {
  let places = Places::within(&folder("before"));
  let glider = scratch("before.rle", GLIDER.as_bytes()).display().to_string();
  let old = serde_json::json!({
    "version": 1,
    "recent": [{ "path": glider, "rule": "Life" }],
    "patterns": { glider.clone(): { "tick": 4, "kept": { "2": { "cx": 1, "cy": 2, "fx": 0.5, "fy": 0.5, "scale": 8, "cursor": null } } } },
    "board": serde_json::to_value(Board::shipped_in(vec2(1920.0, 1080.0))).unwrap(),
    "board_as_shipped": 3,
    "rule_folders": ["D:\\rules"],
    "last_folder": "D:\\patterns",
    "pointer_off": true,
    "readout": { "ticks": false, "population": true },
    "dial": { "needle_glows": true },
    "drawer": { "rules": true, "folders": ["D:\\patterns"] },
    "open_folders": ["D:\\patterns\\a"],
    "window": [10, 20, 1600, 900, false],
    "light": { "hdr": true, "paper": null, "peak": null, "mean": 250.0, "afterglow": true, "fall": 0.10000000149011612, "glow": 0.5, "sparks": false, "halo": false, "ground": true, "flash_guard": true, "dark_states": {} },
    "scale": { "grid": false, "icons": true, "blend": false },
    "frames": { "At": 144 },
    "overlays": { "styles": [], "sets": [null, [{ "ov": "Tiles", "strength": 0.5 }], null, null, null, null, null, null, null], "own": [], "nodes_level": 6, "legend": false },
    "vis": { "lengths_minutes": 5, "boards": [null, null, null, { "name": null, "visuals": [{ "vis": "Word", "place": null }] }], "own": { "visrule.cells": { "history": 0 } } },
    "locks_of": null,
    "a setting of nobody's": 3
  });
  let before = serde_json::to_string_pretty(&old).unwrap();
  std::fs::write(places.before.as_ref().unwrap(), &before).unwrap();
  let check = |s: &Settings| {
    assert_eq!((s.theme.glow, s.theme.halo, s.theme.ground, s.light.fall), (0.5, false, true, 0.1));
    assert_eq!((s.scale.grid, s.dressing.floor, s.dressing.dust), (false, false, true), "the crosses had the lattice's switch");
    assert_eq!((&s.folders.patterns, &s.folders.rules), (&vec![PathBuf::from("D:\\patterns")], &vec![PathBuf::from("D:\\rules")]));
    assert_eq!(s.frames, FrameCap::At(Fps::new(144)));
    assert_eq!(s.overlays.sets, [(2, vec![On { ov: Ov::Tiles, strength: 0.5 }])].into());
    assert_eq!((s.vis.boards.keys().collect::<Vec<_>>(), s.vis.get(VisId::Word, &vis_set::HISTORY)), (vec![&4], 0));
    assert_eq!((s.patterns[&glider].tick, s.patterns[&glider].kept[&2].scale), (Some(4), 8));
    assert_eq!((s.here.window, s.here.recent.len(), &s.here.last), (Some((10, 20, 1600, 900, false)), 1, &None));
    assert!(s.pointer_off && !s.readout.ticks && s.board == Board::shipped_in(vec2(1920.0, 1080.0)));
  };
  let found = keep::read(&places);
  assert_eq!(found.unread, None);
  check(&found.settings);
  let mut k = Keeper::begun(places.clone(), &found, &found.settings);
  assert!(!places.settings.exists() && !places.session.exists(), "a start that is refused has done nothing");
  assert_eq!(k.keep(&found.settings), Ok(true));
  // from here on it is this version's
  assert!(text(&places.settings).contains("[theme]\nglow = 0.5\nhalo = false\n"), "{}", text(&places.settings));
  assert_eq!(text(places.before.as_ref().unwrap()), before);
  check(&keep::read(&places).settings);
  // one that is broken is refused as well, and nothing is written in its place
  for f in [&places.settings, &places.session] {
    std::fs::remove_file(f).unwrap();
  }
  std::fs::write(places.before.as_ref().unwrap(), &before[..before.len() / 2]).unwrap();
  let found = keep::read(&places);
  let mut k = Keeper::begun(places.clone(), &found, &found.settings);
  assert!(k.unread.as_ref().is_some_and(|u| u.file.ends_with("settings.json")), "{:?}", k.unread);
  assert!(k.keep(&everything()).is_err() && !places.settings.exists());
}

// ---- the program as a person starts it, whose files are in a folder of the test's own ------------------

/// The app as the program starts it with these words after its name.
fn started(places: &Places, line: &[&str]) -> App {
  try_start(places, line).unwrap_or_else(|why| panic!("{why}"))
}

/// The same, or why it does not start.
fn try_start(places: &Places, line: &[&str]) -> Result<App, String> {
  common::no_layers();
  let args = Args::parse(Path::new("ghl-ui.exe"), &line.iter().map(|w| w.to_string()).collect::<Vec<_>>())?;
  let start = args.begun(places.clone());
  args.rule_known(&start.0)?;
  Ok(App::new(ghl_ui::app::AppConfig { size: vec2(1920.0, 1080.0), engines: ghl::Config::cpu(), ..args.app(start) }))
}

/// A person's hand has rested on what it did: it is on the disk.
fn rested(a: &mut App) {
  run_for(a, ghl_ui::app::keeping::KEPT_AFTER + 0.05);
  assert!(wait(a, Duration::from_secs(10), |a, _| !a.keeping.writes()).is_some(), "kept");
}

fn act(a: &mut App, action: &'static str) {
  a.apply(Command::act(action));
}

fn said(a: &App) -> String {
  a.said()
}

/// spec: own.resume, own.settings
#[test]
fn a_new_start_has_the_universe_the_view_the_speed_and_the_arrangement_of_the_last() {
  let places = Places::within(&folder("again"));
  let glider = scratch("resumed.rle", GLIDER.as_bytes());
  let mut a = started(&places, &[]);
  assert_eq!((a.doc.name.as_str(), a.asked), ("squares.rle", ghl_ui::app::START), "a first start has the preset");
  a.apply(Command::value("file.open", &glider.display().to_string()));
  wait(&mut a, Duration::from_secs(20), |a, _| a.doc.name == "resumed.rle").expect("open");
  (0..6).for_each(|_| ch(&mut a, ']'));
  a.view = ViewState::centred(100, -50, Scale::Px(7));
  a.view.x.f = 0.25;
  a.send_view();
  a.cursor = Some((101, -49));
  a.overlays.list = vec![On { ov: Ov::Bbox, strength: 0.6 }];
  a.apply(Command::Panel(PanelCmd::Button(PanelId::Readout, "close")));
  a.placed_at((30, 40, 1500, 800, false));
  let view = settle(&mut a).view;
  press(&mut a, Key::Space);
  wait(&mut a, Duration::from_secs(20), |_, f| f.generation > 200).expect("it plays");
  let (seen, board) = (a.view, a.settings.board.clone());
  a.keep_last();
  drop(a);
  let mut b = started(&places, &[]);
  assert_eq!((b.doc.path.as_ref(), b.doc.rule.name()), (Some(&glider), "B3/S23"));
  assert_eq!((b.asked, b.view, b.cursor), (Asked::PerSecond(12), seen, Some((101, -49))));
  assert_eq!((b.settings.board.clone(), b.overlays.list.clone()), (board, vec![On { ov: Ov::Bbox, strength: 0.6 }]));
  assert_eq!((b.settings.here.window, said(&b)), (Some((30, 40, 1500, 800, false)), String::new()));
  // paused at its beginning, and the first frame has it so
  let f = settle(&mut b);
  assert_eq!((b.playing, f.generation, f.view), (false, 0, view));
  assert_eq!(b.settings.board.panel(PanelId::Readout).shown, Shown::Closed, "what was closed is");
}

/// Universes that no file is behind come back as they were made, and a rule that a hand gave with them.
/// spec: own.resume
#[test]
fn a_soup_a_new_universe_and_a_rule_given_by_hand_come_back() {
  let places = Places::within(&folder("made"));
  let cells = |a: &App| a.session.with(|u| (u.bounding_box(), u.population()));
  let mut a = started(&places, &[]);
  let again = |mut a: App| {
    a.keep_last();
    let was = (a.doc.name.clone(), a.doc.rule.name().to_string(), a.view, cells(&a));
    drop(a);
    let b = started(&places, &[]);
    assert_eq!((b.doc.name.clone(), b.doc.rule.name().to_string(), b.view, cells(&b)), was, "{}", said(&b));
    b
  };
  a.apply(Command::value("file.soup", "96 B36/S23 7"));
  assert_eq!(a.doc.name, "soup 96×96, seed 7", "guard: {}", said(&a));
  let mut a = again(a);
  // another rule under the same cells
  a.apply(Command::value("file.rule", "B3/S12345"));
  let mut a = again(a);
  a.apply(Command::value("file.new", "Hutton32"));
  assert_eq!((a.doc.name.as_str(), a.doc.rule.name()), ("untitled", "Hutton32"), "guard: {}", said(&a));
  let mut a = again(a);
  // a soup of the harness's, by the name its logs have for it
  let k = (0..).map_while(ghl_ui::results::case).position(|c| c.soup().is_some_and(|(side, _)| side <= 1024)).expect("a soup among them");
  assert!(a.open_case(k), "{}", said(&a));
  wait(&mut a, Duration::from_secs(20), |a, _| a.doc.start != Start::Empty).expect("open");
  let mut a = again(a);
  // a file under another rule than its own
  a.apply(Command::value("file.open", &scratch("ruled.rle", GLIDER.as_bytes()).display().to_string()));
  wait(&mut a, Duration::from_secs(20), |a, _| a.doc.name == "ruled.rle").expect("open");
  a.apply(Command::value("file.rule", "B36/S23"));
  let mut a = again(a);
  // what was drawn on it is no file's: the next start has the file as it is
  ch(&mut a, 'd');
  a.cursor = Some((40, 40));
  press(&mut a, Key::Enter);
  a.apply(Command::KeyUp(Key::Enter));
  settle(&mut a);
  assert!(a.unsaved().is_some(), "guard: drawn");
  a.keep_last();
  let b = started(&places, &[]);
  assert_eq!((b.doc.name.as_str(), b.doc.rule.name(), cells(&b).1), ("ruled.rle", "B36/S23", 5));
}

/// spec: own.resume
#[test]
fn a_universe_that_is_gone_is_said_so_and_comes_back_with_its_file() {
  let places = Places::within(&folder("gone"));
  let glider = scratch("comes-back.rle", GLIDER.as_bytes());
  let mut a = started(&places, &[&glider.display().to_string()]);
  assert_eq!(a.doc.name, "comes-back.rle");
  a.view = ViewState::centred(3, 4, Scale::Px(20));
  let view = a.view;
  a.keep_last();
  let away = glider.with_extension("away");
  std::fs::rename(&glider, &away).unwrap();
  let mut b = started(&places, &[]);
  assert_eq!(b.doc.name, "squares.rle", "the preset meanwhile");
  assert!(said(&b).starts_with("Not opened: comes-back.rle: "), "{}", said(&b));
  // looked at, moved about, and left: the file may be on a drive that comes back
  ch(&mut b, '1');
  b.keep_last();
  std::fs::rename(&away, &glider).unwrap();
  let mut c = started(&places, &[]);
  assert_eq!((c.doc.name.as_str(), c.view), ("comes-back.rle", view));
  // but what a person went on with is what is open
  std::fs::rename(&glider, &away).unwrap();
  c.keep_last();
  let mut d = started(&places, &[]);
  ch(&mut d, '.');
  settle(&mut d);
  d.keep_last();
  std::fs::rename(&away, &glider).unwrap();
  assert_eq!(started(&places, &[]).doc.name, "squares.rle");
}

/// A large file is read on with the window open: the person's hand is not held, and nothing of the last run is lost where they leave before.
/// spec: own.resume, own.start
#[test]
fn a_file_that_takes_long_is_read_on_in_the_open_window() {
  let places = Places::within(&folder("long"));
  let file = golly("HashLife/Metacell/metapixel-galaxy.mc.gz");
  let mut a = started(&places, &[&file.display().to_string()]);
  assert_eq!(a.doc.path.as_ref(), Some(&file), "{}", said(&a));
  a.view = ViewState::centred(7, 9, Scale::Cells(5));
  let view = a.view;
  a.keep_last();
  let at_once = |line: &[&str]| {
    let args = Args::parse(Path::new("ghl-ui.exe"), &line.iter().map(|w| w.to_string()).collect::<Vec<_>>()).unwrap();
    let start = args.begun(places.clone());
    App::new(ghl_ui::app::AppConfig { size: vec2(1920.0, 1080.0), engines: ghl::Config::cpu(), waits: Some(Duration::ZERO), ..args.app(start) })
  };
  let mut b = at_once(&[]);
  assert!(b.doc.path.is_none() && said(&b).starts_with("Reading metapixel-galaxy.mc.gz"), "guard: {}", said(&b));
  b.keep_last();
  assert_eq!(b.to_keep().here.last, a.to_keep().here.last, "left before it is read, it is still the last");
  wait(&mut b, Duration::from_secs(60), |b, _| b.doc.path.is_some()).expect("read");
  assert_eq!((b.doc.path.as_ref(), b.view, b.playing, said(&b)), (Some(&file), view, false, String::new()));
  // the screensaver over it: it goes on after that
  let mut c = at_once(&[]);
  act(&mut c, "full.saver");
  assert!(c.saver.is_some());
  assert_eq!(c.to_keep().here.last, a.to_keep().here.last);
  wait(&mut c, Duration::from_secs(60), |c, _| c.doc.path.is_some()).expect("its first entry");
  c.apply(Command::Typed(Some(ghl_ui::keys::Press::plain(Key::Escape)), None));
  wait(&mut c, Duration::from_secs(60), |c, _| c.saver.is_none() && c.doc.path.as_ref() == Some(&file)).expect("read on");
  assert_eq!(c.view, view);
  // and played from the command line it plays once it is there
  let mut d = at_once(&["--play", "--speed", "2^4/frame"]);
  assert!(!d.playing);
  wait(&mut d, Duration::from_secs(60), |d, f| d.doc.path.is_some() && f.generation > 0).expect("it plays");
  assert_eq!(d.asked, Asked::Stride(4));
  // another thing asked for meanwhile is what is open then
  let mut e = at_once(&[]);
  e.apply(Command::value("file.soup", "64 B3/S23 1"));
  run_for(&mut e, 2.0);
  assert_eq!((e.doc.name.as_str(), said(&e)), ("soup 64×64, seed 1", String::new()));
}

/// spec: own.settings
#[test]
fn what_a_person_changes_is_kept_once_their_hand_rests() {
  let places = Places::within(&folder("rests"));
  let mut a = started(&places, &[]);
  let theirs = |p: &Places| p.settings.exists().then(|| text(&p.settings));
  rested(&mut a);
  assert_eq!(theirs(&places), None, "nothing of a person's yet, and no file");
  // a panel moved: nothing is written in the middle of it
  press(&mut a, Key::Tab);
  act(&mut a, "panel.move");
  press(&mut a, Key::Right);
  run_for(&mut a, 1.0);
  assert!(theirs(&places).is_none(), "in the middle of a move");
  press(&mut a, Key::Enter);
  rested(&mut a);
  let one = theirs(&places).expect("moved, it is kept");
  assert!(one.contains("[board]") && one.contains("board_as_shipped = 3"), "{one}");
  // nor while the settings' window is open: Cancel has everything as it was
  a.settings_at(ghl_ui::app::pages::Section::Scale);
  a.apply(Command::Setting(ghl_ui::app::SettingCmd::Set(ghl_ui::app::pages::Section::Scale, 0, ghl_ui::app::pages::Value::Bool(false))));
  run_for(&mut a, 1.0);
  assert_eq!(theirs(&places).as_ref(), Some(&one));
  a.apply(Command::Setting(ghl_ui::app::SettingCmd::Close(true)));
  rested(&mut a);
  assert!(theirs(&places).unwrap().contains("[scale]\ngrid = false\n"), "{:?}", theirs(&places));
  // and a hand that only looks about changes the session's file alone
  let (mine, here) = (theirs(&places), text(&places.session));
  a.focus = ghl_ui::app::Focus::Universe;
  ch(&mut a, '=');
  rested(&mut a);
  assert_eq!(theirs(&places), mine);
  assert_ne!(text(&places.session), here, "the view");
}

/// spec: own.settings
#[test]
fn a_file_that_cannot_be_read_is_said_left_as_it_is_and_begun_anew_when_a_person_says_so() {
  let places = Places::within(&folder("wrong"));
  let wrong = "version = 2\n[light]\npaper = 900\n";
  std::fs::write(&places.settings, wrong).unwrap();
  let mut a = started(&places, &[]);
  let line = "Not read: settings.toml: line 3: light.paper is 900, and goes from 80 to 400.";
  assert!(said(&a).starts_with(line), "{}", said(&a));
  assert_eq!(a.settings.light, LightSettings::default());
  act(&mut a, "light.sparks");
  a.message = None;
  rested(&mut a);
  a.keep_last();
  assert_eq!((text(&places.settings).as_str(), a.message.is_none()), (wrong, true), "not written over, and said once");
  // mended by hand, it is read
  std::fs::write(&places.settings, wrong.replace("900", "300")).unwrap();
  a.read_settings_again();
  assert_eq!((a.settings.light.paper, a.settings.light.sparks, a.keeping.fault.is_none()), (Some(300.0), false, true), "{}", said(&a));
  act(&mut a, "light.sparks");
  rested(&mut a);
  assert!(text(&places.settings).contains("sparks = true"));
  // broken while the program runs: said as it comes to be written
  std::fs::write(&places.settings, "version = 2\n[light\n").unwrap();
  act(&mut a, "light.sparks");
  rested(&mut a);
  assert!(said(&a).starts_with("Not read: settings.toml: line 2: not TOML: "), "{}", said(&a));
  assert_eq!(text(&places.settings), "version = 2\n[light\n");
  // begun anew with what is in force, the old one beside it
  a.begin_settings_anew();
  assert!(said(&a).starts_with("Begun anew: the old file is beside it as "), "{}", said(&a));
  assert!(text(&places.settings).contains("[light]\npaper = 300.0\n"), "{}", text(&places.settings));
  let beside: Vec<_> = std::fs::read_dir(places.settings.parent().unwrap()).unwrap().map(|f| f.unwrap().path()).filter(|p| std::fs::read_to_string(p).unwrap() == "version = 2\n[light\n").collect();
  assert_eq!(beside.len(), 1, "{beside:?}");
  // what this machine remembers is no person's work: begun anew by itself, and said
  std::fs::write(&places.session, "version = 2\nwindow = 3\n").unwrap();
  let mut b = started(&places, &[]);
  assert!(said(&b).starts_with("Not read: session.toml: line 2: window is 3, and "), "{}", said(&b));
  assert_eq!(b.doc.name, "squares.rle");
  b.keep_last();
  assert_eq!(said(&started(&places, &[])), "");
}

/// spec: own.start
#[test]
fn what_the_command_line_says_is_in_force_in_the_first_frame_and_is_not_kept() {
  let places = Places::within(&folder("line"));
  let glider = scratch("line.rle", GLIDER.as_bytes()).display().to_string();
  let mut s = Settings::default();
  s.light.fall = 0.5;
  std::fs::write(&places.settings, keep::settings_text(&s, &Roots::here()).unwrap()).unwrap();
  let before = text(&places.settings);
  let mut a = started(&places, &[&glider, "--rule", "B36/S23", "--speed", "2^3/frame", "--fullscreen", "--clean", "--hdr", "off"]);
  assert_eq!((a.doc.name.as_str(), a.doc.rule.name(), a.asked), ("line.rle", "B36/S23", Asked::Stride(3)));
  assert_eq!((a.fullscreen, a.clean, a.settings.light.hdr, a.settings.light.fall), (true, true, false, 0.5));
  let f = settle(&mut a);
  assert_eq!((f.generation, a.session.with(|u| u.population())), (0, 5));
  assert_eq!(a.regions(), [ghl_ui::app::Focus::Universe], "nothing but the universe");
  // the fullscreen key goes back to a window, and the clean view's to the panels
  act(&mut a, "full.toggle");
  act(&mut a, "full.clean");
  assert_eq!((a.fullscreen, a.clean), (false, false));
  rested(&mut a);
  a.keep_last();
  assert_eq!(text(&places.settings), before, "the display is still to be in HDR next time");
  // a setting changed beside it is kept, and that of the command line is not
  act(&mut a, "light.sparks");
  a.keep_last();
  let s = keep::read(&places).settings;
  assert_eq!((s.light.sparks, s.light.hdr), (true, true));
  // played from the first frame on
  let mut b = started(&places, &["--play", "--speed", "max"]);
  assert_eq!((b.playing, b.asked, b.doc.rule.name()), (true, Asked::Max, "B36/S23"), "the last universe, played");
  wait(&mut b, Duration::from_secs(20), |_, f| f.generation > 1000).expect("it plays");
  // the last speed goes on where only a pattern is named, and its view does not
  b.keep_last();
  let c = started(&places, &[&ghl_ui::patterns::counter().display().to_string()]);
  assert_eq!((c.asked, c.playing, c.doc.rule.name()), (Asked::Max, false, "Hutton32b"));
  assert_ne!(c.view, b.view);
}

/// spec: own.start
#[test]
fn a_wrong_word_on_the_command_line_starts_nothing() {
  let places = Places::within(&folder("refused"));
  let counter = ghl_ui::patterns::counter().display().to_string();
  let of = |line: &[&str]| try_start(&places, line).err().unwrap_or_else(|| panic!("{line:?} starts"));
  assert!(of(&["--rule", "nobody's"]).starts_with("--rule: no rule is named nobody's, and no file of that name in "));
  assert!(of(&[&counter, "--speed", "very"]).starts_with("--speed takes 64/s, 2^12/frame or max, and was given \"very\""));
  assert!(!places.settings.exists() && !places.session.exists(), "and nothing is written");
  // a rule the pattern's cells are too many for is found out with them
  let args = Args::parse(Path::new("ghl-ui.exe"), &[counter, "--rule".into(), "B3/S23".into()]).unwrap();
  let start = args.begun(places.clone());
  assert_eq!(args.rule_known(&start.0), Ok(()));
  let (_, wrong) = App::begin(ghl_ui::app::AppConfig { engines: ghl::Config::cpu(), ..args.app(start) });
  let why = ghl_ui::start::unstarted(&wrong.expect("states the rule has not"));
  assert!(why.contains("counter") && why.contains("state"), "{why}");
}

/// spec: own.start
#[test]
fn another_file_of_settings_is_read_and_kept_in_place_of_the_persons() {
  let (mine, other) = (Places::within(&folder("mine")), folder("other").join("bench.toml"));
  let mut a = started(&mine, &["--settings", &other.display().to_string()]);
  act(&mut a, "light.sparks");
  a.keep_last();
  assert!(!mine.settings.exists() && !mine.session.exists());
  assert!(text(&other).contains("[light]\nsparks = true\n") && other.with_file_name("bench.session.toml").exists());
  assert!(started(&mine, &["--settings", &other.display().to_string()]).settings.light.sparks);
  // a screensaver that Windows starts has the person's settings and keeps nothing
  let mut b = started(&Places::at(&other), &["/s"]);
  assert!(b.settings.light.sparks && b.keeping.file.is_none());
  let was = (text(&other), text(&other.with_file_name("bench.session.toml")));
  act(&mut b, "light.sparks");
  rested(&mut b);
  b.keep_last();
  assert_eq!((text(&other), text(&other.with_file_name("bench.session.toml"))), was);
}

/// The drawings of all of this in the specification are made from the program's own scenes (`ui/data/own.json`), in the states its pictures are kept
/// in: the keys, one of them waiting; a key two commands want; the look, its accent's picker open; a rule's colours; the arrangements; the
/// settings' file with a line that cannot be read; and the screensaver's settings as Windows asks for them. `UPDATE_DATA=1` writes them anew; then
/// run `python ui/tools/mock_own.py`.
/// spec: own.look
#[test]
fn the_drawings_are_made_from_the_programs_own_scenes() {
  use crate::{arrangements_page, colours_page, common::e2e::harness, files_page, keys_page, look_page, saver_dialog, settings as page};
  use ghl_ui::{app::settings_window::Part, look};
  use serde_json::{json, Value as J};
  let hex = |c: egui::Color32| format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
  // (a figure as it is written, and no longer than that)
  let fig = |v: f32| json!((v as f64 * 1e3).round() / 1e3);
  let shown = |a: App| {
    let (mut h, _rs) = harness(a);
    h.run_steps(4);
    let s = h.state().app.scene().settings.expect("the settings");
    let waiting = s.waiting.as_ref().map(|w| json!({"after": w.after.map(|g| g.key()), "wrong": w.wrong}));
    let clash = s.clash.as_ref().map(|c| {
      let answers: Vec<&str> = c.answers.iter().map(|a| a.0).collect();
      json!({"i": c.i, "key": c.key, "title": c.title, "has": c.has, "wants": c.wants, "now": c.now, "then": c.then, "answers": answers, "on": c.on})
    });
    let picker = s.picker.as_ref().map(|p| {
      let c = p.now.colour();
      let near = look::nearest(c);
      let taken: Vec<_> = look::meanings().iter().map(|m| json!([m.0, hex(m.1)])).collect();
      json!({
        "i": p.i, "now": hex(c), "shipped": p.shipped.to_string(), "state": p.state, "text": p.text.text(), "over": p.over, "plate": hex(look::PLATE),
        "words": fig(look::contrast(c, look::PLATE)), "near": [near.of, hex(near.colour), fig(near.far)], "least": [fig(look::WORDS), fig(look::APART)], "taken": taken,
      })
    });
    let minis: Vec<_> = s
      .minis
      .iter()
      .map(|m| {
        let panels: Vec<_> = m
          .panels
          .iter()
          .map(|&(id, r, middle)| {
            // (a visual by the lamp whose pictogram it has: the network's is the one of its gates, lit or not)
            let lamp = |v: VisId| hive().lamps.iter().find(|l| VisId::of_item(&l.key) == Some(v)).map(|l| l.key.as_str());
            let vis = if let PanelId::Vis(v) = id { lamp(v) } else { None };
            json!({"icon": id.icon(), "vis": vis, "at": [r.min.x.round(), r.min.y.round(), r.width().round(), r.height().round()], "middle": middle})
          })
          .collect();
        json!({"window": [m.window.x, m.window.y], "panels": panels})
      })
      .collect();
    let mut v = page::told(&h);
    let of = json!({
      "focused": (s.part == Some(Part::Page)).then_some(s.focused), "sort": s.sort.name(), "waiting": waiting, "clash": clash, "picker": picker, "tile": s.tile, "minis": minis,
      "colours": s.colours.iter().take(s.states).map(|c| hex(egui::Color32::from_rgb(c[0], c[1], c[2]))).collect::<Vec<_>>(),
    });
    let J::Object(of) = of else { unreachable!() };
    v.as_object_mut().expect("an object").extend(of);
    v
  };
  let mut asked = keys_page::drawn();
  keys_page::two_want_one(&mut asked);
  let saver = {
    let (mut h, _rs) = harness(saver_dialog::drawn("dialog-scene"));
    h.run_steps(3);
    let d = h.state().app.scene().dialog.expect("the screensaver's settings");
    let p = h.ctx.debug_painter();
    let entries: Vec<_> = d.entries.iter().map(|e| json!({"pattern": e.pattern, "speed": e.speed, "minutes": e.minutes, "wrong": e.wrong})).collect();
    let fields: Vec<_> = d.fields.iter().map(|(i, r)| page::row_told(&p, *i, r)).collect();
    json!({"window": [h.state().app.size.x, h.state().app.size.y], "entries": entries, "at": d.at, "table": d.table, "foot": d.foot, "fields": fields})
  };
  let all = json!({
    "keys": shown(keys_page::drawn()), "clash": shown(asked), "look": shown(look_page::drawn()), "colours": shown(colours_page::drawn()),
    "arrangements": shown(arrangements_page::drawn()), "file": shown(files_page::drawn()), "saver": saver,
  });
  let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/own.json");
  let now = serde_json::to_string_pretty(&all).expect("text") + "\n";
  if std::env::var_os("UPDATE_DATA").is_some() {
    std::fs::write(&path, &now).expect("written");
  }
  let kept = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
  assert!(kept == now, "ui/data/own.json is not what the pages are now: UPDATE_DATA=1, then python ui/tools/mock_own.py");
}

/// Phase 6 ends so: a settings file written under one Windows account is read under another and brings the keys, the arrangements and the look with
/// it. What was the machine's, the window's place and the pattern open last, stays there.
/// spec: own.settings
#[test]
fn a_file_written_under_one_account_brings_the_keys_the_arrangements_and_the_look_to_another() {
  let accounts = folder("two-accounts");
  let of = |name: &str| {
    let home = accounts.join(name);
    let data = home.join("AppData").join("Roaming").join("ghl");
    std::fs::create_dir_all(&data).expect("an account's folders");
    (data.clone(), Places { roots: Roots { home, ..Roots::here() }, ..Places::within(&data) })
  };
  let start = |at: &Places| {
    let args = Args::parse(Path::new("ghl-ui.exe"), &[]).expect("no words");
    let (app, refused) = App::begin(ghl_ui::app::AppConfig { size: vec2(1920.0, 1080.0), engines: ghl::Config::cpu(), ..args.app(args.begun(at.clone())) });
    assert_eq!(refused, None);
    app
  };
  let ((mine, places), (theirs, other)) = (of("one"), of("another"));
  let mut a = start(&places);
  // the keys, by the page of them: "Follow what moves" on another
  a.settings_at(Section::Keys);
  let i = a.keymap.rows.iter().position(|r| r.action == "view.follow").expect("a command");
  a.apply(Command::Setting(SettingCmd::On(Section::Keys, i)));
  press(&mut a, Key::Enter);
  ch(&mut a, 'g');
  press_mods(&mut a, Key::Enter, Mods::CTRL);
  assert_eq!((a.settings_window.is_none(), a.keymap.key("view.follow")), (true, Some("G")));
  // the look, and a folder of patterns in the account's own
  a.settings.theme.accent = Some(ghl_ui::settings::Rgb([0x8F, 0x7B, 0xFF]));
  (a.settings.theme.size, a.settings.dressing.dust) = (1.25, false);
  a.settings.folders.patterns = vec![places.roots.home.join("Patterns")];
  // and an arrangement
  a.apply(Command::Panel(PanelCmd::Open(PanelId::Vis(VisId::Word))));
  a.apply(Command::act("overlay.tiles"));
  assert!(a.keep_arrangement("reading"));
  a.keep_last();
  let kept = a.settings.clone();
  drop(a);
  // the one file, copied
  assert!(mine.join("session.toml").exists(), "guard: this machine's own is beside it");
  std::fs::copy(mine.join("settings.toml"), theirs.join("settings.toml")).expect("copied");
  let mut b = start(&other);
  assert_eq!((&b.settings.keys, &b.settings.theme, &b.settings.dressing, &b.settings.layouts), (&kept.keys, &kept.theme, &kept.dressing, &kept.layouts));
  assert_eq!(b.settings.folders.patterns, vec![other.roots.home.join("Patterns")], "a folder of a person's own is under the other account's");
  // each does there what it did
  b.focus = ghl_ui::app::Focus::Universe;
  ch(&mut b, 'g');
  assert!(b.follow.is_some(), "the key");
  assert_eq!((b.scene().accent, b.size), (Some(egui::Color32::from_rgb(0x8F, 0x7B, 0xFF)), vec2(1920.0, 1080.0) / 1.25), "the look");
  b.apply(Command::act("overlay.none"));
  b.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(VisId::Word), "close")));
  b.apply(Command::value("own.arrange", "reading"));
  assert_eq!(b.settings.board.panel(PanelId::Vis(VisId::Word)).shown, Shown::Open, "the arrangement");
  assert!(b.overlays.list.iter().any(|o| o.ov == Ov::Tiles));
}
