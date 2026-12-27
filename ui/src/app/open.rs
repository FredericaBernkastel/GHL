//! Patterns and rules (ui/spec.html, Patterns and rules): opening a file off the frame, with the
//! universe on screen kept until the new one is whole; the rule changed under the same cells;
//! soups; the recent list; the drawer's library.

use std::path::Path;

use super::{
  save::{Next, ToMake, ToOpen},
  steps::Steps,
  typing::Keyed,
  *,
};
use crate::{
  keys::Mods,
  patterns::{Kind, Under},
};

/// How deep the library's folders are read.
pub(super) const LIBRARY_DEPTH: u32 = 5;

impl App {
  pub(super) fn file_action(&mut self, a: &str) -> bool {
    match a {
      "file.reload" => match self.doc.path.clone() {
        Some(p) => {
          self.start_open(p, true);
          true
        }
        None => {
          self.refuse(Refusal::Unavailable { asked: "Not read again".into(), why: "the pattern came from no file".into(), next: "Open a pattern [file.open]".into() });
          false
        }
      },
      "file.library" => {
        self.open_panel(PanelId::Drawer);
        self.focus = Focus::Panel(PanelId::Drawer);
        self.library.typing = true;
        true
      }
      "file.save" => self.save_action(),
      "file.open" | "file.recent" | "file.rule" | "file.soup" | "file.new" => {
        if let Some(ask) = Self::asks(a) {
          self.ask(a, ask);
        }
        true
      }
      _ => false,
    }
  }

  /// A path named, dropped or picked: a pattern opens, a rule file changes the rule.
  pub(super) fn open_path(&mut self, path: PathBuf) {
    self.chrome_dirty = true;
    match patterns::kind(&path).0 {
      Kind::Rule => {
        self.change_rule(&path.display().to_string());
      }
      Kind::Other => self.refuse(Refusal::NotAPattern { file: patterns::file_name(&path) }),
      _ => self.start_open(path, false),
    }
  }

  /// Read a pattern on a thread of its own; the message row says how far it is.
  pub(super) fn start_open(&mut self, path: PathBuf, keep_view: bool) {
    self.start_open_under(path, None, keep_view, None);
  }

  /// [`App::start_open`] under another rule than the file's own, with what is said once it is open. Edits that no file holds are asked about
  /// first.
  pub(super) fn start_open_under(&mut self, path: PathBuf, under: Option<Under>, keep_view: bool, note: Option<String>) {
    self.once_saved(Next::Open(ToOpen { path, under, keep_view, note }));
  }

  /// A pattern's file read on a thread of its own.
  pub(super) fn read_file(&mut self, ToOpen { path, under, keep_view, note }: ToOpen) {
    if let Some(o) = self.opening.take() {
      o.job.progress.stop();
    }
    let dirs = self.settings.folders.rules.clone();
    let p = path.clone();
    let (other_rule, of) = (under.is_some(), path.clone());
    let job = Job::spawn(&self.visuals.wake, "opening", move |progress| patterns::open_under(&p, under.as_ref(), &dirs, progress));
    self.message = Some(Message::Work { what: format!("Reading {}", patterns::file_name(&path)), done: 0, total: 0 });
    let seen = if keep_view { Seen::Same } else { Seen::Whole };
    self.opening = Some(Opening { job, of, seen, note, other_rule, first: false, play: false });
  }

