//! The settings window (ui/spec.html, The settings window): a panel over the universe, which plays on beneath it. At its left the field that
//! finds a setting by its name and the tree of their groups, at its right the page of the group chosen. A change is in force with the next
//! frame; OK closes the window and keeps what was changed, Cancel takes it back.

use std::{collections::HashSet, ops::Range};

use super::{
  pages::{figures, Field, Section, Setting, Value},
  settings_tree::{found_in, Match, Spot, Tree},
  typing::Keyed,
  *,
};
use crate::keys::{Mods, Outcome, Place};

/// Which part of the window has the keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part {
  /// the field that finds a setting
  Find,
  Tree,
  #[default]
  Page,
}

/// The list of a choice, opened.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listed {
  /// the option the keys are on, among those the words typed leave
  pub on: usize,
  pub typed: Edit,
}

/// How a person left the tree and the pages: kept from one opening of the window to the next.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Folds {
  /// the places of the tree whose groups are shown
  pub open: HashSet<Spot>,
  /// the groups folded away on their pages
  pub shut: HashSet<(Section, &'static str)>,
}

/// The settings window: what its page shows, what has the keys, what is typed.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsWindow {
  /// the place of the tree whose page is shown
  pub at: Spot,
  /// the section that place is of; of one that has none, the last there was
  pub section: Section,
  /// the setting with the focus, by its place in its section; on the page of a place without settings, the group under it
  pub focused: usize,
  /// in a field of states, the state with the focus
  pub sub: usize,
  pub part: Part,
  /// what is typed into the setting with the focus, a text or a figure
  pub typing: Option<Edit>,
  /// the list of the choice with the focus, while it is open
  pub list: Option<Listed>,
  /// the words that find a setting
  pub find: Edit,
  /// only what is changed is shown
  pub only_changed: bool,
  /// whether to put every setting back is being asked
  pub asking: bool,
  /// counts what is to be brought into view: the keys went somewhere
  pub seek: u32,
  /// what had the focus when it opened
  pub from: Focus,
  /// the settings as they were when it opened, for Cancel
  pub before: Box<Settings>,
}

impl SettingsWindow {
  fn new(section: Section, before: Settings, from: Focus) -> SettingsWindow {
    SettingsWindow {
      at: Spot::Page(section),
      section,
      focused: 0,
      sub: 0,
      part: Part::Page,
      typing: None,
      list: None,
      find: Edit::default(),
      only_changed: false,
      asking: false,
      seek: 0,
      from,
      before: Box::new(before),
    }
  }

  /// The field that takes the letters.
  pub(super) fn typed_into(&mut self) -> &mut Edit {
    match (&mut self.typing, &mut self.list) {
      (Some(t), _) => t,
      (_, Some(l)) => &mut l.typed,
      _ => &mut self.find,
    }
  }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingCmd {
  /// a setting on the window's page given a value: (its section, its place there, the value)
  Set(Section, usize, Value),
  /// a figure on the page a step more, or less, of what it is or of what is typed into it
  Nudge(Section, usize, bool),
  /// a setting given a value from elsewhere: the window, if it is open, stays where it is
  Give(Section, usize, Value),
  /// the page of a section shown, its first setting with the focus
  Section(Section),
  /// a place of the tree chosen; chosen and gone into; and its groups shown or put away
  Go(Spot),
  Into(Spot),
  Open(Spot),
  /// a group folded away on its page, or shown again
  Fold(Section, &'static str),
  /// typing into a text or a figure begins
  Type(Section, usize),
  /// where the pointer put the caret in what is typed
  Caret(At),
  /// the list of a choice opened, or closed; and an option of it taken
  List(Section, usize),
  Pick(usize),
  /// the keys so many of its options on
  Along(isize),
  /// the field that finds a setting: it has the keys, the caret where the pointer put it; the match before and after; its words away
  Find(Option<At>),
  Step(bool),
  Clear,
  /// only the changed settings shown, or all
  Only(bool),
  /// the settings of the page shown put back as shipped
  Back,
  /// whether to put every setting back asked, and answered
  AskAll,
  All(bool),
  /// a press where nothing is: what is typed is taken, a list that is open closed
  Leave,
  /// OK or Cancel
  Close(bool),
}

/// A row of the tree as it is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeRow {
  pub spot: Spot,
  pub name: &'static str,
  pub icon: Option<&'static str>,
  pub depth: usize,
  /// whether it has groups under it, and whether they are shown
  pub can: bool,
  pub open: bool,
  pub end: RowEnd,
  pub lit: Vec<Range<usize>>,
  pub on: bool,
}

/// What stands at the end of a row of the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowEnd {
  None,
  /// how many groups it holds, while they are not shown
  Holds(usize),
  /// how many settings a search finds in it
  Found(usize),
  /// something in it is changed
  Changed,
}

