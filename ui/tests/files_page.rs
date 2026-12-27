//! The page of the files and folders (`own.settings`): the settings' file, what stands in the way of it, and where patterns and rules are looked for.

use std::path::{Path, PathBuf};

use egui::vec2;
use ghl_ui::{
  app::{
    files_page::{Of, PATTERNS, RULES},
    pages::{Field, Section, Setting, Value},
    App, AppConfig, Command, Request, SettingCmd,
  },
  files,
  keep::{self, Keeper, Places},
  keys::Key,
  patterns::Folder,
  settings::Settings,
};

use crate::common::{self, e2e::*, press, scratch, type_text};

const PAGE: Section = Section::Files;

/// A folder of the test's own.
fn folder(name: &str) -> PathBuf {
  let f = scratch("files-page", b"").with_file_name(name);
  let _ = std::fs::remove_dir_all(&f);
  std::fs::create_dir_all(&f).expect("a scratch folder");
  f
}

/// The program started with its files in `at`.
fn started(at: &Path) -> App {
  let places = Places::within(at);
  let found = keep::read(&places);
  let keeper = Keeper::begun(places, &found, &found.settings);
  let size = vec2(1920.0, 1080.0);
  let settings = Settings { folders: Default::default(), ..common::apart(size) };
  App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size, engines: ghl::Config::cpu(), settings, keep: Some(keeper), ..Default::default() })
}

fn row(a: &App, name: &str) -> (usize, Setting) {
  a.page(PAGE).into_iter().enumerate().find(|(_, s)| s.name == name).unwrap_or_else(|| panic!("{name}: {:?}", a.page(PAGE).iter().map(|s| s.name.clone()).collect::<Vec<_>>()))
}

fn set(a: &mut App, name: &str, v: Value) {
  let i = row(a, name).0;
  a.apply(Command::Setting(SettingCmd::Set(PAGE, i, v)));
}

/// The names under a head of the page.
fn under(a: &App, group: &str) -> Vec<String> {
  a.page(PAGE).into_iter().filter(|s| s.group == group).map(|s| s.name).collect()
}

/// Till every folder the page names was looked into.
fn looked(a: &mut App) {
  let t0 = std::time::Instant::now();
  a.tick(a.now + 0.02);
  while !a.folders_ready() {
    assert!(t0.elapsed().as_secs() < 20, "the folders are looked into");
    std::thread::sleep(std::time::Duration::from_millis(5));
    a.tick(a.now + 0.02);
  }
}

/// Whether, once the folders were read again, the drawer's list has these files and has not those.
fn listed(a: &mut App, has: &[&str], not: &[&str]) -> bool {
  fn walk(f: &Folder, out: &mut Vec<PathBuf>) {
    out.extend(f.files.iter().map(|e| e.path.clone()));
    f.folders.iter().for_each(|f| walk(f, out));
  }
  let t0 = std::time::Instant::now();
  while t0.elapsed().as_secs() < 30 {
    a.tick(a.now + 0.02);
    let mut all = Vec::new();
    a.library.roots.iter().for_each(|f| walk(f, &mut all));
    let there = |n: &&str| all.iter().any(|p| p.ends_with(n));
    if has.iter().all(there) && !not.iter().any(there) {
      return true;
    }
    std::thread::sleep(std::time::Duration::from_millis(5));
  }
  false
}