  /// The open finished: the new universe, or the refusal with the old one still there.
  pub(super) fn poll_open(&mut self) {
    let Some(o) = &mut self.opening else { return };
    let (done, total) = o.job.progress.get();
    let Some(result) = o.job.poll().or_else(|| o.job.lost().then(|| Err(begin::lost(&o.of)))) else {
      if let Some(Message::Work { done: d, total: t, .. }) = &mut self.message {
        if (*d, *t) != (done, total) {
          *d = done;
          *t = total;
          self.chrome_dirty = true;
        }
      }
      return;
    };
    let (seen, note, other_rule, first, play) = (o.seen, o.note.take(), o.other_rule, o.first, o.play);
    self.opening = None;
    self.chrome_dirty = true;
    match result.and_then(|o| self.take_up(&o, other_rule, seen)) {
      Ok(()) => {
        self.message = note.map(|n| Message::Note(About::Opened, n));
        if play {
          self.act("run.play", Arg::None);
        }
      }
      Err(r) => {
        // (a start's: there is no universe from before to stay with)
        if let (true, Ok(o)) = (first, patterns::open(&patterns::preset(), &self.settings.folders.rules, &Default::default())) {
          let _ = self.take_up(&o, false, Seen::Whole);
          self.stands_in = true;
        }
        self.refuse(r);
      }
    }
  }

  /// A pattern read taken up in place of the universe on screen.
  fn take_up(&mut self, opened: &Opened, other_rule: bool, seen: Seen) -> Result<(), Refusal> {
    let u = universe(opened, &self.engines)?;
    let bb = u.bounding_box();
    self.settings.here.opened(opened.path.clone(), opened.rule.name().to_string());
    self.settings.here.last_folder = opened.path.parent().map(Path::to_path_buf);
    let tick = begin::tick_in(&self.settings, &opened.path);
    self.replace(u, Doc { size: bb.map_or((0, 0), |b| (b.w, b.h)), ..Doc::of(opened, tick) });
    self.saving.other_rule = other_rule;
    self.reveal_open();
    self.bbox = Some((bb, self.now));
    self.see(seen, bb);
    Ok(())
  }

  /// The same cells under another rule; states the rule does not have are refused first.
  pub(super) fn change_rule(&mut self, text: &str) -> bool {
    let (rule, rule_at) = match patterns::rule_by(text.trim(), self.doc.path.as_deref().and_then(Path::parent), &self.settings.folders.rules) {
      Ok(r) => r,
      Err(r) => {
        self.refuse(r);
        return false;
      }
    };
    // (its cells as they stand, not as a measurement has run them)
    self.stop_measuring();
    self.land_turn();
    self.pen_up();
    let origin = self.session.status().origin;
    let (saved, corner) = match self.session.try_read(move |u| {
      let mut out = Vec::new();
      (u.save(ghl::Format::Macrocell, &mut out).map(|_| (out, u.generation() != origin)), u.bounding_box().map_or((0, 0), |b| (b.x, b.y)))
    }) {
      Ok(s) => s,
      Err(e) => {
        self.session_stopped(&e.0);
        return false;
      }
    };
    // (edits at the start are the cells there are now; and the box they lie in, for they are put where they were)
    let edited = self.edit.edited;
    let read = |(b, moved): (Vec<u8>, bool)| {
      let t = String::from_utf8(b).map_err(|e| e.to_string())?;
      let m = ghl::Macrocell::parse(&t).map_err(refusal::told)?;
      let at = patterns::root_at(&m, corner);
      // (cells the run has moved from the pattern's own are the run's new beginning)
      Ok::<_, String>((Pattern::Macrocell(m), at, (moved || edited).then(|| Start::Cells(t.into(), at))))
    };
    let (pattern, at, start) = match saved.map_err(refusal::told).and_then(read) {
      Ok(p) => p,
      Err(why) => {
        self.refuse(Refusal::Unavailable { asked: format!("Rule not changed to {}", rule.name()), why, next: "The universe is unchanged".into() });
        return false;
      }
    };
    let needs = patterns::max_state(&pattern) + 1;
    if needs > rule.states() {
      self.refuse(Refusal::States { rule: rule.name().to_string(), has: rule.states(), needs });
      return false;
    }
    let opened = Opened { path: self.doc.path.clone().unwrap_or_else(|| PathBuf::from(&self.doc.name)), pattern, rule: rule.clone(), rule_at: rule_at.clone(), at };
    match universe(&opened, &self.engines) {
      Ok(u) => {
        // (its box as it begins: that of the cells there are now)
        let size = u.bounding_box().map_or((0, 0), |b| (b.w, b.h));
        let doc = Doc { rule, rule_at, size, start: start.unwrap_or_else(|| self.doc.start.clone()), ..self.doc.clone() };
        let unsaved = self.edit.steps.unsaved();
        self.replace(u, doc);
        // (nothing to take back under another rule, and as much in no file as there was)
        self.edit.steps = Steps::after(unsaved);
        self.saving.other_rule = true;
        self.send_view();
        true
      }
      Err(r) => {
        self.refuse(r);
        false
      }
    }
  }

