//! The pattern saved, and what is asked before its edits are lost (ui/spec.html, Editing): the state on screen kept as saving is asked for, a
//! name proposed and typed or picked in Windows' own dialog, the file written on a thread of its own while the run goes on; a new universe; and
//! the one question the program asks, which has the keys until it is answered.

use std::path::Path;

use ghl::Kept;

use super::{locks::pattern_key, refusal::told, steps::Unsaved, *};
use crate::{
  files,
  keys::Mods,
  patterns::{kind, Kind, Remarks, Under, Writes},
};

/// A pattern whose box has more cells than this is proposed as macrocell: written row by row it is a long file, and a slow one to read.
const LARGEST_RLE: u128 = 1_000_000;
/// The pixels a cell of a new universe has.
const NEW_PX: u32 = 16;

/// What the program asks before it goes on.
#[derive(Clone, Debug)]
pub enum Question {
  /// edits that no file holds, and what would let go of them
  Unsaved(Next),
  /// a file that is there already, where the pattern is to be saved
  Replace(PathBuf),
}

/// What waits for an answer, or for a file to be written: another universe in place of the one on screen, or the end.
#[derive(Clone, Debug)]
pub enum Next {
  Open(ToOpen),
  Make(Box<ToMake>),
  Saver,
  Quit,
}

/// A pattern's file to be opened.
#[derive(Clone, Debug)]
pub struct ToOpen {
  pub path: PathBuf,
  pub under: Option<Under>,
  pub keep_view: bool,
  /// said once it is open
  pub note: Option<String>,
}

/// A universe of cells the app has itself.
#[derive(Clone, Debug)]
pub struct ToMake {
  /// what it is, but for its cells' box
  pub doc: Doc,
  pub pattern: Pattern,
  /// where the pattern's upper left corner goes
  pub at: (i64, i64),
  pub note: Option<String>,
}

/// The pattern on its way to a file.
#[derive(Default)]
pub struct Saving {
  held: Option<Held>,
  /// what goes on once it is saved
  then: Option<Next>,
  writing: Option<Writing>,
  /// Windows' dialog is up, and asks where
  dialog: bool,
  /// the file this pattern was saved to in this sitting: it is written over with nothing asked
  own: Option<PathBuf>,
  /// the rule was changed since the pattern was opened: its file is of another
  pub(super) other_rule: bool,
}

/// The universe as saving it was asked for, and after which of its steps.
#[derive(Clone, Debug)]
struct Held {
  state: Kept,
  mark: u64,
}

/// A file being written.
struct Writing {
  /// none, where it was stopped before anything was written
  job: Job<Result<Option<Saved>, Refusal>>,
  path: PathBuf,
  mark: u64,
  of: Arc<Session>,
}

/// What a file holds, as it was written.
struct Saved {
  generation: u64,
  population: u128,
  size: (u64, u64),
  /// where the rule is found by its name when the file is opened: none, nowhere
  rule_at: Option<RuleAt>,
}

impl Saving {
  /// A file is being written.
  pub fn writes(&self) -> bool {
    self.writing.is_some()
  }
}

/// An answer as its button has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
  pub label: &'static str,
  pub key: &'static str,
  /// the one Enter gives; and one that leaves all as it is
  pub main: bool,
  pub quiet: bool,
}

/// The question as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct QuestionScene {
  pub icon: &'static str,
  pub title: String,
  /// how what comes of it begins, stronger; and the rest of it
  pub bold: String,
  pub words: String,
  pub answers: Vec<Answer>,
}

const UNSAVED: [Answer; 3] = [
  Answer { label: "Save", key: "S", main: true, quiet: false },
  Answer { label: "Discard", key: "D", main: false, quiet: false },
  Answer { label: "Stay", key: "Esc", main: false, quiet: true },
];
const REPLACE: [Answer; 2] = [Answer { label: "Another name", key: "Esc", main: true, quiet: false }, Answer { label: "Replace", key: "R", main: false, quiet: false }];