/// The page shown.
#[derive(Clone, Debug, PartialEq)]
pub struct PageScene {
  /// the places it lies under, from the tree's top, and its own last
  pub path: Vec<(Spot, &'static str)>,
  pub icon: &'static str,
  /// what it is of: a visual, and what that shows
  pub of: Option<(&'static str, String)>,
  /// how many settings it has, how many of them are changed, how many of them a search finds
  pub counts: (usize, usize, usize),
  pub groups: Vec<GroupScene>,
  /// of a place without settings: the places under it, each with how many settings it holds
  pub into: Vec<(TreeRow, usize)>,
}

impl PageScene {
  /// The settings shown on it.
  fn shown(&self) -> impl Iterator<Item = &Setting> {
    self.groups.iter().filter(|g| g.open).flat_map(|g| g.rows.iter().map(|r| &r.1.setting))
  }
  /// Whether something shown on it hangs on the switch `name`; and whether what `st` hangs on is on it as well.
  pub fn fed_by(&self, name: &str) -> bool {
    self.shown().any(|s| s.needs == Some(name))
  }
  pub fn feeds(&self, st: &Setting) -> bool {
    st.needs.is_some_and(|n| self.shown().any(|s| s.name == n))
  }
}

/// Settings under one head; those of no group have none.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupScene {
  pub name: &'static str,
  /// how many settings are in it, and whether they are shown
  pub count: usize,
  pub open: bool,
  /// each with its place in its section
  pub rows: Vec<(usize, RowScene)>,
}

/// A setting on its page.
#[derive(Clone, Debug, PartialEq)]
pub struct RowScene {
  pub setting: Setting,
  /// what a search found in its name
  pub lit: Vec<Range<usize>>,
  /// how it stands while one runs: it is the match shown, or another, or none
  pub found: Option<Hit>,
  /// why what is typed into it, or what it was given, cannot be taken
  pub wrong: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
  This,
  Another,
  Not,
}

/// The settings window as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsScene {
  pub section: Section,
  pub tree: Vec<TreeRow>,
  pub page: PageScene,
  /// the part that has the keys, where the window has them
  pub part: Option<Part>,
  /// which part is shown where there is room for one alone
  pub shows: Part,
  pub focused: usize,
  pub sub: usize,
  pub typing: Option<Edit>,
  /// the list open: the options the words typed leave, by their places
  pub list: Option<(Listed, Vec<usize>)>,
  pub find: Edit,
  /// which of the matches is shown, from 1, and how many there are; while a search runs
  pub found: Option<(usize, usize)>,
  pub only_changed: bool,
  /// how many settings are changed, and how many were since the window opened
  pub changed: usize,
  pub made: usize,
  pub asking: bool,
  pub seek: u32,
  /// the colours of the rule's states
  pub colours: Arc<Vec<[u8; 4]>>,
}

const SETTINGS: PanelId = PanelId::Settings;

/// Whether a wire that carries is drawn under the settings' page, as the windows were last built: in the main one, and in one of its own.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Wired {
  main: bool,
  own: bool,
}

impl App {
  /// Whether the window is on screen, in the main window or in one of its own.
  fn settings_shown(&self) -> bool {
    self.settings.board.panel(SETTINGS).shown != Shown::Closed
  }

  /// The chrome was built anew, of the main window (`None`) or of a panel's own: whether it has a wire that carries under the settings' page
  /// (`Setting::needs`), which a page folded away, narrowed or minimized has not.
  pub fn page_wired(&mut self, window: Option<PanelId>, carries: bool) {
    match window {
      None => self.wired.main = carries,
      Some(SETTINGS) => self.wired.own = carries,
      Some(_) => {}
    }
  }

  /// Till when light runs along those wires: for a while after a person last did something, and for as long as the universe plays.
  pub(super) fn light_till(&self, running: bool) -> Option<f64> {
    let wired = self.wired.main || self.wired.own && self.in_own_window(SETTINGS);
    let ends = if running { self.now } else { self.person_at } + super::rest::PULSES;
    (wired && ends > self.now).then_some(ends)
  }

  /// Whether the keys are the window's: it has the focus, and its page is there to be seen. Minimized to its head it is a panel like any other; and
  /// in the clean view it is there in a window of its own alone.
  pub(super) fn settings_focused(&self) -> bool {
    self.focus == Focus::Panel(SETTINGS) && self.settings_window.is_some() && self.on_view(SETTINGS).is_some() && !self.hidden(SETTINGS)
  }

  /// Whether the keys are on a setting that is changed, whose way back they can take.
  pub(super) fn on_a_changed_setting(&self) -> bool {
    let page = self.settings_focused() && self.settings_window.as_ref().is_some_and(|w| w.part == Part::Page);
    page && self.settings_focus().is_some_and(|(_, _, s)| s.shipped.is_some())
  }

  /// Whether letters go to one of its fields.
  pub(super) fn settings_typing(&self) -> bool {
    self.settings_focused() && self.settings_window.as_ref().is_some_and(|w| !w.asking && (w.typing.is_some() || w.list.is_some() || w.part == Part::Find))
  }

  /// The section whose page is on screen.
  pub(super) fn settings_section(&self) -> Option<Section> {
    let seen = matches!(self.settings.board.panel(SETTINGS).shown, Shown::Open | Shown::Max | Shown::Undocked);
    self.settings_window.as_ref().filter(|_| seen).and_then(|w| w.at.section())
  }

  /// The settings window at a section, as Windows' `/c` asks for the screensaver's.
  pub fn settings_at(&mut self, section: Section) {
    self.open_settings(section);
  }

  /// The window at a section, that one's first setting with the focus; it comes forward if it is open.
  pub(super) fn open_settings(&mut self, section: Section) {
    self.bring_back(SETTINGS);
    let was = self.settings_shown();
    // (where it has not been put by hand, it stands in the middle of this window, as its drawing has it)
    let p = self.settings.board.panel_mut(SETTINGS);
    let shipped = SETTINGS.shipped();
    if !was && p.place == shipped {
      p.place = crate::board::Place::centred(vec2(shipped.w, shipped.h), self.size);
    }
    if self.settings_window.is_none() {
      self.settings_window = Some(SettingsWindow::new(section, self.settings.clone(), self.focus));
    }
    self.settings_forward();
    self.settings_section_first(section);
  }

  /// The window in front as it is, with the keys.
  pub(super) fn settings_forward(&mut self) {
    self.bring_back(SETTINGS);
    self.library.typing = false;
    self.open_panel(SETTINGS);
    self.focus_on(SETTINGS);
    self.chrome_dirty = true;
  }

  /// A section's page, nothing looked for, its first setting with the focus.
  fn settings_section_first(&mut self, section: Section) {
    if let Some(w) = &mut self.settings_window {
      w.find = Edit::default();
      (w.only_changed, w.asking, w.part) = (false, false, Part::Page);
    }
    self.settings_go(Spot::Page(section), true);
  }

  /// Each frame: a board kept with the window open has its page; one closed by other ways than its buttons is left; and typing ends where the
  /// keys went elsewhere.
  pub(super) fn poll_settings(&mut self) {
    match (self.settings_shown(), self.settings_window.is_some()) {
      (true, false) => {
        self.settings_window = Some(SettingsWindow::new(Section::Light, self.settings.clone(), Focus::Universe));
        self.settings_section_first(Section::Light);
        self.chrome_dirty = true;
      }
      (false, true) => {
        self.settings_window = None;
        self.chrome_dirty = true;
      }
      _ => {}
    }
    if !self.settings_focused() && self.settings_window.as_ref().is_some_and(|w| w.typing.is_some() || w.list.is_some()) {
      self.settings_typed(true);
    }
  }

