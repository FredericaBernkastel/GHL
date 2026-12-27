//! The Rules window (ui/spec.html, The Rules window; `rules.*`): a panel over the universe, with every rule the
//! library holds in a list and the one chosen read in full beside it. It reads: choosing a rule changes nothing
//! on screen. What it reads is read on threads of its own, the newest choice first, so the universe plays on
//! beneath it and the list moves as fast as its keys are pressed: a rule's text is there at once, what the
//! engine makes of it a moment later, its circuit and the proof of that after it.

use std::{
  collections::{HashMap, HashSet},
  sync::Mutex,
};

use super::{typing::Keyed, *};
use crate::{
  compose::circuit::{self, Laid, Picture},
  keys::Mods,
  rules::{self, Form, Read, Written},
  vis::NetInfo,
  work::{Aside, Wake},
};

/// How long a rule is chosen before it is read whole, and before its circuit is held to its LUT (seconds): the
/// arrow held passes over rules whose LUTs take a second each to make.
const READ_AFTER: f64 = 0.12;
const PROVE_AFTER: f64 = 0.4;
const _: () = assert!(READ_AFTER < super::rest::ATTENTION && PROVE_AFTER < super::rest::ATTENTION);
/// The size of the soup the page's button makes, a side.
const SOUP: u32 = 512;

/// What the window was asked.
#[derive(Clone, Debug, PartialEq)]
pub enum RulesCmd {
  /// a row of the list clicked: a rule chosen, a folder shut or opened
  Row(usize),
  /// the words typed taken away
  Clear,
  /// the text scrolled to a line
  Line(usize),
  /// how many lines of the text there is room for, and how large the circuit is drawn, in pixels
  Room(usize, (u32, u32)),
  /// a random soup under the rule chosen
  Soup,
}

/// A row of the list as it is shown.
#[derive(Clone, Debug, PartialEq)]
pub enum RuleRow {
  Folder {
    title: String,
    count: usize,
    open: bool,
  },
  /// a rule: what stands at its right (`None`: not read yet), whether it is the one chosen, and the one that runs
  Rule {
    name: String,
    at: RuleAt,
    form: Option<Form>,
    chosen: bool,
    running: bool,
  },
}

/// The proof of a circuit: held to the rule's LUT on every neighbourhood.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proof {
  /// being worked out
  Running,
  /// there is no LUT to hold it to
  NoLut,
  /// the neighbourhoods, and on how many the two differ
  Done(u64, u64),
}

/// The page of the rule chosen, as far as it is read.
#[derive(Clone, Default)]
pub struct Page {
  pub at: Option<RuleAt>,
  /// its name in the list, and its folder's
  pub name: String,
  pub place: String,
  pub written: Option<Arc<Written>>,
  pub read: Option<Arc<Read>>,
  /// what could not be read of it, and why
  pub failed: Option<String>,
  pub laid: Option<Arc<Laid>>,
  pub picture: Option<Arc<Picture>>,
  pub proof: Option<Proof>,
}

impl Page {
  /// Its circuit's network and its gates by kind, once it is read, where it has one.
  pub fn circuit(&self) -> Option<&(Arc<NetInfo>, [usize; 4])> {
    self.read.as_ref()?.circuit.as_ref()
  }

  /// What stands at its rule's right in the list, as soon as that is known: its circuit's gates or, where it has none,
  /// the form its text is written in, which another thread reads and may bring later.
  fn form(&self) -> Option<Form> {
    if self.failed.is_some() {
      return Some(Form::Unread);
    }
    match &self.read.as_ref()?.circuit {
      Some((net, _)) => Some(Form::Gates(net.gates.len() as u32)),
      None => self.written.as_ref().map(|t| t.form()),
    }
  }
}

fn same<T>(a: &Option<Arc<T>>, b: &Option<Arc<T>>) -> bool {
  match (a, b) {
    (Some(a), Some(b)) => Arc::ptr_eq(a, b),
    (None, None) => true,
    _ => false,
  }
}