  /// A random soup: the size asked, the rule asked (else this one), the seed asked (else the
  /// next of the app's own), the seed shown.
  pub(super) fn make_soup(&mut self, size: (u32, u32), rule: Option<&str>, seed: Option<u64>) -> bool {
    let rule = match rule {
      Some(r) => match patterns::find_rule(r, None, &self.settings.folders.rules) {
        Ok(r) => r,
        Err(r) => {
          self.refuse(r);
          return false;
        }
      },
      None => (self.doc.rule.clone(), self.doc.rule_at.clone()),
    };
    self.soup_under(size, rule, seed)
  }

  /// [`App::make_soup`] under a rule already read.
  pub(super) fn soup_under(&mut self, size: (u32, u32), rule: (ghl::Rule, RuleAt), seed: Option<u64>) -> bool {
    let seed = seed.unwrap_or_else(|| {
      self.seed = self.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
      self.seed >> 16
    });
    let grid = patterns::soup(size, rule.0.states(), seed);
    self.made(Doc::soup(size, seed, rule), grid)
  }

  /// A universe of cells the app made itself, opened: no file is behind it. Edits that no file holds are asked about first.
  pub(super) fn made(&mut self, doc: Doc, grid: ghl::Grid) -> bool {
    self.once_saved(Next::Make(Box::new(ToMake { doc, pattern: Pattern::Cells(grid), at: (0, 0), note: None })))
  }

  pub(super) fn make(&mut self, ToMake { doc, pattern, at, note }: ToMake) -> bool {
    let opened = Opened { path: doc.path.clone().unwrap_or_else(|| PathBuf::from(&doc.name)), pattern, rule: doc.rule.clone(), rule_at: doc.rule_at.clone(), at };
    match universe(&opened, &self.engines) {
      Ok(u) => {
        // (what was asked for last is what is open, and no file still being read takes its place)
        if let Some(o) = self.opening.take() {
          o.job.progress.stop();
          self.message = None;
        }
        let bb = u.bounding_box();
        self.replace(u, Doc { size: bb.map_or((0, 0), |b| (b.w, b.h)), ..doc });
        self.bbox = Some((bb, self.now));
        if let Some(n) = note {
          self.message = Some(Message::Note(About::Opened, n));
        }
        self.see(Seen::Whole, bb);
        true
      }
      Err(r) => {
        self.refuse(r);
        false
      }
    }
  }

  pub(super) fn open_recent(&mut self, idx: usize) {
    let Some(r) = self.settings.here.recent.get(idx).cloned() else { return };
    if !crate::files::exists(&r.path) {
      self.refuse(Refusal::Gone { file: patterns::file_name(&r.path) });
      return;
    }
    self.open_path(r.path);
  }

  // ---- the library ------------------------------------------------------------------------

  /// Read the library's folders, and then their files' headers, off the frame.
  pub(super) fn scan_library(&mut self) {
    let folders = self.settings.folders.patterns.clone();
    self.scanning = Some(Job::spawn(&self.visuals.wake, "the library", move |_| folders.iter().map(|d| patterns::folder(d, LIBRARY_DEPTH)).collect()));
  }