/// spec: own.settings
#[test]
fn the_page_says_where_the_settings_are_and_shows_reads_and_begins_their_file() {
  let at = folder("the-file");
  let mut a = started(&at);
  a.settings_at(PAGE);
  let file = Places::within(&at).settings;
  let Field::Words(w) = row(&a, "The file").1.field else { panic!() };
  assert_eq!(w, files::shown(&file));
  // none is there yet: its folder is shown, and nothing is wrong
  set(&mut a, "Its folder", Value::Press);
  assert_eq!(a.requests.pop(), Some(Request::Show(at.clone())));
  assert!(row(&a, "Begin a new one").1.enabled.is_err(), "there is nothing to begin");
  a.set(Section::Look, 2, Value::Num(1.5));
  a.apply(Command::Setting(SettingCmd::Close(true)));
  a.keep_last();
  a.settings_at(PAGE);
  set(&mut a, "Its folder", Value::Press);
  assert_eq!(a.requests.pop(), Some(Request::Show(file.clone())), "the file itself");
  // changed by hand, or another's put in its place: read, it is in force
  let text = std::fs::read_to_string(&file).unwrap();
  assert!(text.contains("glow = 1.5"), "{text}");
  let text = text.replace("glow = 1.5", "glow = 2.0\nglew = 1");
  let line = 1 + text.lines().position(|l| l == "glew = 1").unwrap();
  std::fs::write(&file, text).unwrap();
  set(&mut a, "Read it again", Value::Press);
  assert_eq!(a.settings.theme.glow, 2.0, "{}", a.said());
  assert_eq!(row(&a, "1 line of it is no setting's").1.about, format!("theme.glew (line {line}). It stays as it is."));
  assert!(a.said().ends_with("1 line of it is no setting's."), "{}", a.said());
  // one that cannot be read: said on the page with the line, nothing changed, and a new one can be begun
  std::fs::write(&file, "version = 2\n[theme]\nglow = \"much\"\n").unwrap();
  set(&mut a, "Read it again", Value::Press);
  assert_eq!(a.settings.theme.glow, 2.0);
  let not = row(&a, "Not read, line 3").1;
  assert!(not.warns && not.about.ends_with("the file stays as it is."), "{}", not.about);
  a.message = None;
  set(&mut a, "Begin a new one", Value::Press);
  assert!(a.said().contains("Begun anew"), "{}", a.said());
  assert!(std::fs::read_to_string(&file).unwrap().contains("glow = 2.0"));
  assert_eq!(std::fs::read_dir(&at).unwrap().filter(|f| std::fs::read_to_string(f.as_ref().unwrap().path()).unwrap().contains("much")).count(), 1, "the old one is beside it");
  assert!(a.page(PAGE).iter().all(|s| !s.warns));
}

/// spec: own.settings
#[test]
fn a_run_that_keeps_nothing_says_so() {
  let mut a = common::app();
  a.settings_at(PAGE);
  assert_eq!(row(&a, "The file").1.field, Field::Words("none".into()));
  for name in ["Its folder", "Read it again", "Begin a new one"] {
    assert_eq!(row(&a, name).1.enabled, Err("this run keeps none".to_string()), "{name}");
  }
}