impl Question {
  pub fn answers(&self) -> &'static [Answer] {
    match self {
      Question::Unsaved(_) => &UNSAVED,
      Question::Replace(_) => &REPLACE,
    }
  }
}

impl Next {
  /// What it does to the pattern on screen, as a sentence begins with it.
  fn words(&self, of: &Doc) -> String {
    match self {
      Next::Open(o) if of.path.as_ref() == Some(&o.path) => "Reading the file again lets go of them.".into(),
      Next::Open(o) => format!("Opening {} lets go of them.", patterns::file_name(&o.path)),
      Next::Make(m) if m.doc.start == Start::Empty => "A new universe lets go of them.".into(),
      Next::Make(m) => format!("Opening {} lets go of them.", m.doc.name),
      Next::Saver => "The screensaver opens patterns of its own and lets go of them.".into(),
      Next::Quit => "Quitting lets go of them.".into(),
    }
  }
}

/// A file's name without what says of which kind it is: "a.rle.gz" is "a".
fn stem(name: &str) -> &str {
  let ends = |t: &str, e: &str| t.len() > e.len() && t.is_char_boundary(t.len() - e.len()) && t[t.len() - e.len()..].eq_ignore_ascii_case(e);
  let cut = |t| [".gz", ".rle", ".mc"].iter().fold(t, |t: &str, e| if ends(t, e) { &t[..t.len() - e.len()] } else { t });
  cut(name)
}

/// The name of a pattern at a generation: "squares at 4096", in place of what one saved before has of it.
fn at_generation(stem: &str, g: u64) -> String {
  let base = stem.rsplit_once(" at ").filter(|(b, n)| !b.is_empty() && !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())).map_or(stem, |t| t.0);
  format!("{base} at {g}")
}

impl App {
  /// The edits that no file holds. (With the engines stopped they are gone, whatever is done.)
  pub fn unsaved(&self) -> Option<Unsaved> {
    self.edit.steps.unsaved().filter(|_| self.stopped.is_none() && self.saver.is_none())
  }

  // ---- the question -------------------------------------------------------------------------------------------------------

  /// `next` done, or asked about first where edits would be lost by it. Whether it is done.
  pub(super) fn once_saved(&mut self, next: Next) -> bool {
    self.land_turn();
    self.pen_up();
    if self.saving.writes() {
      // (the file first: it may hold them all, and nothing ends in the middle of one)
      self.saving.then = Some(next);
      return false;
    }
    if self.unsaved().is_none() {
      return self.go_on(next);
    }
    self.put_question(Question::Unsaved(next));
    false
  }

  fn put_question(&mut self, q: Question) {
    (self.palette, self.hints, self.group) = (None, None, None);
    (self.linking, self.help) = (false, false);
    self.held.clear();
    self.question = Some(q);
    self.requests.push(Request::Front);
    self.chrome_dirty = true;
  }

  fn go_on(&mut self, next: Next) -> bool {
    self.chrome_dirty = true;
    match next {
      Next::Open(o) => {
        self.read_file(o);
        true
      }
      Next::Make(m) => self.make(*m),
      Next::Saver => {
        self.start_saver(false);
        true
      }
      Next::Quit => {
        self.quit = true;
        self.requests.push(Request::Quit);
        true
      }
    }
  }

  /// A key while a question is up: every one is its own, and those that answer nothing do nothing.
  pub(super) fn question_key(&mut self, p: Press) {
    let Some(q) = &self.question else { return };
    if p.repeat || p.mods != Mods::NONE {
      return;
    }
    let i = q.answers().iter().position(|a| match p.key {
      Key::Enter => a.main,
      Key::Escape => a.key == "Esc",
      Key::Char(c) => a.key.eq_ignore_ascii_case(&c.to_string()),
      _ => false,
    });
    if let Some(i) = i {
      self.answer(i);
    }
  }

