//! The page of the files and the folders (ui/spec.html, Making it one's own; `own.settings`): the one text a person carries to another machine, what
//! stands in the way of it, and where patterns and rules are looked for.

use std::{
  collections::HashMap,
  path::{Path, PathBuf},
};

use super::{
  pages::{Field, Section, Setting, Value},
  values::group,
  App, Refusal, Request,
};
use crate::{
  files, patterns,
  settings::{Folders, Settings},
  work::Job,
};

/// Its groups, as the tree has them.
pub const THE_FILE: &str = "The settings' file";
pub const PATTERNS: &str = "Folders of patterns";
pub const RULES: &str = "Folders of rules";

/// What a line of the page is, by what is done with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
  Said,
  Show,
  Again,
  Anew,
  Folder(Of, usize),
  /// one more, typed; and chosen in Windows' own dialog
  More(Of),
  Choose(Of),
}

/// What a folder is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Of {
  Patterns,
  Rules,
}

impl Of {
  fn list(self, f: &Folders) -> &Vec<PathBuf> {
    match self {
      Of::Patterns => &f.patterns,
      Of::Rules => &f.rules,
    }
  }
  fn list_mut(self, f: &mut Folders) -> &mut Vec<PathBuf> {
    match self {
      Of::Patterns => &mut f.patterns,
      Of::Rules => &mut f.rules,
    }
  }
  fn group(self) -> &'static str {
    match self {
      Of::Patterns => PATTERNS,
      Of::Rules => RULES,
    }
  }
  fn words(self, n: usize) -> String {
    let (one, many) = match self {
      Of::Patterns => ("pattern", "patterns"),
      Of::Rules => ("rule", "rules"),
    };
    format!("{} {}", group(n as u64), if n == 1 { one } else { many })
  }
}

/// What was found in the folders the page names: each is looked into once while the page is shown, on a thread of its own, for one may be on
/// another machine, and that one away.
#[derive(Default)]
pub(super) struct Seen {
  /// how many patterns or rules are in it; `None` where there is no such folder
  of: HashMap<(Of, PathBuf), Option<usize>>,
  looking: Option<Job<Found>>,
}
type Found = Vec<((Of, PathBuf), Option<usize>)>;

impl App {
  pub(super) fn files_page(&self, st: &Settings) -> Vec<Setting> {
    self.file_lines(st).into_iter().map(|l| l.1).collect()
  }

  /// The page's lines, each with what it is.
  fn file_lines(&self, st: &Settings) -> Vec<(Line, Setting)> {
    let k = &self.keeping;
    let mut v: Vec<(Line, Setting)> = Vec::new();
    let mut put = |l: Line, s: Setting, g: &'static str| v.push((l, s.in_group(g)));
    if let Some(u) = &k.fault {
      let name = match u.line {
        Some(n) => format!("Not read, line {n}"),
        None if u.file.file_name() == k.file.as_deref().and_then(Path::file_name) => "Not written".into(),
        None => format!("{}, not written", patterns::file_name(&u.file)),
      };
      let then = if u.line.is_some() { "The settings are as shipped until it can be; the file stays as it is." } else { "What you change is of this run alone until it can be." };
      put(Line::Said, Setting::new(name, format!("{}. {then}", u.why), Field::Note).icon("triangle-exclamation-point").warns(), THE_FILE);
    }
    if !k.strangers.is_empty() {
      let n = k.strangers.len();
      let first: Vec<String> = k.strangers.iter().take(3).map(|(line, name)| format!("{name} (line {line})")).collect();
      let more = if n > 3 { format!(" and {} more", n - 3) } else { String::new() };
      let name = if n == 1 { "1 line of it is no setting's".into() } else { format!("{n} lines of it are no setting's") };
      let stays = if n == 1 { "It stays as it is." } else { "They stay as they are." };
      put(Line::Said, Setting::new(name, format!("{}{more}. {stays}", first.join(", ")), Field::Note).icon("file"), THE_FILE);
    }
    let file = k.file.as_ref();
    let none = file.is_none().then_some("this run keeps none");
    let named = file.map_or_else(|| "none".to_string(), |f| files::shown(f));
    put(Line::Said, Setting::new("The file", "Every setting, as text: copied to another machine it brings the keys, the arrangements and the look", Field::Words(named)), THE_FILE);
    put(Line::Show, Setting::new("Its folder", "In Windows' Explorer", Field::Button).press("Show it").unless(none), THE_FILE);
    put(Line::Again, Setting::new("Read it again", "After it was changed or copied there", Field::Button).press("Read it").unless(none), THE_FILE);
    let reads = k.fault.as_ref().is_none_or(|u| u.line.is_none()).then_some("the one there is can be read");
    put(Line::Anew, Setting::new("Begin a new one", "The one that cannot be read is kept beside it", Field::Button).press("Begin").unless(none.or(reads)), THE_FILE);
    for of in [Of::Patterns, Of::Rules] {
      let list = of.list(&st.folders);
      for (i, d) in list.iter().enumerate() {
        let holds = match self.folders_seen.of.get(&(of, d.clone())) {
          Some(Some(n)) => format!("{}; emptied, it is taken out", of.words(*n)),
          _ => "Emptied, it is taken out".into(),
        };
        // (its place in the list says which is looked in first)
        let name = format!("{}, folder {}", if of == Of::Patterns { "Patterns" } else { "Rules" }, i + 1);
        put(Line::Folder(of, i), Setting::new(name, holds, Field::Text(files::from_home(d))).short(super::pages::numbered("Folder", i + 1)), of.group());
      }
      let more = Setting::new(format!("Another folder of {}", if of == Of::Patterns { "patterns" } else { "rules" }), "Looked in after those before it, with the folders in it", Field::Text(String::new()));
      let more = more.short("Another folder").where_empty("a path");
      // (one way back for the list, whatever was done to it)
      let shipped = of.list(&self.shipped.folders);
      let n = shipped.len();
      let back = (list != shipped).then(|| if n == 1 { "1 folder".to_string() } else { format!("{n} folders") });
      put(Line::More(of), more.changed_from(back), of.group());
      let choose = Setting::new(format!("Choose a folder of {}", if of == Of::Patterns { "patterns" } else { "rules" }), "In Windows' own dialog", Field::Button);
      put(Line::Choose(of), choose.short("Choose one").press("Choose"), of.group());
    }
    v
  }