/// spec: own.settings
#[test]
fn folders_of_patterns_and_rules_are_added_changed_and_taken_out() {
  let at = folder("the-folders");
  let (one, two) = (at.join("one"), at.join("two"));
  for d in [&one, &two] {
    std::fs::create_dir_all(d.join("in it")).unwrap();
  }
  std::fs::write(one.join("a.rle"), "x = 1, y = 1, rule = B3/S23\no!\n").unwrap();
  std::fs::write(one.join("in it").join("b.rle"), "x = 1, y = 1, rule = B3/S23\no!\n").unwrap();
  std::fs::write(two.join("c.rle"), "x = 1, y = 1, rule = B3/S23\no!\n").unwrap();
  std::fs::write(two.join("Ours.rule"), "@RULE Ours\n@TABLE\nn_states:2\nneighborhood:vonNeumann\nsymmetries:rotate4\n0,1,0,0,0,1\n").unwrap();
  let mut a = started(&at);
  let shipped = a.settings.folders.clone();
  a.settings_at(PAGE);
  let n = shipped.patterns.len();
  // typed, by the keys alone
  let i = row(&a, "Another folder of patterns").0;
  a.apply(Command::Setting(SettingCmd::On(PAGE, i)));
  press(&mut a, Key::Enter);
  type_text(&mut a, &one.display().to_string());
  press(&mut a, Key::Enter);
  assert_eq!(a.settings.folders.patterns.last(), Some(&one));
  assert_eq!(under(&a, PATTERNS).len(), n + 3, "{:?}", under(&a, PATTERNS));
  looked(&mut a);
  let name = format!("Patterns, folder {}", n + 1);
  assert_eq!(row(&a, &name).1.about, "2 patterns; emptied, it is taken out");
  // its patterns are in the drawer's list, as those of every other folder
  assert!(listed(&mut a, &["b.rle"], &[]));
  // another in its place; one that is not there is said to be none, and stays as it was typed: its disk may be away
  set(&mut a, &name, Value::Text(two.display().to_string()));
  looked(&mut a);
  assert_eq!(row(&a, &name).1.about, "1 pattern; emptied, it is taken out");
  assert!(listed(&mut a, &["c.rle"], &["b.rle"]));
  set(&mut a, &name, Value::Text(at.join("three").display().to_string()));
  looked(&mut a);
  let s = a.scene().settings.unwrap();
  let r = s.page.groups.iter().flat_map(|g| &g.rows).find(|r| r.1.setting.name == name).unwrap();
  assert_eq!(r.1.wrong.as_deref(), Some("there is no such folder"));
  // emptied it is taken out; and the list is put back in one go
  set(&mut a, &name, Value::Text(String::new()));
  assert_eq!(a.settings.folders, shipped);
  for _ in 0..n {
    set(&mut a, "Patterns, folder 1", Value::Text(String::new()));
  }
  assert!(a.settings.folders.patterns.is_empty());
  assert!(row(&a, "Another folder of patterns").1.shipped.is_some());
  set(&mut a, "Another folder of patterns", Value::Shipped);
  assert_eq!(a.settings.folders, shipped);
  // of rules, chosen in Windows' dialog: asked for, and there when it answers; its rules can be opened
  set(&mut a, "Choose a folder of rules", Value::Press);
  assert_eq!(a.requests.pop(), Some(Request::FolderDialog(Of::Rules)));
  a.apply(Command::Folder(Of::Rules, None));
  assert_eq!(a.settings.folders, shipped, "nothing was chosen");
  a.apply(Command::Folder(Of::Rules, Some(two.clone())));
  a.apply(Command::Folder(Of::Rules, Some(two.clone())));
  assert_eq!(a.settings.folders.rules.iter().filter(|d| **d == two).count(), 1, "once");
  looked(&mut a);
  let k = a.settings.folders.rules.len();
  assert_eq!(row(&a, &format!("Rules, folder {k}")).1.about, "1 rule; emptied, it is taken out");
  assert!(under(&a, RULES).len() == k + 2);
  assert!(ghl_ui::patterns::rule_by("Ours", None, &a.settings.folders.rules).is_ok(), "and is found by its name");
  // Cancel: the folders are those of before
  a.apply(Command::Setting(SettingCmd::Close(false)));
  assert_eq!(a.settings.folders, shipped);
}

/// With no pointer at all: looked for by the name it shows, and pressed.
/// spec: own.settings
#[test]
fn a_folder_is_asked_for_by_the_keys_alone() {
  let mut a = started(&folder("by-the-keys"));
  a.apply(Command::act("own.window"));
  a.apply(Command::act("own.find"));
  type_text(&mut a, "choose one");
  press(&mut a, Key::Enter);
  press(&mut a, Key::Tab);
  press(&mut a, Key::Tab);
  assert_eq!(a.scene().settings.map(|s| (s.section, a.page(PAGE)[s.focused].name.clone())), Some((PAGE, "Choose a folder of rules".into())));
  press(&mut a, Key::Enter);
  assert_eq!(a.requests.pop(), Some(Request::FolderDialog(Of::Rules)));
}

/// The page as it is drawn: a line of the settings' file that cannot be read. (Its paths are any person's: none of this machine's.)
pub fn drawn() -> App {
  let mut a = common::app_sized(1440.0, 1060.0);
  a.keeping.file = Some(files::expand("~/AppData/Roaming/GHL/settings.toml"));
  a.keeping.fault = Some(keep::Unread { file: a.keeping.file.clone().unwrap(), line: Some(14), why: "light.paper: \"bright\" is no number".into() });
  let [mine, collection, rules] = ["~/Patterns", "~/Golly/Patterns", "~/Golly/Rules"].map(files::expand);
  a.settings.folders.patterns = vec![mine.clone(), collection.clone()];
  a.settings.folders.rules = vec![rules.clone()];
  a.settings_at(PAGE);
  a.folders_found([((Of::Patterns, mine), Some(18)), ((Of::Patterns, collection), Some(247)), ((Of::Rules, rules), Some(75))]);
  a
}

/// spec: own.settings
#[test]
fn the_page_of_the_files_as_drawn() {
  let (mut h, rs) = harness(drawn());
  h.run_steps(4);
  snapshot(&mut h, &rs, "files_drawn");
}