  /// The question answered, by the rank of the answer among its buttons.
  pub(super) fn answer(&mut self, i: usize) {
    let Some(a) = self.question.as_ref().and_then(|q| q.answers().get(i)).copied() else { return };
    let Some(q) = self.question.take() else { return };
    self.chrome_dirty = true;
    match (q, a.label) {
      (Question::Unsaved(next), "Save") => self.save_and(next),
      (Question::Unsaved(next), "Discard") => {
        self.go_on(next);
      }
      (Question::Replace(path), "Replace") => self.write_to(path),
      (Question::Replace(path), _) => self.ask_name(&path),
      // (stay: as if it had not been asked for)
      _ => {}
    }
  }

  pub(super) fn question_scene(&self) -> Option<QuestionScene> {
    let q = self.question.as_ref()?;
    let answers = q.answers().to_vec();
    Some(match q {
      Question::Unsaved(next) => {
        let last = self.edit.steps.newest().and_then(|s| s.after.generation());
        let last = last.map_or(String::new(), |g| format!("the last at generation {}. ", values::group(g)));
        let (bold, words) = match self.edit.steps.unsaved() {
          Some(Unsaved::TakenBack(n)) => (format!("{} taken back", many(n, "edit")), format!("that the file has. {}", next.words(&self.doc))),
          Some(Unsaved::Edits(n)) => (format!("{}{}", many(n, "edit"), if last.is_empty() { "." } else { "," }), format!("{last}{}", next.words(&self.doc))),
          None => (String::new(), next.words(&self.doc)),
        };
        QuestionScene { icon: "floppy-disk", title: format!("{} has edits not saved", self.doc.name), bold, words, answers }
      }
      Question::Replace(path) => {
        let of = files::stat(path).map_or(String::new(), |e| format!(", {} KB", values::group(e.size.div_ceil(1024))));
        let folder = path.parent().map_or(String::new(), |d| d.display().to_string());
        QuestionScene {
          icon: "floppy-disk",
          title: format!("{} is there already", patterns::file_name(path)),
          bold: format!("In {folder}{of}."),
          words: "Replacing it cannot be taken back.".into(),
          answers,
        }
      }
    })
  }

  // ---- saving -------------------------------------------------------------------------------------------------------------

  /// What there is to save as it is now: kept, and the run goes on.
  fn hold(&mut self) -> Held {
    self.land_turn();
    self.pen_up();
    Held { state: self.session.keep(), mark: self.edit.steps.mark() }
  }

  /// Ctrl+S: the state on screen kept, and its name asked for.
  pub(super) fn save_action(&mut self) -> bool {
    if self.saver.is_some() {
      return false;
    }
    if let Err(why) = self.can("file.save") {
      self.refuse(Refusal::NotDone { tag: "Not saved", what: self.doc.name.clone(), why, next: "Save it once that is done (Ctrl+S)".into() });
      return false;
    }
    let held = self.hold();
    // (the session says at once of which generation it is, but for one in the middle of a long stride)
    self.saving.held = Some(held);
    self.saving.then = None;
    let to = self.proposed();
    self.ask_name(&to);
    true
  }

  /// The palette with a name to change or to take: what of it comes before the file's kind selected, so that letters typed take its place.
  fn ask_name(&mut self, path: &Path) {
    let mut text = Edit::new(path.display().to_string());
    let name = patterns::file_name(path);
    let from = text.text().len() - name.len();
    text.put(from, false);
    text.put(from + stem(&name).len(), true);
    self.palette = Some(Palette { text, ..Palette::value("file.save", Ask::Save, String::new()) });
    self.chrome_dirty = true;
  }

  /// Where the state kept is proposed to be saved: its own file, where it is as the pattern begins; else a file beside that, by the generation.
  fn proposed(&self) -> PathBuf {
    let st = self.session.status();
    let g = self.saving.held.as_ref().and_then(|h| h.state.generation()).unwrap_or(st.generation);
    let begins = g == st.origin;
    if let Some(p) = self.doc.path.as_ref().filter(|_| begins) {
      return p.clone();
    }
    let large = self.bbox.and_then(|b| b.0).is_some_and(|b| b.w as u128 * b.h as u128 > LARGEST_RLE);
    let name = patterns::as_a_file(if self.doc.path.is_some() { stem(&self.doc.name) } else { &self.doc.name });
    let name = if begins { name } else { at_generation(&name, g) };
    self.saving_folder().join(format!("{name}.{}", if large { "mc" } else { "rle" }))
  }