  pub(super) fn poll_library(&mut self) {
    if let Some(j) = &mut self.scanning {
      if let Some(roots) = j.poll() {
        self.scanning = None;
        let mut paths = Vec::new();
        fn walk(f: &Folder, out: &mut Vec<PathBuf>) {
          out.extend(f.files.iter().map(|e| e.path.clone()));
          for s in &f.folders {
            walk(s, out);
          }
        }
        for r in &roots {
          walk(r, &mut paths);
        }
        self.library.roots = roots;
        self.reveal_open();
        self.heading = Some(Job::spawn(&self.visuals.wake, "the library's headers", move |progress| {
          let n = paths.len() as u64;
          paths
            .into_iter()
            .enumerate()
            .take_while(|_| !progress.stopped())
            .map(|(i, p)| {
              progress.set(i as u64, n);
              let h = patterns::header(&p);
              (p, h)
            })
            .collect()
        }));
        self.chrome_dirty = true;
      }
    }
    if let Some(j) = &mut self.heading {
      if let Some(h) = j.poll() {
        self.heading = None;
        self.library.headers.extend(h);
        self.chrome_dirty = true;
      }
    }
  }

  /// The open pattern's folders opened in the drawer's tree, so that its row, marked, is in it:
  /// once as it opens, and once the library has been read, for the pattern opened at the start. A
  /// folder closed after that stays closed.
  fn reveal_open(&mut self) {
    let Some(path) = self.doc.path.clone() else { return };
    fn holding(f: &Folder, p: &Path, out: &mut Vec<PathBuf>) {
      if p != f.path && p.starts_with(&f.path) {
        out.push(f.path.clone());
        for s in &f.folders {
          holding(s, p, out);
        }
      }
    }
    let mut folders = Vec::new();
    for r in &self.library.roots {
      holding(r, &path, &mut folders);
    }
    for f in folders {
      if !self.settings.here.open_folders.contains(&f) {
        self.settings.here.open_folders.push(f);
      }
    }
  }

  /// Whether the library's folders have been read.
  pub fn library_ready(&self) -> bool {
    self.scanning.is_none()
  }

  /// Whether the files' headers have been read.
  pub fn headers_ready(&self) -> bool {
    self.heading.is_none() && self.scanning.is_none()
  }