  /// The window closed: what had the focus before it has it again.
  pub(super) fn leave_settings(&mut self) {
    let Some(w) = self.settings_window.take() else { return };
    // (one in a window of its own since has the keys when that has the keyboard)
    let there = match w.from {
      Focus::Panel(id) => !self.in_own_window(id) && (self.on_view(id).is_some() || self.layout.panel(id).is_some_and(|b| b.shown == Shown::Min)),
      Focus::Universe => true,
    };
    // (over a small window one panel is open: the one it was opened from, again)
    let again = match w.from {
      Focus::Panel(id) if self.layout.small && self.settings.board.called.is_none() && matches!(self.settings.board.panel(id).shown, Shown::Open | Shown::Min | Shown::Max) => {
        self.settings.board.called = Some(id);
        true
      }
      _ => false,
    };
    if self.focus == Focus::Universe && (there || again) {
      self.focus = w.from;
    }
  }

  // ---- the tree -----------------------------------------------------------------------------

  /// The nodes of the tree that are shown: all under what is open; while something is looked for, or only the changed is shown, those that
  /// hold some of it, all of them open.
  fn tree_shown(&self, w: &SettingsWindow, tree: &Tree, found: &[Match]) -> Vec<usize> {
    if !w.find.trim().is_empty() {
      return (0..tree.nodes.len()).filter(|&k| found.iter().any(|m| m.node == k || tree.under(k).contains(&m.node))).collect();
    }
    if w.only_changed {
      return (0..tree.nodes.len()).filter(|&k| tree.all(k).any(|l| l.changed)).collect();
    }
    let mut v = Vec::new();
    let mut k = 0;
    while k < tree.nodes.len() {
      v.push(k);
      k = if self.settings_folds.open.contains(&tree.nodes[k].spot) { k + 1 } else { tree.under(k).end };
    }
    v
  }

  fn matches_now(&self, tree: &Tree) -> Vec<Match> {
    self.settings_window.as_ref().map_or(Vec::new(), |w| tree.matches(&w.find, w.only_changed))
  }

  /// A place of the tree, its page's first setting with the focus; its own groups shown too where `opens`.
  fn settings_go(&mut self, spot: Spot, opens: bool) {
    let tree = self.settings_tree();
    // (a group a page no longer has: its section)
    let spot = if tree.place(spot).is_some() { spot } else { spot.section().map_or(spot, Spot::Page) };
    let Some(k) = tree.place(spot) else { return };
    let mut up = tree.parent(k);
    while let Some(i) = up {
      self.settings_folds.open.insert(tree.nodes[i].spot);
      up = tree.parent(i);
    }
    if opens && !tree.under(k).is_empty() {
      self.settings_folds.open.insert(spot);
    }
    let found = self.matches_now(&tree);
    let Some(w) = &mut self.settings_window else { return };
    w.at = spot;
    w.section = spot.section().unwrap_or(w.section);
    (w.typing, w.list, w.sub) = (None, None, 0);
    w.seek += 1;
    // (of what is looked for, the first there is on it)
    let first = found.iter().find(|m| m.node == k || spot == Spot::Page(m.section)).map(|m| m.i);
    let rows = self.settings_rows();
    if let Some(w) = &mut self.settings_window {
      w.focused = first.or(rows.first().copied()).unwrap_or(0);
    }
    self.chrome_dirty = true;
  }

  /// One of the matches shown on its page.
  fn settings_match(&mut self, tree: &Tree, m: Match) {
    self.settings_go(tree.nodes[m.node].spot, false);
    let group = tree.leaves(m.section).get(m.i).map_or("", |l| l.group);
    self.settings_folds.shut.remove(&(m.section, group));
    if let Some(w) = &mut self.settings_window {
      w.focused = m.i;
    }
  }

  /// The words looked for are others: the first setting that has them is shown.
  fn settings_searched(&mut self) {
    let tree = self.settings_tree();
    if let Some(&m) = self.matches_now(&tree).first() {
      self.settings_match(&tree, m);
    }
    self.chrome_dirty = true;
  }

  /// The match after the one shown, or before it, round and round.
  fn settings_step(&mut self, on: bool) {
    let tree = self.settings_tree();
    let v = self.matches_now(&tree);
    if v.is_empty() {
      return;
    }
    let n = v.len();
    let to = match self.settings_window.as_ref().and_then(|w| Self::match_at(w, &tree, &v)) {
      Some(k) if on => (k + 1) % n,
      Some(k) => (k + n - 1) % n,
      None => 0,
    };
    self.settings_match(&tree, v[to]);
  }

  /// Which of the matches is the one shown.
  fn match_at(w: &SettingsWindow, tree: &Tree, v: &[Match]) -> Option<usize> {
    let k = tree.place(w.at)?;
    v.iter().position(|m| Some(m.section) == w.at.section() && m.i == w.focused && (m.node == k || tree.under(k).contains(&m.node)))
  }

  // ---- the page -----------------------------------------------------------------------------

  /// What the keys go through on the page shown: its settings that can be set, by their places in the section, but for those folded away and,
  /// while only the changed ones are shown, the others; of a place without settings, the groups under it.
  pub fn settings_rows(&self) -> Vec<usize> {
    let Some(w) = &self.settings_window else { return Vec::new() };
    let of = match w.at {
      Spot::Head(_) => {
        let tree = self.settings_tree();
        return tree.place(w.at).map_or(Vec::new(), |k| (0..tree.kids(k).count()).collect());
      }
      Spot::Page(s) => (s, None),
      Spot::Group(s, g) => (s, Some(g)),
    };
    let page = self.page(of.0);
    let shut = self.groups_shut(of.0, &page).filter(|_| of.1.is_none()).unwrap_or_default();
    let shown = |s: &Setting| s.field != Field::Note && of.1.is_none_or(|g| g == s.group) && (s.shipped.is_some() || !w.only_changed) && !shut.contains(&s.group);
    page.iter().enumerate().filter(|(_, s)| shown(s)).map(|(i, _)| i).collect()
  }