  /// Where a file goes whose folder is not named.
  fn saving_folder(&self) -> PathBuf {
    let own = self.doc.path.as_deref().and_then(Path::parent).map(Path::to_path_buf);
    own.or_else(|| self.settings.last_folder.clone()).filter(|d| files::is_dir(d)).unwrap_or_else(files::home)
  }

  /// The file a name typed stands for: in the folder it names or the pattern's, of the kind it says or the one proposed.
  fn file_meant(&self, text: &str) -> Result<PathBuf, String> {
    let t = text.trim().trim_matches('"');
    let typed = files::expand(t);
    let path = if typed.is_absolute() { typed } else { self.saving_folder().join(typed) };
    let name = match path.file_name() {
      Some(n) if !t.ends_with(['/', '\\']) => n.to_string_lossy().into_owned(),
      _ => return Err("no file is named".into()),
    };
    if let Some(c) = name.chars().find(|&c| "<>:\"|?*".contains(c) || c.is_control()) {
      return Err(format!("a file's name has no {c}"));
    }
    match kind(&path).0 {
      Kind::Rle | Kind::Macrocell => {}
      Kind::Rule => return Err("a name of that ending is a rule's".into()),
      Kind::Other => {
        let ext = match kind(&self.proposed()) {
          (Kind::Macrocell, false) => "mc",
          (Kind::Macrocell, true) => "mc.gz",
          (_, false) => "rle",
          (_, true) => "rle.gz",
        };
        return self.file_meant(&format!("{}.{ext}", path.display()));
      }
    }
    match path.parent() {
      Some(d) if files::is_dir(d) => {}
      d => return Err(format!("there is no folder {}", d.map_or(String::new(), |d| d.display().to_string()))),
    }
    if files::is_dir(&path) {
      return Err("a folder has that name".into());
    }
    Ok(path)
  }

  /// The palette's rows while a name is asked for: the file as it is named, and what is there that begins so.
  pub(super) fn save_rows(&self, text: &str) -> Vec<PaletteRow> {
    let meant = (!text.trim().is_empty() && !text.trim_end().ends_with(['/', '\\'])).then(|| self.file_meant(text));
    let first = meant.as_ref().map(|m| match m {
      Ok(p) => {
        let note = match () {
          _ if !files::exists(p) => "a new file",
          _ if self.saving.own.as_ref() == Some(p) => "written over: it is this pattern's",
          _ => "there already: asked before it is replaced",
        };
        PaletteRow { mono: true, ..PaletteRow::new(patterns::file_name(p)).icon("floppy-disk").gives(p.display().to_string()).note(Some(note.into())) }
      }
      Err(why) => PaletteRow { mono: true, ..PaletteRow::new(text.trim().rsplit(['/', '\\']).next().unwrap_or_default()).icon("floppy-disk").gives(text).if_so(Err(why.clone())) },
    });
    let own = meant.and_then(Result::ok);
    let there = files::complete(text)
      .into_iter()
      .filter(|c| own.as_deref() != Some(files::expand(&c.path).as_path()) && (c.dir || matches!(kind(Path::new(&c.name)).0, Kind::Rle | Kind::Macrocell)));
    let rows = there.take(200).map(|c| {
      let size = (!c.dir).then(|| format!("{} KB", values::group(c.size.div_ceil(1024))));
      PaletteRow { mono: true, ..PaletteRow::new(c.name).icon(if c.dir { "folder" } else { "file" }).gives(c.path).tag(size) }
    });
    first.into_iter().chain(rows).collect()
  }