/// (what is read is shared, and never changed: the same page is the same reads)
impl PartialEq for Page {
  fn eq(&self, o: &Page) -> bool {
    self.at == o.at
      && self.name == o.name
      && self.place == o.place
      && self.failed == o.failed
      && self.proof == o.proof
      && same(&self.written, &o.written)
      && same(&self.read, &o.read)
      && same(&self.laid, &o.laid)
      && same(&self.picture, &o.picture)
  }
}

impl std::fmt::Debug for Page {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "Page({:?}, read {}, pictured {}, proof {:?}, failed {:?})", self.at, self.read.is_some(), self.picture.is_some(), self.proof, self.failed)
  }
}

/// The window as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct RulesScene {
  /// whether the list has been read, and its rows as the words typed leave them
  pub ready: bool,
  pub rows: Vec<RuleRow>,
  /// the rules left of them all, and the words typed
  pub left: usize,
  pub filter: Edit,
  /// every rule, in how many places; how many have been read, and have a circuit
  pub total: (usize, usize),
  pub read: (usize, usize),
  pub page: Page,
  /// the first line of the text shown
  pub line: usize,
  /// the room there was said to be: the lines of the text, the circuit's pixels
  pub room: (usize, (u32, u32)),
}

/// A step of reading a rule: the engine's rule, then its circuit laid out, then that as a picture.
enum Work {
  Read(RuleAt),
  Lay(RuleAt, Arc<NetInfo>),
  Draw(RuleAt, Arc<NetInfo>, Arc<Laid>, (u32, u32), f32),
}
enum Done {
  Read(RuleAt, Result<Arc<Read>, String>),
  Laid(RuleAt, Arc<Laid>),
  Drawn(RuleAt, Arc<Picture>),
}

/// A thread the window reads on, and the result of its that was taken last.
struct Reader<J, R> {
  aside: Aside<J, R>,
  taken: Option<Arc<R>>,
}

impl<J: Send + 'static, R: Send + Sync + 'static> Reader<J, R> {
  fn new(name: &str, wake: Wake, work: impl Fn(J) -> R + Send + 'static) -> Reader<J, R> {
    Reader { aside: Aside::new(name, wake, move |j, _| work(j)), taken: None }
  }
  /// The newest result, once.
  fn take(&mut self) -> Option<Arc<R>> {
    let r = self.aside.latest()?;
    if self.taken.as_ref().is_some_and(|t| Arc::ptr_eq(t, &r)) {
      return None;
    }
    self.taken = Some(r.clone());
    Some(r)
  }
}

/// The threads the window reads on while it is on the board.
struct Readers {
  texts: Reader<RuleAt, (RuleAt, Result<Arc<Written>, String>)>,
  works: Reader<Work, Done>,
  proofs: Reader<(RuleAt, Arc<Read>), (RuleAt, Proof)>,
}

impl Readers {
  fn new(wake: Wake) -> Readers {
    Readers {
      texts: Reader::new("the Rules window: a rule's text", wake.clone(), |at: RuleAt| {
        let w = rules::text(&at).map(Arc::new);
        (at, w)
      }),
      works: Reader::new("the Rules window: a rule read", wake.clone(), |w| match w {
        Work::Read(at) => {
          let r = rules::read(&at).map(Arc::new);
          Done::Read(at, r)
        }
        Work::Lay(at, net) => Done::Laid(at, Arc::new(circuit::lay(&net))),
        Work::Draw(at, net, laid, size, ppp) => Done::Drawn(at, Arc::new(circuit::picture(&net, &laid, size, ppp))),
      }),
      proofs: Reader::new("the Rules window: a circuit held to its rule", wake, |(at, read): (RuleAt, Arc<Read>)| {
        let p = rules::proven(&read.rule).map_or(Proof::NoLut, |(of, off)| Proof::Done(of, off));
        (at, p)
      }),
    }
  }
}