  pub(super) fn set_files_page(&mut self, i: usize, v: Value) {
    let Some(&(line, _)) = self.file_lines(&self.settings).get(i) else { return };
    match (line, v) {
      (Line::Show, Value::Press) => {
        if let Some(f) = self.keeping.file.clone() {
          match f.parent() {
            _ if files::exists(&f) => self.requests.push(Request::Show(f)),
            Some(d) if files::exists(d) => self.requests.push(Request::Show(d.to_path_buf())),
            _ => self.refuse(Refusal::NotDone { tag: "Not shown", what: patterns::file_name(&f), why: "there is none yet".into(), next: "It is written with the first setting you change".into() }),
          }
        }
      }
      (Line::Again, Value::Press) => self.read_settings_again(),
      (Line::Anew, Value::Press) => self.begin_settings_anew(),
      (Line::Folder(of, k), Value::Text(t)) => self.folders_given(of, |l| match files::expand(&t) {
        _ if t.trim().is_empty() => drop(l.remove(k)),
        to => l[k] = to,
      }),
      (Line::More(of), Value::Text(t)) if !t.trim().is_empty() => self.folders_given(of, |l| l.push(files::expand(&t))),
      (Line::Choose(of), Value::Press) => self.requests.push(Request::FolderDialog(of)),
      _ => {}
    }
  }

  /// The list the `i`th line of the page is of, as the program ships it.
  pub(super) fn folders_as_shipped(&mut self, i: usize) {
    if let Some(&(Line::More(of), _)) = self.file_lines(&self.settings).get(i) {
      let shipped = of.list(&self.shipped.folders).clone();
      self.folders_given(of, |l| *l = shipped);
    }
  }

  /// A folder chosen in Windows' dialog: one more of the list, where it is not in it.
  pub(super) fn folder_chosen(&mut self, of: Of, folder: PathBuf) {
    self.folders_given(of, |l| {
      if !l.contains(&folder) {
        l.push(folder);
      }
    });
  }

  fn folders_given(&mut self, of: Of, change: impl FnOnce(&mut Vec<PathBuf>)) {
    let was = self.settings.folders.clone();
    change(of.list_mut(&mut self.settings.folders));
    self.folders_changed(&was);
  }

  /// The folders are others than `was`: what is listed from them is read anew.
  pub(super) fn folders_changed(&mut self, was: &Folders) {
    if self.settings.folders.patterns != was.patterns {
      self.scan_library();
    }
    if self.settings.folders.rules != was.rules {
      self.relist_rules();
    }
    self.chrome_dirty = true;
  }

  /// Why a folder is none to look in: it was looked for, and is not there.
  pub(super) fn folder_wrong(&self, text: &str) -> Option<String> {
    let at = files::expand(text);
    let gone = |of: Of| self.folders_seen.of.get(&(of, at.clone())) == Some(&None);
    (!text.trim().is_empty() && (gone(Of::Patterns) || gone(Of::Rules))).then(|| "there is no such folder".to_string())
  }

  fn folders_unseen(&self) -> Vec<(Of, PathBuf)> {
    if self.settings_section() != Some(Section::Files) {
      return Vec::new();
    }
    let f = &self.settings.folders;
    let all = [Of::Patterns, Of::Rules].into_iter().flat_map(|of| of.list(f).iter().map(move |d| (of, d.clone())));
    all.filter(|d| !self.folders_seen.of.contains_key(d)).collect()
  }

  /// Each tick: the folders the page names are looked into, and what was found is known.
  pub(super) fn poll_folders(&mut self) {
    if let Some(found) = self.folders_seen.looking.as_mut().and_then(Job::poll) {
      self.folders_seen.looking = None;
      self.folders_found(found);
    }
    if self.settings_window.is_none() {
      // (looked for anew when the window is opened again)
      self.folders_seen.of.clear();
    } else if self.folders_seen.looking.is_none() {
      let new = self.folders_unseen();
      if !new.is_empty() {
        let look = |(of, d): (Of, PathBuf)| {
          let n = files::is_dir(&d).then(|| match of {
            Of::Patterns => patterns::folder(&d, super::open::LIBRARY_DEPTH).count(),
            Of::Rules => crate::rules::in_folder(&d).len(),
          });
          ((of, d), n)
        };
        self.folders_seen.looking = Some(Job::spawn(&self.visuals.wake, "the folders", move |_| new.into_iter().map(look).collect()));
      }
    }
  }

  /// What is in folders: how many patterns or rules, `None` where there is no such folder. The page says it, and does not look into them again.
  pub fn folders_found(&mut self, found: impl IntoIterator<Item = ((Of, PathBuf), Option<usize>)>) {
    self.folders_seen.of.extend(found);
    self.chrome_dirty = true;
  }

  /// Whether every folder the page names was looked into (for the tests, which wait for it).
  pub fn folders_ready(&self) -> bool {
    self.folders_seen.looking.is_none() && self.folders_unseen().is_empty()
  }
}