  /// The name given.
  pub(super) fn save_as(&mut self, text: &str) -> bool {
    match self.file_meant(text) {
      Err(why) => {
        let next = "Press Ctrl+S and give another name";
        self.refuse(Refusal::NotDone { tag: "Not saved", what: patterns::file_name(Path::new(text.trim())), why, next: next.into() });
        self.forget_saving();
        false
      }
      Ok(p) if files::exists(&p) && self.saving.own.as_ref() != Some(&p) => {
        if self.saving.held.is_none() {
          self.saving.held = Some(self.hold());
        }
        self.put_question(Question::Replace(p));
        true
      }
      Ok(p) => {
        self.write_to(p);
        true
      }
    }
  }

  /// Windows' dialog in place of the palette, for the same name.
  pub(super) fn save_dialog(&mut self, text: &str) {
    let to = self.file_meant(text).unwrap_or_else(|_| self.proposed());
    self.palette = None;
    self.saving.dialog = true;
    self.requests.push(Request::SaveDialog(to));
    self.chrome_dirty = true;
  }

  /// The dialog answered. (It asks by itself before a file is replaced, but not for the name this program makes of one with no ending.)
  pub(super) fn dialog_saves(&mut self, path: Option<PathBuf>) {
    let asked = std::mem::take(&mut self.saving.dialog);
    let Some(p) = path else { return self.forget_saving() };
    if !asked {
      let why = "the universe it was asked for is no longer on screen".into();
      self.refuse(Refusal::NotDone { tag: "Not saved", what: patterns::file_name(&p), why, next: "Save the one that is (Ctrl+S)".into() });
      return;
    }
    match self.file_meant(&p.display().to_string()) {
      Ok(q) if q == p => self.write_to(p),
      _ => {
        self.save_as(&p.display().to_string());
      }
    }
  }

  /// "Save", to a question: the pattern's own file where this is the pattern as it begins, else a name is asked for; then `next`.
  fn save_and(&mut self, next: Next) {
    let held = self.hold();
    let begins = held.state.generation().or_else(|| {
      // (in a stride: the answer comes with its end)
      let _ = self.session.try_settle();
      held.state.generation()
    }) == Some(self.session.status().origin);
    self.saving.held = Some(held);
    self.saving.then = Some(next);
    match self.doc.path.clone().filter(|_| begins && !self.saving.other_rule) {
      Some(own) => self.write_to(own),
      None => {
        let to = self.proposed();
        self.ask_name(&to);
      }
    }
  }

  /// The state kept is written to `path`, on a thread of its own.
  fn write_to(&mut self, path: PathBuf) {
    // (one at a time: a name given in Windows' dialog may come while another is written)
    if let Some(w) = &self.saving.writing {
      let why = format!("{} is still being written", patterns::file_name(&w.path));
      self.refuse(Refusal::NotDone { tag: "Not saved", what: patterns::file_name(&path), why, next: "Save it once that is done (Ctrl+S)".into() });
      return self.forget_saving();
    }
    let held = match self.saving.held.take() {
      Some(h) => h,
      None => self.hold(),
    };
    let (s, state, to, dirs) = (self.session.clone(), held.state, path.clone(), self.settings.rule_folders.clone());
    let (rule, from) = (self.rule_in_files(), self.doc.path.clone());
    let name = patterns::file_name(&path);
    let what = name.clone();
    let job = Job::spawn(&self.visuals.wake, "saving", move |p| {
      let no = |why: String, next: &str| Refusal::NotDone { tag: "Not saved", what: what.clone(), why, next: next.into() };
      let u = s.copy_of(&state).map_err(|e| {
        let why = if state.is_gone() { "what there was as saving was asked for took more memory than is kept for it".into() } else { told(e) };
        no(why, "The universe is as it was; save it again (Ctrl+S)")
      })?;
      if u.rule().alternates() && u.generation() % 2 == 1 {
        let why = format!("the generations of {} alternate, and a file begins with an even one: this is generation {}", u.rule().name(), values::group(u.generation()));
        return Err(no(why, "Step one generation (.) and save it again"));
      }
      let remarks = from.and_then(|f| files::read(&f).ok().and_then(|b| patterns::text(b).ok()).map(|t| Remarks::of(&t, kind(&f).0))).unwrap_or_default();
      let bytes = Writes { of: &u, rule: &rule, remarks: &remarks }.bytes(kind(&to)).map_err(|why| no(why, "Give it a name that ends in .mc: macrocell has room for it"))?;
      if p.stopped() {
        return Ok(None);
      }
      files::write(&to, &bytes).map_err(|why| no(why, "What was there is as it was; save it under another name (Ctrl+S)"))?;
      let rule_at = patterns::find_rule(&rule, to.parent(), &dirs).ok().map(|r| r.1);
      Ok(Some(Saved { generation: u.generation(), population: u.population(), size: u.bounding_box().map_or((0, 0), |b| (b.w, b.h)), rule_at }))
    });
    self.message = Some(Message::Work { what: format!("Saving {name}"), done: 0, total: 0 });
    self.saving.writing = Some(Writing { job, path, mark: held.mark, of: self.session.clone() });
    self.chrome_dirty = true;
  }