/// What is read of the list's rules for what stands at their right, one after another.
struct Forming {
  job: Job<()>,
  out: Arc<Mutex<Vec<(RuleAt, Form)>>>,
}

/// What of a page has been asked for: its text, the rule read whole, the proof of its circuit.
#[derive(Clone, Copy, Default)]
struct Asked {
  text: bool,
  whole: bool,
  proof: bool,
}

/// The Rules window: the list, the words typed, the rule chosen and its page.
#[derive(Default)]
pub struct RulesWindow {
  folders: Vec<rules::Folder>,
  listing: Option<Job<Vec<rules::Folder>>>,
  forms: HashMap<RuleAt, Form>,
  forming: Option<Forming>,
  pub filter: Edit,
  /// the folders shut
  shut: HashSet<String>,
  pub page: Page,
  /// when the rule was chosen, and what of it has been asked for
  since: f64,
  asked: Asked,
  line: usize,
  room: usize,
  /// the pixels the circuit is drawn on, and those it was last asked for
  net: (u32, u32),
  drawing: Option<(u32, u32)>,
  readers: Option<Readers>,
}

impl App {
  /// Whether the Rules window is on screen, in the main window or in one of its own.
  fn rules_shown(&self) -> bool {
    self.settings.board.panel(PanelId::Rules).shown != Shown::Closed
  }

  /// Whether letters go to its field: it has the focus, and nothing is over it that takes them.
  pub(super) fn rules_typing(&self) -> bool {
    let id = PanelId::Rules;
    self.focus == Focus::Panel(id) && self.on_view(id).is_some() && !self.hidden(id)
  }

  /// File, then Rules…: the window over the universe, with the rule that runs chosen. Open already, it comes in
  /// front as it is.
  pub(super) fn open_rules(&mut self) -> bool {
    self.bring_back(PanelId::Rules);
    let was = self.rules_shown();
    // (where it has not been put by hand, it stands in the middle of this window, as its drawing has it)
    let p = self.settings.board.panel_mut(PanelId::Rules);
    let shipped = PanelId::Rules.shipped();
    if !was && p.place == shipped {
      p.place = crate::board::Place::centred(vec2(shipped.w, shipped.h), self.size);
    }
    self.open_panel(PanelId::Rules);
    self.focus_on(PanelId::Rules);
    if !was {
      self.rules.filter.clear();
      self.choose_rule(self.doc.rule_at.clone());
    }
    true
  }

  /// The window closed: what it read is let go of, but for what stands beside the rules in its list.
  pub(super) fn leave_rules(&mut self) {
    if self.rules.readers.take().is_none() {
      return;
    }
    if let Some(f) = self.rules.forming.take() {
      f.job.progress.stop();
      if let Ok(mut v) = f.out.lock() {
        self.rules.forms.extend(v.drain(..));
      }
    }
    self.rules.listing = None;
    self.rules.folders.clear();
    self.rules.page = Page::default();
    self.rules.filter.clear();
  }

  /// The library's rules, read from where they are looked for now.
  fn list_rules(&mut self) {
    let (dirs, running) = (self.settings.folders.rules.clone(), self.doc.rule_at.clone());
    self.rules.listing = Some(Job::spawn(&self.visuals.wake, "the library's rules", move |_| rules::library(&dirs, &running)));
  }

  /// The folders of rules are others: the window's list, where it is on the board, is read again.
  pub(super) fn relist_rules(&mut self) {
    if self.rules.readers.is_some() {
      self.list_rules();
    }
  }