  /// The drawer's rows: at its smallest step the open pattern's folder, a row a file; larger,
  /// every folder as a tree, the open ones open. Typing narrows them to the names that hold it.
  pub fn drawer_rows(&self, step: usize) -> Vec<DrawerRow> {
    let filter = self.library.filter.to_lowercase();
    let open_dir = self.doc.path.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf);
    let mut rows = Vec::new();
    fn find<'a>(f: &'a Folder, dir: &Path) -> Option<&'a Folder> {
      if f.path == dir {
        return Some(f);
      }
      f.folders.iter().find_map(|s| find(s, dir))
    }
    if step == 0 && filter.is_empty() {
      if let Some(f) = open_dir.as_ref().and_then(|d| self.library.roots.iter().find_map(|r| find(r, d))) {
        rows.push(DrawerRow { depth: 0, name: f.name.clone(), path: f.path.clone(), folder: true, open: true, count: f.files.len(), size: 0, modified: 0 });
        rows.extend(self.files_sorted(f).into_iter().map(|e| DrawerRow {
          depth: 1,
          name: e.name.clone(),
          path: e.path.clone(),
          folder: false,
          open: false,
          count: 0,
          size: e.size,
          modified: e.modified,
        }));
        return rows;
      }
    }
    fn holds(f: &Folder, q: &str) -> bool {
      f.files.iter().any(|e| e.name.to_lowercase().contains(q)) || f.folders.iter().any(|s| holds(s, q))
    }
    fn walk(app: &App, f: &Folder, depth: usize, q: &str, rows: &mut Vec<DrawerRow>) {
      if !q.is_empty() && !holds(f, q) {
        return;
      }
      let open = !q.is_empty() || app.settings.here.open_folders.contains(&f.path);
      rows.push(DrawerRow { depth, name: f.name.clone(), path: f.path.clone(), folder: true, open, count: f.count(), size: 0, modified: 0 });
      if !open {
        return;
      }
      for s in &f.folders {
        walk(app, s, depth + 1, q, rows);
      }
      for e in app.files_sorted(f) {
        if q.is_empty() || e.name.to_lowercase().contains(q) {
          rows.push(DrawerRow { depth: depth + 1, name: e.name.clone(), path: e.path.clone(), folder: false, open: false, count: 0, size: e.size, modified: e.modified });
        }
      }
    }
    for r in &self.library.roots {
      walk(self, r, 0, &filter, &mut rows);
    }
    rows
  }

  fn files_sorted<'a>(&self, f: &'a Folder) -> Vec<&'a crate::files::Entry> {
    let mut v: Vec<&crate::files::Entry> = f.files.iter().collect();
    match self.library.sort {
      1 => v.sort_by_key(|e| self.library.headers.get(&e.path).and_then(|h| h.rule.clone()).unwrap_or_default()),
      2 => v.sort_by_key(|e| std::cmp::Reverse(e.size)),
      3 => v.sort_by_key(|e| std::cmp::Reverse(e.modified)),
      _ => {}
    }
    v
  }

  /// The step the drawer is drawn at now.
  pub fn drawer_step(&self) -> usize {
    self.layout.panel(PanelId::Drawer).map_or(0, |b| b.step)
  }

  pub(super) fn drawer_cmd(&mut self, d: DrawerCmd) {
    self.chrome_dirty = true;
    match d {
      DrawerCmd::Row(i) => {
        self.library.selected = i;
        self.drawer_enter();
      }
      DrawerCmd::Sort(c) => self.library.sort = c,
      DrawerCmd::Field => {
        self.focus = Focus::Panel(PanelId::Drawer);
        self.library.typing = true;
      }
    }
  }

  /// Enter on the drawer's chosen row: a folder opens or closes, a pattern opens.
  fn drawer_enter(&mut self) {
    let rows = self.drawer_rows(self.drawer_step());
    let Some(r) = rows.get(self.library.selected).cloned() else { return };
    if r.folder {
      if r.open {
        self.settings.here.open_folders.retain(|p| *p != r.path);
      } else {
        self.settings.here.open_folders.push(r.path);
      }
    } else {
      self.library.typing = false;
      self.open_path(r.path);
    }
  }

  /// A key in the drawer's field.
  pub(super) fn drawer_key(&mut self, p: Press) -> bool {
    if p.mods == Mods::NONE && matches!(p.key, Key::Up | Key::Down | Key::Enter) {
      return self.drawer_nav(p);
    }
    match self.edit(p) {
      Keyed::Changed => self.drawer_narrowed(),
      Keyed::Moved => {}
      Keyed::Not => return !self.leaves_a_field(p),
    }
    self.chrome_dirty = true;
    true
  }

  /// Another text in the drawer's field: of the names left the first pattern's is in hand, for Enter to open it; with nothing typed, the first row.
  pub(super) fn drawer_narrowed(&mut self) {
    let first = if self.library.filter.text().trim().is_empty() { None } else { self.drawer_rows(self.drawer_step()).iter().position(|r| !r.folder) };
    self.library.selected = first.unwrap_or(0);
    self.chrome_dirty = true;
  }

  /// A key over the drawer's list: the arrows move through it, Enter acts.
  pub(super) fn drawer_nav(&mut self, p: Press) -> bool {
    if p.mods != Mods::NONE {
      return false;
    }
    let n = self.drawer_rows(self.drawer_step()).len();
    match p.key {
      Key::Up => self.library.selected = self.library.selected.saturating_sub(1),
      Key::Down => self.library.selected = (self.library.selected + 1).min(n.saturating_sub(1)),
      Key::Enter => self.drawer_enter(),
      Key::Right | Key::Left => {
        let rows = self.drawer_rows(self.drawer_step());
        let Some(r) = rows.get(self.library.selected).cloned() else { return true };
        if r.folder && (p.key == Key::Right) != r.open {
          self.drawer_enter();
        }
      }
      _ => return false,
    }
    self.chrome_dirty = true;
    true
  }
}