  /// Another universe is on screen: a name asked for was the old one's, and what is saved under it now would be another pattern. (A file being
  /// written of the old one is written to its end.)
  pub(super) fn name_no_more(&mut self) {
    if self.palette.as_ref().is_some_and(asks_a_name) {
      self.palette = None;
    }
    if matches!(self.question, Some(Question::Replace(_))) {
      self.question = None;
    }
    let Saving { writing, then, .. } = std::mem::take(&mut self.saving);
    self.saving = Saving { then: then.filter(|_| writing.is_some()), writing, ..Default::default() };
  }

  /// Nothing is to be saved any more, and what was to go on after it does not.
  fn forget_saving(&mut self) {
    (self.saving.held, self.saving.then) = (None, None);
  }

  /// Esc, while a file is written: no more of it, where nothing of it is written yet. Whether one was.
  pub(super) fn stop_saving(&mut self) -> bool {
    let Some(w) = &self.saving.writing else { return false };
    w.job.progress.stop();
    true
  }

  /// Done every frame: a file that was written, or was not; and the state kept let go of once nobody asks for its name any more.
  pub(super) fn poll_save(&mut self) {
    // (a thread that ended with no answer wrote nothing it could vouch for)
    let ended = |job: &mut Job<Result<Option<Saved>, Refusal>>, path: &Path| {
      let gone = || Refusal::NotDone {
        tag: "Not saved",
        what: patterns::file_name(path),
        why: "writing it ended with a fault of the program".into(),
        next: "Save it again (Ctrl+S)".into(),
      };
      job.poll().or_else(|| job.lost().then(|| Err(gone())))
    };
    if let Some(r) = self.saving.writing.as_mut().and_then(|w| ended(&mut w.job, &w.path)) {
      if let Some(w) = self.saving.writing.take() {
        self.chrome_dirty = true;
        match r {
          Ok(Some(s)) => self.saved(&w, &s),
          Ok(None) => {
            self.forget_saving();
            self.message = Some(Message::Note(About::Stopped, "Saving stopped; no file was written.".into()));
          }
          Err(r) => {
            self.forget_saving();
            self.refuse(r);
          }
        }
      }
      return;
    }
    let asked = self.palette.as_ref().is_some_and(asks_a_name) || self.saving.dialog || self.saving.writes() || matches!(self.question, Some(Question::Replace(_)));
    if self.saving.held.is_some() && !asked {
      self.forget_saving();
    }
  }