  /// Each frame: the list and the rule chosen, as far as they are read. The list is read each time the window
  /// comes on the board; what is read of its rules stays for as long as the program runs.
  pub(super) fn poll_rules(&mut self) {
    if !self.rules_shown() {
      self.leave_rules();
      return;
    }
    if self.rules.readers.is_none() {
      self.rules.readers = Some(Readers::new(self.visuals.wake.clone()));
      self.list_rules();
      if self.rules.page.at.is_none() {
        // (a board kept with the window open)
        self.choose_rule(self.doc.rule_at.clone());
      }
    }
    let mut changed = false;
    if let Some(folders) = self.rules.listing.as_mut().and_then(|j| j.poll()) {
      self.rules.listing = None;
      self.rules.folders = folders;
      self.name_page();
      self.form_rules();
      changed = true;
    }
    if let Some(f) = &self.rules.forming {
      let new: Vec<(RuleAt, Form)> = f.out.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default();
      changed |= !new.is_empty();
      self.rules.forms.extend(new);
    }
    if let Some(f) = &mut self.rules.forming {
      if f.job.poll().is_some() || f.job.lost() {
        self.rules.forming = None;
        changed = true;
      }
    }
    changed |= self.read_page();
    self.chrome_dirty |= changed;
  }

  /// What stands at the rules' right, read one after another, those not known yet.
  fn form_rules(&mut self) {
    let todo: Vec<RuleAt> = self.rules.folders.iter().flat_map(|f| &f.rules).map(|r| r.at.clone()).filter(|at| !self.rules.forms.contains_key(at)).collect();
    if todo.is_empty() {
      return;
    }
    let out = Arc::new(Mutex::new(Vec::new()));
    let o = out.clone();
    let wake = self.visuals.wake.clone();
    let job = Job::spawn(&self.visuals.wake, "what the library's rules are", move |p| {
      for at in todo {
        if p.stopped() {
          return;
        }
        let f = rules::form(&at);
        if let Ok(mut v) = o.lock() {
          v.push((at, f));
        }
        if let Some(w) = wake.get() {
          w();
        }
      }
    });
    self.rules.forming = Some(Forming { job, out });
  }

  /// The page of the rule chosen: what came of it taken, and what comes next of it asked for.
  fn read_page(&mut self) -> bool {
    let now = self.now;
    let w = &mut self.rules;
    let (Some(r), Some(at)) = (&mut w.readers, w.page.at.clone()) else { return false };
    let mut changed = false;
    // (one of a rule no longer chosen is passed over)
    if let Some(t) = r.texts.take().filter(|t| t.0 == at) {
      match &t.1 {
        Ok(x) => w.page.written = Some(x.clone()),
        Err(why) => w.page.failed = Some(why.clone()),
      }
      changed = true;
    }
    if let Some(d) = r.works.take() {
      match &*d {
        Done::Read(a, x) if *a == at => {
          match x {
            Ok(x) => {
              if let Some((net, _)) = &x.circuit {
                r.works.aside.give(Work::Lay(at.clone(), net.clone()));
              }
              w.page.read = Some(x.clone());
            }
            Err(why) => w.page.failed = Some(why.clone()),
          }
          changed = true;
        }
        Done::Laid(a, x) if *a == at => {
          w.page.laid = Some(x.clone());
          changed = true;
        }
        Done::Drawn(a, x) if *a == at => {
          w.page.picture = Some(x.clone());
          w.drawing = None;
          changed = true;
        }
        _ => {}
      }
    }
    if let Some(p) = r.proofs.take().filter(|p| p.0 == at) {
      w.page.proof = Some(p.1);
      changed = true;
    }
    if let (true, Some(f)) = (changed, w.page.form()) {
      w.forms.insert(at.clone(), f);
    }
    // what comes next: its text at once, the rest once it has been chosen for a moment
    if !w.asked.text {
      w.asked.text = true;
      r.texts.aside.give(at.clone());
    }
    if !w.asked.whole && now - w.since >= READ_AFTER && w.page.failed.is_none() {
      w.asked.whole = true;
      r.works.aside.give(Work::Read(at.clone()));
    }
    if let (false, true, Some(read)) = (w.asked.proof, now - w.since >= PROVE_AFTER, &w.page.read) {
      w.asked.proof = true;
      if read.circuit.is_some() {
        w.page.proof = Some(Proof::Running);
        r.proofs.aside.give((at.clone(), read.clone()));
        changed = true;
      }
    }
    if let (Some(laid), Some((net, _))) = (&w.page.laid, w.page.read.as_ref().and_then(|x| x.circuit.as_ref())) {
      let has = w.page.picture.as_ref().is_some_and(|p| (p.size.0 as u32, p.size.1 as u32) == w.net);
      if w.net.0 > 0 && w.net.1 > 0 && !has && w.drawing != Some(w.net) {
        w.drawing = Some(w.net);
        r.works.aside.give(Work::Draw(at, net.clone(), laid.clone(), w.net, self.scale));
      }
    }
    changed
  }