  /// The groups folded away on a section's page; none where it has one alone, which stands on it without a head.
  fn groups_shut(&self, s: Section, page: &[Setting]) -> Option<Vec<&'static str>> {
    let first = page.first()?.group;
    page.iter().any(|st| st.group != first).then(|| self.settings_folds.shut.iter().filter(|(o, _)| *o == s).map(|(_, g)| *g).collect())
  }

  /// The setting with the focus.
  fn settings_focus(&self) -> Option<(Section, usize, Setting)> {
    let w = self.settings_window.as_ref()?;
    let s = w.at.section()?;
    let i = w.focused;
    self.settings_rows().contains(&i).then(|| self.page(s).into_iter().nth(i).map(|st| (s, i, st)))?
  }

  pub(super) fn setting(&mut self, s: SettingCmd) {
    self.chrome_dirty = true;
    // what a person does in it with the pointer gives it the keys; and what was typed before is taken
    if !matches!(s, SettingCmd::Give(..) | SettingCmd::Close(_)) && self.settings_window.is_some() && self.settings_shown() {
      self.focus_on(SETTINGS);
    }
    if !matches!(s, SettingCmd::Caret(_) | SettingCmd::Pick(_) | SettingCmd::Along(_) | SettingCmd::Give(..) | SettingCmd::Close(false)) {
      let again = matches!((&s, &self.settings_window), (SettingCmd::List(sec, i), Some(w)) if w.list.is_some() && w.at.section() == Some(*sec) && w.focused == *i);
      self.settings_typed(true);
      if again {
        return; // (a press on the open one closes it)
      }
    }
    match s {
      SettingCmd::Set(id, i, v) => {
        self.settings_on(id, i);
        if let (Some(w), Value::Toggle(st)) = (&mut self.settings_window, &v) {
          w.sub = *st as usize;
        }
        self.set(id, i, v);
        self.settings_place_kept();
      }
      SettingCmd::Nudge(id, i, up) => {
        self.settings_on(id, i);
        if let Some(v) = self.page(id).get(i).filter(|s| s.enabled.is_ok()).and_then(|s| s.step(up)) {
          self.set(id, i, v);
        }
      }
      SettingCmd::Give(id, i, v) => self.set(id, i, v),
      SettingCmd::Section(id) => self.settings_section_first(id),
      SettingCmd::Go(spot) => {
        self.settings_go(spot, false);
        self.settings_part(Part::Tree);
      }
      SettingCmd::Into(spot) => {
        self.settings_go(spot, true);
        self.settings_into_page();
      }
      SettingCmd::Open(spot) => self.settings_open(spot),
      SettingCmd::Leave => {}
      SettingCmd::Fold(s, group) => {
        if !self.settings_folds.shut.remove(&(s, group)) {
          self.settings_folds.shut.insert((s, group));
        }
        self.settings_part(Part::Page);
        self.settings_kept_in();
      }
      SettingCmd::Type(id, i) => {
        self.settings_on(id, i);
        self.settings_type();
      }
      SettingCmd::Caret(at) => {
        if let Some(t) = self.settings_window.as_mut().and_then(|w| w.typing.as_mut()) {
          at.to(t);
        }
      }
      SettingCmd::List(id, i) => {
        self.settings_on(id, i);
        self.settings_list();
      }
      SettingCmd::Pick(k) => self.settings_pick(k),
      SettingCmd::Along(by) => self.settings_along(by),
      SettingCmd::Find(at) => {
        self.settings_part(Part::Find);
        if let (Some(w), Some(at)) = (&mut self.settings_window, at) {
          at.to(&mut w.find);
        }
      }
      SettingCmd::Step(on) => {
        self.settings_part(Part::Find);
        self.settings_step(on);
      }
      SettingCmd::Clear => {
        self.settings_part(Part::Find);
        self.settings_cleared();
      }
      SettingCmd::Only(only) => {
        if let Some(w) = &mut self.settings_window {
          w.only_changed = only;
        }
        self.settings_kept_in();
      }
      SettingCmd::Back => self.settings_back(),
      SettingCmd::AskAll => {
        if let Some(w) = &mut self.settings_window {
          w.asking = true;
        }
      }
      SettingCmd::All(yes) => {
        if let Some(w) = &mut self.settings_window {
          w.asking = false;
        }
        if yes {
          let shipped = self.shipped.clone();
          self.settings_given(&shipped);
          self.settings_kept_in();
        }
      }
      SettingCmd::Close(keep) => {
        let Some(w) = &self.settings_window else { return };
        if !keep {
          let before = w.before.clone();
          self.settings_given(&before);
        }
        self.close_panel(SETTINGS);
      }
    }
  }

  /// A setting with the focus, on the page shown where that has it, else on its own section's.
  fn settings_on(&mut self, id: Section, i: usize) {
    let Some(w) = &mut self.settings_window else { return };
    if w.at.section() != Some(id) {
      w.at = Spot::Page(id);
    }
    (w.section, w.focused, w.part) = (id, i, Part::Page);
    w.sub = 0;
  }

  /// The keys to a part of the window, by the pointer: what is in view there stays as it is.
  fn settings_part(&mut self, part: Part) {
    if let Some(w) = &mut self.settings_window {
      w.part = part;
    }
  }

  /// The keys to a part of the window, by the keys: what they are on there is brought into view.
  fn settings_keys_to(&mut self, part: Part) {
    self.settings_part(part);
    if let Some(w) = &mut self.settings_window {
      w.seek += 1;
    }
  }

  /// The place shown, where what was done took it away (an entry of the playlist removed): the page it was on.
  fn settings_place_kept(&mut self) {
    let Some(at) = self.settings_window.as_ref().map(|w| w.at) else { return };
    if self.settings_tree().place(at).is_none() {
      self.settings_go(at, false);
    }
  }

  /// The groups under a place of the tree shown, or put away with the place itself chosen where one of them was.
  fn settings_open(&mut self, spot: Spot) {
    let tree = self.settings_tree();
    let Some(k) = tree.place(spot) else { return };
    self.settings_part(Part::Tree);
    if self.settings_folds.open.insert(spot) {
      return;
    }
    self.settings_folds.open.remove(&spot);
    let at = self.settings_window.as_ref().and_then(|w| tree.place(w.at));
    if at.is_some_and(|a| tree.under(k).contains(&a)) {
      self.settings_go(spot, false);
    }
  }

  /// The place shown and the setting with the focus, where they are no longer among those shown: the nearest that is.
  fn settings_kept_in(&mut self) {
    self.settings_place_kept();
    let tree = self.settings_tree();
    let Some(w) = &self.settings_window else { return };
    let shown = self.tree_shown(w, &tree, &self.matches_now(&tree));
    let at = tree.place(w.at).unwrap_or(0);
    if !shown.contains(&at) {
      if let Some(&k) = shown.iter().find(|&&k| k >= at).or(shown.last()) {
        self.settings_go(tree.nodes[k].spot, false);
      }
      return;
    }
    let rows = self.settings_rows();
    if let Some(w) = &mut self.settings_window {
      if !rows.contains(&w.focused) {
        w.focused = rows.iter().copied().find(|&i| i >= w.focused).or(rows.last().copied()).unwrap_or(0);
      }
    }
  }

  /// The words looked for taken away: the place they led to stays.
  fn settings_cleared(&mut self) {
    let Some(w) = &mut self.settings_window else { return };
    w.find.clear();
    let (at, focused) = (w.at, w.focused);
    self.settings_go(at, false);
    if self.settings_rows().contains(&focused) {
      if let Some(w) = &mut self.settings_window {
        w.focused = focused;
      }
    }
  }

  /// Typing into the setting with the focus: a text from its end, a figure all chosen.
  fn settings_type(&mut self) {
    let Some((_, _, st)) = self.settings_focus() else { return };
    let text = match (&st.enabled, &st.field) {
      (Ok(()), Field::Text(t)) => Edit::new(t.clone()),
      (Ok(()), Field::Number { value, .. }) => Edit::chosen(values::decimal(*value as f64, 2)),
      _ => return,
    };
    if let Some(w) = &mut self.settings_window {
      w.typing = Some(text);
    }
  }

  /// Typing ended, its text taken or left; and a list that is open closed.
  fn settings_typed(&mut self, take: bool) {
    let Some(w) = &mut self.settings_window else { return };
    w.list = None;
    let Some(t) = w.typing.take() else { return };
    self.chrome_dirty = true;
    let Some((s, i, st)) = self.settings_focus().filter(|_| take) else { return };
    match &st.field {
      Field::Text(was) if *was != t.text() => self.set(s, i, Value::Text(t.text().to_string())),
      // (one left as it was is not set: it may follow something else, as paper white does Windows' own)
      Field::Number { value, min, max, .. } if values::decimal(*value as f64, 2) != t.text() => {
        if let Ok(v) = t.replace(',', "").trim().parse::<f32>() {
          self.set(s, i, Value::Num(v.clamp(*min, *max)));
        }
      }
      _ => {}
    }
  }

  /// The list of the choice with the focus opened at what is chosen.
  fn settings_list(&mut self) {
    let Some((_, _, st)) = self.settings_focus() else { return };
    if let (Ok(()), Field::Choice { index, .. }, true) = (&st.enabled, &st.field, st.field.listed()) {
      if let Some(w) = &mut self.settings_window {
        w.list = Some(Listed { on: *index, typed: Edit::default() });
      }
    }
  }

  /// The options the words typed into an open list leave, by their places.
  fn options_left(typed: &str, options: &[String]) -> Vec<usize> {
    (0..options.len()).filter(|&k| typed.trim().is_empty() || found_in(&options[k], typed).is_some()).collect()
  }

  /// An option of the open list taken, by its place among all.
  fn settings_pick(&mut self, k: usize) {
    if let Some((s, i, _)) = self.settings_focus() {
      self.settings_typed(false);
      self.set(s, i, Value::Index(k));
    }
  }

  /// The settings on the page put back as shipped, and with the screensaver's whole section its list.
  fn settings_back(&mut self) {
    let Some(at) = self.settings_window.as_ref().map(|w| w.at) else { return };
    let (s, group) = match at {
      Spot::Head(_) => return,
      Spot::Page(s) => (s, None),
      Spot::Group(s, g) => (s, Some(g)),
    };
    if (s, group) == (Section::Screen, None) {
      self.settings.screen = self.shipped.screen.clone();
    }
    for (i, st) in self.page(s).iter().enumerate() {
      if st.shipped.is_some() && group.is_none_or(|g| g == st.group) {
        self.set(s, i, Value::Shipped);
      }
    }
    self.settings_kept_in();
  }

  /// How many settings are not as they were when the window opened: one changed and set back by hand is as it was.
  fn settings_made(&self, before: &Settings) -> usize {
    let mut n = usize::from(self.settings.frames != before.frames);
    for s in Section::all() {
      if matches!(s, Section::Frames | Section::Visuals) {
        continue;
      }
      let (a, b) = (self.page_of(s, &self.settings), self.page_of(s, before));
      n += a.iter().zip(&b).filter(|(a, b)| !a.field.same(&b.field)).count() + a.len().abs_diff(b.len());
    }
    fn kept<T: PartialEq>(a: &[Option<T>], b: &[Option<T>]) -> usize {
      (0..a.len().max(b.len())).filter(|&k| a.get(k).and_then(Option::as_ref) != b.get(k).and_then(Option::as_ref)).count()
    }
    n + kept(&self.settings.vis.boards, &before.vis.boards) + kept(&self.settings.overlays.sets, &before.overlays.sets)
  }

  // ---- the keys -----------------------------------------------------------------------------

  /// A key while the window has the focus. In the field that finds a setting, the field's own, and Enter and Shift+Enter, or the arrows, to the
  /// match after and before; in the tree the arrows from group to group; on the page Up and Down from setting to setting, Left and Right a
  /// step of its value, Space or Enter its switch, its button, its list or typing into it, Delete the way back. Tab goes on from part to
  /// part, and past the page to the next region.
  pub(super) fn settings_key(&mut self, p: Press) -> bool {
    let Some(w) = self.settings_window.clone() else { return false };
    self.chrome_dirty = true;
    if w.asking {
      if p.key == Key::Enter {
        self.setting(SettingCmd::All(true));
      }
      return true;
    }
    // the window's own keys with Ctrl, wherever in it one types (Ctrl+F, Ctrl+Enter)
    if p.mods.ctrl {
      if let Outcome::Action(hit) = self.keymap.lookup(p, Place::Settings, None) {
        if self.keymap.row(hit.action).is_some_and(|r| r.place == "the settings window") {
          let (a, arg) = (hit.action.to_string(), hit.arg);
          self.apply(Command::Act(a, arg));
          return true;
        }
      }
    }
    if p.key == Key::Tab && !p.mods.ctrl && !p.mods.alt {
      self.settings_typed(true);
      match (w.part, p.mods.shift) {
        (Part::Find, false) | (Part::Page, true) => self.settings_keys_to(Part::Tree),
        (Part::Tree, false) => self.settings_into_page(),
        (Part::Tree, true) => self.settings_keys_to(Part::Find),
        // (in a window of its own it is all there is: round it)
        (Part::Page, false) if self.in_own_window(SETTINGS) => self.settings_keys_to(Part::Find),
        (Part::Find, true) if self.in_own_window(SETTINGS) => self.settings_keys_to(Part::Page),
        (Part::Page, false) => self.cycle_focus(true),
        (Part::Find, true) => self.cycle_focus(false),
      }
      return true;
    }
    if let Some(t) = &w.typing {
      if p.key == Key::Enter {
        // (what is no number is not taken: it is typed on, or left with Esc)
        let taken = self.settings_focus().is_none_or(|(s, i, st)| !matches!(st.field, Field::Number { .. }) || self.wrong_text(s, i, &st, t.text()).is_none());
        if taken {
          self.settings_typed(true);
        }
        return true;
      }
      return self.edit(p) != Keyed::Not || !self.leaves_a_field(p);
    }
    if let Some(l) = &w.list {
      return self.settings_list_key(p, l);
    }
    match w.part {
      Part::Find => self.settings_find_key(p),
      Part::Tree => self.settings_tree_key(p, &w),
      Part::Page => self.settings_page_key(p, &w),
    }
  }

  /// Whether a key is none of a field's: a chord or a function key, which may do something elsewhere.
  pub(super) fn leaves_a_field(&self, p: Press) -> bool {
    p.mods.ctrl || p.mods.alt || matches!(p.key, Key::F(_))
  }

  fn settings_find_key(&mut self, p: Press) -> bool {
    match (p.key, p.mods) {
      (Key::Enter, Mods::NONE) | (Key::Down, Mods::NONE) => self.settings_step(true),
      (Key::Enter, Mods::SHIFT) | (Key::Up, Mods::NONE) => self.settings_step(false),
      _ => match self.edit(p) {
        Keyed::Changed => self.settings_searched(),
        Keyed::Moved => {}
        Keyed::Not => return !self.leaves_a_field(p),
      },
    }
    true
  }

  /// A key in an open list: the arrows through what is left of it, Enter takes one; the letters narrow it.
  fn settings_list_key(&mut self, p: Press, l: &Listed) -> bool {
    let Some((_, _, Setting { field: Field::Choice { options, .. }, .. })) = self.settings_focus() else { return false };
    let by = match (p.key, p.mods) {
      (Key::Up, Mods::NONE) => -1,
      (Key::Down, Mods::NONE) => 1,
      (Key::PageUp, Mods::NONE) => -8,
      (Key::PageDown, Mods::NONE) => 8,
      (Key::Home, Mods::NONE) => isize::MIN / 2,
      (Key::End, Mods::NONE) => isize::MAX / 2,
      (Key::Enter, Mods::NONE) => {
        if Self::options_left(&l.typed, &options).contains(&l.on) {
          self.settings_pick(l.on);
        }
        return true;
      }
      _ => {
        let done = self.edit(p);
        if done == Keyed::Changed {
          self.settings_narrowed();
        }
        return done != Keyed::Not || !self.leaves_a_field(p);
      }
    };
    self.settings_along(by);
    true
  }

  /// The keys so many of the open list's options on, as far as it goes.
  fn settings_along(&mut self, by: isize) {
    let Some((_, _, Setting { field: Field::Choice { options, .. }, .. })) = self.settings_focus() else { return };
    let Some(l) = self.settings_window.as_mut().and_then(|w| w.list.as_mut()) else { return };
    let left = Self::options_left(&l.typed, &options);
    let k = left.iter().position(|&o| o == l.on).unwrap_or(0);
    if let Some(&o) = left.get(k.saturating_add_signed(by).min(left.len().saturating_sub(1))) {
      l.on = o;
    }
  }

  /// The words typed into an open list changed: the keys are on the first it leaves, where theirs is not among them.
  fn settings_narrowed(&mut self) {
    let Some((_, _, Setting { field: Field::Choice { options, .. }, .. })) = self.settings_focus() else { return };
    let Some(l) = self.settings_window.as_mut().and_then(|w| w.list.as_mut()) else { return };
    let left = Self::options_left(&l.typed, &options);
    if !left.contains(&l.on) {
      l.on = left.first().copied().unwrap_or(0);
    }
  }

  fn settings_tree_key(&mut self, p: Press, w: &SettingsWindow) -> bool {
    if p.mods != Mods::NONE {
      return false;
    }
    let tree = self.settings_tree();
    let shown = self.tree_shown(w, &tree, &self.matches_now(&tree));
    let Some(at) = tree.place(w.at) else { return false };
    let k = shown.iter().position(|&i| i == at).unwrap_or(0);
    // (narrowed, every group that is left is open)
    let narrow = w.only_changed || !w.find.trim().is_empty();
    let open = narrow || self.settings_folds.open.contains(&w.at);
    let first = shown.iter().copied().find(|&i| tree.under(at).contains(&i));
    let to = match p.key {
      Key::Up => shown.get(k.saturating_sub(1)).copied(),
      Key::Down => shown.get(k + 1).copied(),
      Key::Home => shown.first().copied(),
      Key::End => shown.last().copied(),
      Key::Right if tree.under(at).is_empty() => None,
      Key::Right if !open => {
        self.settings_open(w.at);
        self.settings_keys_to(Part::Tree);
        None
      }
      Key::Right => first,
      Key::Left if open && !narrow && !tree.under(at).is_empty() => {
        self.settings_open(w.at);
        self.settings_keys_to(Part::Tree);
        None
      }
      Key::Left => tree.parent(at),
      Key::Enter => {
        self.settings_into_page();
        None
      }
      Key::Char(c) if c.is_alphabetic() => {
        let begins = |i: &&usize| tree.nodes[**i].name.to_lowercase().starts_with(c);
        shown[(k + 1).min(shown.len())..].iter().chain(&shown[..k.min(shown.len())]).find(begins).copied()
      }
      _ => return false,
    };
    if let Some(i) = to {
      self.settings_go(tree.nodes[i].spot, false);
    }
    true
  }

  /// Into the page at its first setting, or at what a search found on it.
  fn settings_into_page(&mut self) {
    let rows = self.settings_rows();
    let looks = self.settings_window.as_ref().is_some_and(|w| !w.find.trim().is_empty());
    self.settings_keys_to(Part::Page);
    if let Some(w) = &mut self.settings_window {
      if !looks || !rows.contains(&w.focused) {
        w.focused = rows.first().copied().unwrap_or(0);
      }
      w.sub = 0;
    }
  }

  fn settings_page_key(&mut self, p: Press, w: &SettingsWindow) -> bool {
    if p.mods != Mods::NONE {
      return false;
    }
    let rows = self.settings_rows();
    let k = rows.iter().position(|&i| i == w.focused);
    let step = |to: Option<usize>, a: &mut App| {
      if let (Some(i), Some(w)) = (to, &mut a.settings_window) {
        (w.focused, w.sub) = (i, 0);
        w.seek += 1;
      }
    };
    match p.key {
      Key::Up => step(k.map_or(rows.first(), |k| rows.get(k.saturating_sub(1))).copied(), self),
      Key::Down => step(k.map_or(rows.first(), |k| rows.get(k + 1)).copied(), self),
      Key::Home => step(rows.first().copied(), self),
      Key::End => step(rows.last().copied(), self),
      Key::PageUp | Key::PageDown => {
        // (from page to page, as the tree has the sections)
        let tree = self.settings_tree();
        let pages: Vec<Section> = tree.nodes.iter().filter_map(|n| if let Spot::Page(s) = n.spot { Some(s) } else { None }).collect();
        let n = pages.len();
        let at = pages.iter().position(|s| *s == w.section).unwrap_or(0);
        self.settings_go(Spot::Page(pages[if p.key == Key::PageDown { (at + 1) % n } else { (at + n - 1) % n }]), false);
      }
      Key::Left | Key::Right | Key::Space | Key::Enter if matches!(w.at, Spot::Head(_)) => {
        let tree = self.settings_tree();
        let Some(at) = tree.place(w.at) else { return true };
        let to = if p.key == Key::Left { tree.parent(at) } else { tree.kids(at).nth(w.focused) };
        if let Some(i) = to {
          self.settings_go(tree.nodes[i].spot, false);
        }
      }
      Key::Left | Key::Right => {
        let up = p.key == Key::Right;
        let Some((s, i, st)) = self.settings_focus() else { return true };
        if let Field::States(v) = &st.field {
          if let Some(w) = &mut self.settings_window {
            // (from the first that can glow: a cell that dies has no light)
            w.sub = if up { (w.sub.max(1) + 1).min(v.len().saturating_sub(1)) } else { w.sub.saturating_sub(1).max(1) };
          }
        } else if let Some(v) = st.step(up) {
          self.setting(SettingCmd::Set(s, i, v));
        }
      }
      Key::Space | Key::Enter => self.settings_act(w.sub.max(1)),
      Key::Delete => {
        self.setting_as_shipped();
      }
      _ => return false,
    }
    true
  }

  /// Space or Enter on the setting with the focus: its switch turned, its state, its button pressed, its list opened, the next of a choice
  /// that is all in sight, or typing into it begun.
  fn settings_act(&mut self, sub: usize) {
    let Some((s, i, st)) = self.settings_focus() else { return };
    let v = match &st.field {
      Field::Switch(on) => Value::Bool(!on),
      Field::States(_) => Value::Toggle(sub as u8),
      Field::Button => Value::Press,
      Field::Text(_) | Field::Number { .. } => return self.setting(SettingCmd::Type(s, i)),
      Field::Choice { .. } if st.field.listed() => return self.setting(SettingCmd::List(s, i)),
      Field::Choice { index, options } => Value::Index((index + 1) % options.len().max(1)),
      Field::Rate(_) | Field::Note => return,
    };
    self.setting(SettingCmd::Set(s, i, v));
    if let Some(w) = &mut self.settings_window {
      w.sub = sub;
    }
  }

  /// Letters while the window has the keys: into the field that is typed into, a figure's as far as they are part of one.
  pub(super) fn settings_text(&mut self, t: &str) {
    let number = self.settings_window.as_ref().is_some_and(|w| w.typing.is_some()) && matches!(self.settings_focus(), Some((_, _, Setting { field: Field::Number { .. }, .. })));
    let t: String = if number { t.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-')).collect() } else { t.to_string() };
    let Some(w) = self.settings_window.as_mut().filter(|w| !w.asking) else { return };
    let (typing, listed) = (w.typing.is_some(), w.list.is_some());
    w.typed_into().insert(&t);
    self.chrome_dirty = true;
    match (typing, listed) {
      (true, _) => {}
      (_, true) => self.settings_narrowed(),
      _ => self.settings_searched(),
    }
  }

  /// Esc in the window: of the question, no; out of a list or a field, which keeps what it had; the words looked for away. Whether there was one of
  /// them; after them, and what shows that key elsewhere, it is Cancel ([`App::escape`]).
  pub(super) fn settings_escape(&mut self) -> bool {
    if !self.settings_focused() {
      return false;
    }
    let Some(w) = &mut self.settings_window else { return false };
    if w.asking {
      w.asking = false;
    } else if w.typing.is_some() || w.list.is_some() {
      self.settings_typed(false);
    } else if !w.find.is_empty() {
      self.settings_cleared();
    } else {
      return false;
    }
    true
  }

  /// The setting with the focus put back as shipped, where it is changed (`own.reset`).
  pub(super) fn setting_as_shipped(&mut self) -> bool {
    match self.settings_focus() {
      Some((s, i, st)) if st.shipped.is_some() => {
        self.setting(SettingCmd::Set(s, i, Value::Shipped));
        true
      }
      _ => false,
    }
  }

  // ---- as it is drawn -----------------------------------------------------------------------

  /// The window as it is drawn, while it is on the board.
  pub(super) fn settings_scene(&self) -> Option<Arc<SettingsScene>> {
    let w = self.settings_window.as_ref()?;
    let tree = self.settings_tree();
    let matches = self.matches_now(&tree);
    let looks = !w.find.trim().is_empty();
    let narrow = looks || w.only_changed;
    let k = tree.place(w.at).unwrap_or(0);
    let row = |i: usize| {
      let n = &tree.nodes[i];
      let holds = tree.kids(i).count();
      let open = holds > 0 && (narrow || self.settings_folds.open.contains(&n.spot));
      let found = matches.iter().filter(|m| m.node == i || tree.under(i).contains(&m.node)).count();
      let end = match () {
        _ if looks => RowEnd::Found(found),
        _ if tree.all(i).any(|l| l.changed) => RowEnd::Changed,
        _ if holds > 0 && !open => RowEnd::Holds(holds),
        _ => RowEnd::None,
      };
      TreeRow { spot: n.spot, name: n.name, icon: n.icon, depth: n.depth, can: holds > 0, open, end, lit: found_in(n.name, &w.find).unwrap_or_default(), on: i == k }
    };
    let rows = self.tree_shown(w, &tree, &matches).into_iter().map(row).collect();
    let list = w.list.as_ref().and_then(|l| match self.settings_focus()? {
      (_, _, Setting { field: Field::Choice { options, .. }, .. }) => Some((l.clone(), Self::options_left(&l.typed, &options))),
      _ => None,
    });
    Some(Arc::new(SettingsScene {
      section: w.section,
      page: self.page_scene(w, &tree, k, &matches, &row),
      tree: rows,
      part: self.settings_focused().then_some(w.part).filter(|_| self.palette.is_none()),
      shows: w.part,
      focused: w.focused,
      sub: w.sub,
      typing: w.typing.clone(),
      list,
      find: w.find.clone(),
      found: looks.then(|| (Self::match_at(w, &tree, &matches).map_or(0, |i| i + 1), matches.len())),
      only_changed: w.only_changed,
      changed: tree.changed(),
      made: self.settings_made(&w.before),
      asking: w.asking,
      seek: w.seek,
      colours: self.colours.as_ref().filter(|c| c.0 == self.epoch).map_or_else(|| Arc::new(palette_of(&self.doc.rule)), |c| c.1.clone()),
    }))
  }

  fn page_scene(&self, w: &SettingsWindow, tree: &Tree, k: usize, matches: &[Match], row: &dyn Fn(usize) -> TreeRow) -> PageScene {
    let mut path = Vec::new();
    let mut up = Some(k);
    while let Some(i) = up {
      path.insert(0, (tree.nodes[i].spot, tree.nodes[i].name));
      up = tree.parent(i);
    }
    let of = match w.at.section() {
      Some(Section::Panel(PanelId::Vis(v))) => Self::visual_words(v).map(|t| (v.name(), t)),
      _ => None,
    };
    let icon = w.at.section().and_then(Section::icon).unwrap_or_else(|| tree.icon(k));
    let (Some(section), group) = (w.at.section(), if let Spot::Group(_, g) = w.at { Some(g) } else { None }) else {
      let into = tree.kids(k).map(|i| (TreeRow { depth: 0, open: false, on: false, ..row(i) }, tree.all(i).count())).collect();
      let changed = tree.all(k).filter(|l| l.changed).count();
      return PageScene { path, icon, of, counts: (tree.all(k).count(), changed, 0), groups: Vec::new(), into };
    };
    let looks = !w.find.trim().is_empty();
    let mut groups: Vec<GroupScene> = Vec::new();
    let mut counts = (0, 0, 0);
    let page = self.page(section);
    // (a group alone on its page, or one whose page it is, has no head to fold it by)
    let shut = self.groups_shut(section, &page).filter(|_| group.is_none());
    for (i, setting) in page.into_iter().enumerate() {
      if group.is_some_and(|g| g != setting.group) {
        continue;
      }
      let (sets, changed) = (setting.field != Field::Note, setting.shipped.is_some());
      let hit = matches.iter().any(|m| m.section == section && m.i == i);
      counts = (counts.0 + usize::from(sets), counts.1 + usize::from(changed), counts.2 + usize::from(hit));
      if w.only_changed && !changed {
        continue;
      }
      let name = if shut.is_some() { setting.group } else { "" };
      if groups.last().is_none_or(|g| g.name != name) {
        let open = shut.as_ref().is_none_or(|s| !s.contains(&setting.group));
        groups.push(GroupScene { name, count: 0, open, rows: Vec::new() });
      }
      let g = groups.last_mut().expect("just put there");
      g.count += 1;
      let found = looks.then_some(match (hit, i == w.focused) {
        (true, true) => Hit::This,
        (true, false) => Hit::Another,
        _ => Hit::Not,
      });
      let lit = if sets { found_in(setting.title(), &w.find).unwrap_or_default() } else { Vec::new() };
      if g.open {
        let typed = w.typing.as_ref().filter(|_| i == w.focused).map(Edit::text);
        let kept = if let Field::Text(t) = &setting.field { Some(t.as_str()) } else { None };
        let wrong = typed.or(kept).and_then(|t| self.wrong_text(section, i, &setting, t));
        g.rows.push((i, RowScene { setting, lit, found, wrong }));
      }
    }
    PageScene { path, icon, of, counts, groups, into: Vec::new() }
  }
}

/// The choice's options as they are written in sight: figures by themselves, with their unit once.
pub fn in_figures(f: &Field) -> Option<(Vec<&str>, &str)> {
  if let Field::Choice { options, .. } = f {
    figures(options)
  } else {
    None
  }
}