  /// A file written: the pattern is that file's from here on.
  fn saved(&mut self, w: &Writing, s: &Saved) {
    let name = patterns::file_name(&w.path);
    let live = if s.population == 1 { "1 live cell".to_string() } else { format!("{} live cells", values::group(s.population)) };
    let mut said = format!("{name}, generation {}: {live} in {}.", values::group(s.generation), edit::size_words(s.size.0, s.size.1));
    let same = Arc::ptr_eq(&w.of, &self.session);
    if same && s.rule_at.as_ref() != Some(&self.doc.rule_at) {
      let rule = self.doc.rule.name();
      match &s.rule_at {
        None => said += &format!(" Its rule, {rule}, is found in no folder of rules: opened there it needs the rule's file beside it."),
        Some(RuleAt::File(f)) => said += &format!(" Opened again it has the rule of {}.", f.display()),
        Some(RuleAt::Named(n)) => said += &format!(" Opened again it has the rule {n} the program knows by that name."),
      }
    }
    if same {
      let was = pattern_key(&self.doc);
      let begins = s.generation == self.session.status().origin;
      self.edit.steps.saved(w.mark);
      (self.doc.path, self.doc.name, self.doc.soup) = (Some(w.path.clone()), name, None);
      if begins {
        self.doc.start = Start::File(w.path.clone());
        self.edit.landed.clear();
      }
      self.saving.own = Some(w.path.clone());
      self.saving.other_rule = false;
      // (what is kept of a pattern goes with it to its new file: its clock, its views, what the padlocks are of)
      let key = pattern_key(&self.doc);
      if key != was {
        let mut notes = self.settings.notes(&key).or_else(|| self.settings.notes(&was)).cloned().unwrap_or_default();
        notes.tick = notes.tick.or(self.doc.tick);
        if notes != Default::default() {
          *self.settings.notes_mut(&key) = notes;
        }
        if self.settings.locks_of.as_ref() == Some(&was) {
          self.settings.locks_of = Some(key);
        }
      }
      self.settings.opened(w.path.clone(), self.doc.rule.name().to_string());
      self.settings.last_folder = w.path.parent().map(Path::to_path_buf);
    }
    if self.settings.drawer.folders.iter().any(|d| w.path.starts_with(d)) {
      self.scan_library();
    }
    self.message = Some(Message::Note(About::Saved, said));
    // (what waited for it: asked about once more, where edits came since)
    if let Some(n) = self.saving.then.take() {
      self.once_saved(n);
    }
  }

  // ---- a new universe -----------------------------------------------------------------------------------------------------

  /// The rules a new universe can have: the running one first.
  pub(super) fn new_rows(&self, text: &str) -> Vec<PaletteRow> {
    let runs = self.rule_name_now();
    let mut rows = self.rules_named(text);
    let i = rows.iter().position(|r| r.value.as_deref() == Some(&runs));
    let mut first = match i {
      Some(i) => rows.remove(i),
      None if palette::score(text, &runs).is_some() => PaletteRow { mono: true, ..PaletteRow::new(&runs).icon("file-code").gives(&runs) },
      None => return rows,
    };
    first.note = Some("the rule that runs now".into());
    rows.insert(0, first);
    rows
  }

  /// The running rule as it was asked for by name, or as its file is named.
  fn rule_name_now(&self) -> String {
    match &self.doc.rule_at {
      RuleAt::Named(n) => n.clone(),
      RuleAt::File(_) => self.rule_in_files(),
    }
  }

  /// The running rule as a pattern names it, in a file or on the clipboard: by its own name, or by that of the file it is found in, here and by
  /// Golly.
  pub(super) fn rule_in_files(&self) -> String {
    let own = self.doc.rule.name();
    match &self.doc.rule_at {
      RuleAt::Named(_) => own.to_string(),
      RuleAt::File(f) => f.file_stem().map_or(own.to_string(), |n| n.to_string_lossy().into_owned()),
    }
  }

  /// No live cell, generation 0, under the rule named, or the running one.
  pub(super) fn new_universe(&mut self, text: &str) -> bool {
    let t = text.trim();
    let (rule, rule_at) = if t.is_empty() || t == self.rule_name_now() {
      (self.doc.rule.clone(), self.doc.rule_at.clone())
    } else {
      let as_path = files::expand(t);
      let found =
        if kind(&as_path).0 == Kind::Rule { patterns::rule_file(&as_path).map(|r| (r, RuleAt::File(as_path))) } else { patterns::find_rule(t, None, &self.settings.rule_folders) };
      match found {
        Ok(r) => r,
        Err(r) => {
          self.refuse(r);
          return false;
        }
      }
    };
    let doc = Doc { path: None, name: "untitled".into(), rule, rule_at, size: (0, 0), tick: None, soup: None, start: Start::Empty };
    self.once_saved(Next::Make(Box::new(ToMake { doc, pattern: Pattern::Cells(patterns::nothing()), at: (0, 0), note: None })))
  }