  /// A rule chosen in the list: its page from its text's first line.
  fn choose_rule(&mut self, at: RuleAt) {
    if self.rules.page.at.as_ref() == Some(&at) {
      return;
    }
    self.rules.page = Page { at: Some(at), ..Default::default() };
    self.rules.since = self.now;
    self.rules.asked = Asked::default();
    self.rules.drawing = None;
    self.rules.line = 0;
    self.name_page();
    self.chrome_dirty = true;
  }

  /// The page's name and its folder's, as the list has them; till the list is read, the running rule's.
  fn name_page(&mut self) {
    let Some(at) = self.rules.page.at.clone() else { return };
    let found = self.rules.folders.iter().find_map(|f| f.rules.iter().find(|r| r.at == at).map(|r| (r.name.clone(), f.title.clone())));
    (self.rules.page.name, self.rules.page.place) = found.unwrap_or_else(|| {
      let name = match &at {
        RuleAt::Named(n) => n.clone(),
        RuleAt::File(p) => p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
      };
      (name, String::new())
    });
  }

  /// The list as the words typed leave it: a folder with none left is not in it, and while there are words every
  /// folder is open.
  pub fn rule_rows(&self) -> Vec<RuleRow> {
    let w = &self.rules;
    let q = w.filter.trim().to_lowercase();
    let mut out = Vec::new();
    for f in &w.folders {
      let left: Vec<&rules::Row> = f.rules.iter().filter(|r| r.name.to_lowercase().contains(&q)).collect();
      if left.is_empty() {
        continue;
      }
      let open = !q.is_empty() || !w.shut.contains(&f.title);
      out.push(RuleRow::Folder { title: f.title.clone(), count: left.len(), open });
      if open {
        out.extend(left.into_iter().map(|r| RuleRow::Rule {
          name: r.name.clone(),
          at: r.at.clone(),
          form: w.forms.get(&r.at).copied(),
          chosen: w.page.at.as_ref() == Some(&r.at),
          running: self.doc.rule_at == r.at,
        }));
      }
    }
    out
  }

  /// The words typed changed: where the rule chosen is not left, the first that is left is chosen.
  fn narrow_rules(&mut self) {
    self.chrome_dirty = true;
    let rows = self.rule_rows();
    if rows.iter().any(|r| matches!(r, RuleRow::Rule { chosen: true, .. })) {
      return;
    }
    if let Some(RuleRow::Rule { at, .. }) = rows.iter().find(|r| matches!(r, RuleRow::Rule { .. })) {
      self.choose_rule(at.clone());
    }
  }

  /// The rule `by` rules on in what is left of the list, to its ends and no further; from one in a folder that is
  /// shut, the nearest on that way.
  fn step_rule(&mut self, by: isize) {
    let seen: HashSet<RuleAt> = self.rule_rows().into_iter().filter_map(|r| if let RuleRow::Rule { at, .. } = r { Some(at) } else { None }).collect();
    let all: Vec<&RuleAt> = self.rules.folders.iter().flat_map(|f| &f.rules).map(|r| &r.at).collect();
    let left: Vec<usize> = (0..all.len()).filter(|&i| seen.contains(all[i])).collect();
    let Some(last) = left.len().checked_sub(1) else { return };
    let from = all.iter().position(|at| self.rules.page.at.as_ref() == Some(at)).unwrap_or(0);
    let to = match left.binary_search(&from) {
      Ok(k) => k.saturating_add_signed(by),
      Err(k) => k.saturating_add_signed(if by > 0 { by - 1 } else { by }),
    };
    let at = all[left[to.min(last)]].clone();
    self.choose_rule(at);
  }

  /// The folder the rule chosen is in, shut or opened.
  fn fold_rules(&mut self, shut: bool) {
    let at = &self.rules.page.at;
    let Some(title) = self.rules.folders.iter().find(|f| f.rules.iter().any(|r| at.as_ref() == Some(&r.at))).map(|f| f.title.clone()) else { return };
    if shut {
      self.rules.shut.insert(title);
    } else {
      self.rules.shut.remove(&title);
    }
    self.chrome_dirty = true;
  }

  /// The text's first line shown, no further than shows its last.
  fn rule_line(&mut self, line: usize) {
    let lines = self.rules.page.written.as_ref().map_or(0, |w| w.lines.len());
    let line = line.min(lines.saturating_sub(self.rules.room.max(1)));
    if line != self.rules.line {
      self.rules.line = line;
      self.chrome_dirty = true;
    }
  }

  pub(super) fn rules_cmd(&mut self, c: RulesCmd) {
    self.chrome_dirty = true;
    match c {
      RulesCmd::Row(i) => match self.rule_rows().get(i).cloned() {
        Some(RuleRow::Folder { title, .. }) => {
          if !self.rules.shut.remove(&title) {
            self.rules.shut.insert(title);
          }
        }
        Some(RuleRow::Rule { at, .. }) => self.choose_rule(at),
        None => {}
      },
      RulesCmd::Clear => {
        self.rules.filter.clear();
        self.focus = Focus::Panel(PanelId::Rules);
      }
      RulesCmd::Line(l) => self.rule_line(l),
      RulesCmd::Room(room, net) => {
        self.rules.room = room;
        self.rules.net = net;
        self.rule_line(self.rules.line);
      }
      RulesCmd::Soup => {
        let Some(read) = self.rules.page.read.clone() else { return };
        let at = self.rules.page.at.clone().expect("a page read is of a rule");
        self.soup_under((SOUP, SOUP), (read.rule.clone(), at), None);
      }
    }
  }

  pub(super) fn rules_text(&mut self, t: &str) {
    self.rules.filter.insert(t);
    self.narrow_rules();
  }

  /// A key while the window has the focus: Up and Down go through the rules left, Home and End to the first and the
  /// last, Left and Right shut and open the folder the one chosen is in; Page Up and Page Down turn the text;
  /// Ctrl+Enter makes a soup under it; Tab goes on to the next panel; every other plain key is a letter of the
  /// field's.
  pub(super) fn rules_key(&mut self, p: Press) -> bool {
    if p.key == Key::Enter && p.mods == Mods::CTRL {
      self.rules_cmd(RulesCmd::Soup);
      return true;
    }
    // (with words in the field, Left and Right are its caret's: every folder is open then)
    let field = p.mods != Mods::NONE || matches!(p.key, Key::Backspace | Key::Delete) || !self.rules.filter.is_empty() && matches!(p.key, Key::Left | Key::Right);
    if field && !matches!(p.key, Key::Tab) {
      match self.edit(p) {
        Keyed::Changed => self.narrow_rules(),
        Keyed::Moved => {}
        Keyed::Not => return !self.leaves_a_field(p),
      }
      return true;
    }
    if self.leaves_a_field(p) {
      return false;
    }
    let page = self.rules.room.saturating_sub(2).max(1);
    match p.key {
      Key::Up => self.step_rule(-1),
      Key::Down => self.step_rule(1),
      Key::Home => self.step_rule(isize::MIN / 2),
      Key::End => self.step_rule(isize::MAX / 2),
      Key::Left => self.fold_rules(true),
      Key::Right => self.fold_rules(false),
      Key::PageUp => self.rule_line(self.rules.line.saturating_sub(page)),
      Key::PageDown => self.rule_line(self.rules.line + page),
      Key::Tab => self.cycle_focus(p.mods == Mods::NONE),
      _ => {}
    }
    true
  }