  /// The view of a universe with nothing in it: the cells about the origin, large enough to be drawn.
  pub(super) fn view_of_nothing(&mut self) {
    self.view = ViewState::centred(0, 0, Scale::Px(NEW_PX));
    self.moved_by_hand();
  }

  // ---- the start ----------------------------------------------------------------------------------------------------------

  /// The states edits led to, looked at in their turn: one of the generation a rewind goes to is what it goes to.
  pub(super) fn poll_start(&mut self) {
    let origin = self.session.status().origin;
    while let Some(k) = self.edit.landed.front() {
      let Some(g) = k.generation() else {
        if k.is_gone() {
          self.edit.landed.pop_front();
          continue;
        }
        break;
      };
      if let Some(k) = self.edit.landed.pop_front().filter(|_| g == origin) {
        self.doc.start = Start::Edited(Edited { of: Arc::downgrade(&self.session), state: k });
      }
    }
  }
}

/// Whether the palette asks what a pattern is to be saved as.
fn asks_a_name(p: &Palette) -> bool {
  matches!(p.mode, palette::Mode::Value { ask: Ask::Save, .. })
}

/// So many of a thing.
fn many(n: usize, of: &str) -> String {
  format!("{} {of}{}", values::group(n as u64), if n == 1 { "" } else { "s" })
}

/// The cells a pattern begins with as a hand changed them, with the session that has them.
#[derive(Clone, Debug)]
pub struct Edited {
  of: std::sync::Weak<Session>,
  state: Kept,
}

impl PartialEq for Edited {
  /// (each is of another edit)
  fn eq(&self, _: &Edited) -> bool {
    false
  }
}

impl Edited {
  /// The cells, as macrocell. (Off the frames' thread: the state may have to be brought from the GPU.)
  pub fn pattern(&self) -> Result<Pattern, String> {
    let s = self.of.upgrade().ok_or("the universe it was of is closed")?;
    let u = s.copy_of(&self.state).map_err(|e| if self.state.is_gone() { "the cells it began with took more memory than is kept for them".into() } else { told(e) })?;
    let mut out = Vec::new();
    u.save(ghl::Format::Macrocell, &mut out).map_err(told)?;
    let text = String::from_utf8(out).map_err(|e| e.to_string())?;
    ghl::Macrocell::parse(&text).map(Pattern::Macrocell).map_err(told)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_pattern_saved_at_a_generation_is_named_by_it_once() {
    assert_eq!((stem("a.rle"), stem("a.b.MC"), stem("a.rle.gz"), stem("a.mc.gz"), stem("soup 5×5, seed 1"), stem(".rle")), ("a", "a.b", "a", "a", "soup 5×5, seed 1", ".rle"));
    assert_eq!(at_generation("squares", 4096), "squares at 4096");
    assert_eq!(at_generation("squares at 4096", 8192), "squares at 8192");
    assert_eq!(at_generation("look at me", 1), "look at me at 1");
    assert_eq!(at_generation(" at 4", 1), " at 4 at 1");
  }

  /// spec: edit.unsaved
  #[test]
  fn every_answer_has_a_key_of_its_own_and_enter_gives_the_one_that_loses_nothing() {
    for (of, main) in [(&UNSAVED[..], "Save"), (&REPLACE[..], "Another name")] {
      let mains: Vec<&str> = of.iter().filter(|a| a.main).map(|a| a.label).collect();
      assert_eq!(mains, [main]);
      assert_eq!(of.iter().filter(|a| a.key == "Esc").count(), 1);
      for (i, a) in of.iter().enumerate() {
        assert!(of[..i].iter().all(|b| b.key != a.key && b.label != a.label));
      }
    }
    assert_eq!((many(1, "edit"), many(4, "edit"), many(1200, "edit")), ("1 edit".into(), "4 edits".into(), "1,200 edits".into()));
  }
}