  /// Esc in the window: the words typed go. Whether there were any; with none, and nothing else that shows that key, the window goes
  /// ([`App::escape`]).
  pub(super) fn rules_escape(&mut self) -> bool {
    let typed = self.rules_typing() && !self.rules.filter.is_empty();
    if typed {
      self.rules.filter.clear();
    }
    typed
  }

  /// While the window is open: whether its list has been read, and the page of the rule chosen.
  pub(super) fn rules_read(&self) -> Option<(bool, &Page)> {
    self.rules.readers.as_ref()?;
    Some((self.rules.listing.is_none(), &self.rules.page))
  }

  /// The window as it is drawn, while it is on the board.
  pub(super) fn rules_scene(&self) -> Option<Arc<RulesScene>> {
    let w = &self.rules;
    w.readers.as_ref()?;
    let rows = self.rule_rows();
    let all = || w.folders.iter().flat_map(|f| &f.rules);
    let q = w.filter.trim().to_lowercase();
    let known = |r: &&rules::Row| w.forms.get(&r.at).copied();
    Some(Arc::new(RulesScene {
      ready: w.listing.is_none(),
      left: all().filter(|r| r.name.to_lowercase().contains(&q)).count(),
      rows,
      filter: w.filter.clone(),
      total: (all().count(), w.folders.len()),
      read: (all().filter(|r| known(r).is_some()).count(), all().filter(|r| matches!(known(r), Some(Form::Gates(_)))).count()),
      page: w.page.clone(),
      line: w.line,
      room: (w.room, w.net),
    }))
  }

  /// The room the window said its page has: the lines of the text, the pixels the circuit is drawn on.
  pub fn rules_room(&self) -> (usize, (u32, u32)) {
    (self.rules.room, self.rules.net)
  }

  /// Whether everything of the window has been read that will be: its list, what stands beside each rule, the
  /// page, its circuit's picture and its proof (for the tests, which wait for it).
  pub fn rules_ready(&self, whole: bool) -> bool {
    let w = &self.rules;
    let page = &w.page;
    let done = match &page.read {
      None => page.failed.is_some(),
      Some(r) => {
        r.circuit.is_none()
          || ((w.net.0 == 0 || page.picture.as_ref().is_some_and(|p| (p.size.0 as u32, p.size.1 as u32) == w.net)) && matches!(page.proof, Some(Proof::Done(..) | Proof::NoLut)))
      }
    };
    w.readers.is_some() && w.listing.is_none() && (!whole || w.forming.is_none()) && done && (page.written.is_some() || page.failed.is_some())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// spec: rules.open
  #[test]
  fn what_stands_beside_a_rule_waits_for_whichever_thread_comes_last() {
    let life = RuleAt::Named(rules::LIFE.into());
    let text = Arc::new(rules::text(&life).unwrap());
    let read = |circuit: bool| {
      let mut r = rules::read(&life).unwrap();
      if !circuit {
        r.circuit = None;
      }
      Arc::new(r)
    };
    let of = |read: Option<Arc<Read>>, written: Option<Arc<Written>>| Page { read, written, ..Default::default() }.form();
    // its circuit says it alone; without one its text does, and until that is there nothing is said
    assert!(matches!(of(Some(read(true)), None), Some(Form::Gates(n)) if n > 0));
    assert_eq!(of(None, Some(text.clone())), None);
    assert_eq!(of(Some(read(false)), None), None);
    assert_eq!(of(Some(read(false)), Some(text)), Some(Form::Notation));
    // what could not be read is said to be so
    assert_eq!(Page { failed: Some("no such file".into()), ..Default::default() }.form(), Some(Form::Unread));
  }
}
