//! The settings window's pages, declared as data (ui/spec.html, Making it one's own: settings are
//! declared, not drawn): each setting a name, what it changes, a kind of field and its value. The
//! window's sections, its keys and the tests are made from the declarations.

pub use super::{arrangements_page::Tile, keys_page::KeyField};
use super::*;
use crate::settings::{Entry, EntryView, Rgb};

/// The setting of what two panels do where they come to overlap, and its choices.
pub const OVERLAP: &str = "Where panels overlap";
pub const OVERLAP_CHOICES: [&str; 2] = ["Both stay, the last handled in front", "The one handled longer ago gives way"];

/// The switch the page Light hangs on.
const HDR: &str = "HDR output";

/// A section of the settings window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
  Light,
  /// the colours of the open rule's states (`own.colours`)
  Colours,
  Scale,
  /// how many frames a second a run is drawn with, and what they cost it
  Frames,
  Screen,
  /// every command with its key (`own.keys`)
  Keys,
  /// the chrome's accent, its size and its light, and its dressing (`own.look`, `own.dressing`)
  Look,
  /// what is on screen kept under names (`own.layout`)
  Arrangements,
  /// the settings' file, and where patterns and rules are looked for (`own.settings`)
  Files,
  Engines,
  /// the overlays together: the legend, the sets, one's own
  Overlays,
  /// an overlay's own section: how it draws (an overlay has no gear; this is how it is reached)
  Overlay(super::overlays::Ov),
  /// the boards of visuals under the digits (F 1 to 9)
  Visuals,
  /// what the panels do together
  Panels,
  Panel(PanelId),
}

impl App {
  /// Why `text` cannot be taken for the setting `st`, the `i`th of the page of `s`, where it cannot: it stands under its field (`.k-why`).
  pub(super) fn wrong_text(&self, s: Section, i: usize, st: &Setting, text: &str) -> Option<String> {
    match st.field {
      Field::Number { min, max, unit, .. } => {
        // (nothing typed leaves it as it was)
        let none = !text.trim().is_empty() && text.replace(',', "").trim().parse::<f32>().is_err();
        none.then(|| format!("no number; {} to {} {unit}", super::values::decimal(min as f64, 2), super::values::decimal(max as f64, 2)).trim_end().to_string())
      }
      Field::Text(_) if s == Section::Screen => match of_entry(i)?.1 {
        0 => self.pattern_wrong(text),
        1 => super::saver::speed_wrong(text),
        _ => self.show_wrong(text),
      },
      Field::Text(_) if s == Section::Files => self.folder_wrong(text),
      Field::Text(_) if s == Section::Arrangements => self.arrangement_name_wrong(text),
      Field::Colour(_) => match controls::read(text) {
        Err(why) => Some(why),
        Ok(c) if s == Section::Look => crate::look::accent_wrong(Rgb([c.r(), c.g(), c.b()])),
        Ok(_) => None,
      },
      _ => None,
    }
  }
}

impl Section {
  /// The icon at its page's head, where it has one of its own.
  pub fn icon(self) -> Option<&'static str> {
    match self {
      Section::Light => Some("sun"),
      Section::Colours => Some("swatch-book"),
      Section::Scale => Some("scaling"),
      Section::Frames => Some("activity"),
      Section::Screen => Some("monitor-play"),
      Section::Keys => Some("keyboard"),
      Section::Look => Some("wand-sparkles"),
      Section::Arrangements => Some("layout-dashboard"),
      Section::Files => Some("folder"),
      Section::Engines => Some("cpu"),
      Section::Panel(p) if !matches!(p, PanelId::Vis(_)) => Some(p.icon()),
      _ => None,
    }
  }

  /// Every section, in the window's order: the visuals', a section each, open or not, after their
  /// boards; those that are overlays among the overlays.
  pub fn all() -> Vec<Section> {
    let mut v = Vec::new();
    for s in Section::ALL {
      v.push(s);
      match s {
        Section::Overlay(super::overlays::Ov::Changed) => v.extend([Section::Overlay(super::overlays::Ov::Epoch), Section::Overlay(super::overlays::Ov::Cone)]),
        Section::Visuals => v.extend(crate::vis::ALL.iter().filter(|i| super::visuals::fetches(i.id)).map(|i| Section::Panel(PanelId::Vis(i.id)))),
        _ => {}
      }
    }
    v
  }
  pub const ALL: [Section; 28] = [
    Section::Light,
    Section::Colours,
    Section::Scale,
    Section::Frames,
    Section::Screen,
    Section::Keys,
    Section::Look,
    Section::Arrangements,
    Section::Files,
    Section::Engines,
    Section::Overlays,
    Section::Overlay(super::overlays::Ov::Bbox),
    Section::Overlay(super::overlays::Ov::Tiles),
    Section::Overlay(super::overlays::Ov::Events),
    Section::Overlay(super::overlays::Ov::Nodes),
    Section::Overlay(super::overlays::Ov::Gpu),
    Section::Overlay(super::overlays::Ov::Outcomes),
    Section::Overlay(super::overlays::Ov::Changed),
    Section::Visuals,
    Section::Panels,
    Section::Panel(PanelId::Readout),
    Section::Panel(PanelId::Dial),
    Section::Panel(PanelId::Drawer),
    Section::Panel(PanelId::Frames),
    Section::Panel(PanelId::Engines),
    Section::Panel(PanelId::Probe),
    Section::Panel(PanelId::Console),
    Section::Panel(PanelId::Log),
  ];
  /// The page a panel's settings are on: the boards' that of the visuals they are of; a window opened over the board for a while has none of its own.
  pub fn of_panel(id: PanelId) -> Section {
    match id {
      PanelId::Boards => Section::Visuals,
      id if id.is_window() => Section::Panels,
      id => Section::Panel(id),
    }
  }
  pub fn name(self) -> &'static str {
    match self {
      Section::Light => "Light",
      Section::Colours => "Colours",
      Section::Scale => "Scale",
      Section::Frames => "Frame rate",
      Section::Screen => "Fullscreen and screensaver",
      Section::Keys => "Keys",
      Section::Look => "Look and dressing",
      Section::Arrangements => "Arrangements",
      Section::Files => "Files and folders",
      Section::Engines => "Run",
      Section::Overlays => "Overlays",
      Section::Overlay(o) => o.builtin_name(),
      Section::Visuals => "Visuals",
      Section::Panels => "Panels",
      Section::Panel(PanelId::Drawer) => "Drawer",
      Section::Panel(PanelId::Probe) => "Probe",
      Section::Panel(PanelId::Console) => "Console",
      Section::Panel(p) => p.name(),
    }
  }
}

/// A field of a setting, with its value.
#[derive(Clone, Debug, PartialEq)]
pub enum Field {
  Switch(bool),
  Number {
    value: f32,
    min: f32,
    max: f32,
    step: f32,
    unit: &'static str,
  },
  /// a switch a state of the rule
  States(Vec<bool>),
  Choice {
    index: usize,
    options: Vec<String>,
  },
  /// the frames a second on a scale of equal ratios, with what they cost along it (`view.cap`, `view.cap-cost`); its value, the
  /// place on the scale
  Rate(rate::RateScale),
  /// the key a command is on (`own.keys`)
  Key(KeyField),
  Colour(Rgb),
  /// an arrangement as a small window, or the place for one more (`own.layout`)
  Tile(Tile),
  Text(String),
  /// words that are read and not set
  Words(String),
  Button,
  /// a line that says something and changes nothing
  Note,
}

/// A setting as the window shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
  pub name: String,
  pub about: String,
  pub field: Field,
  /// whether it can be changed now, and if not why
  pub enabled: Result<(), String>,
  /// what a text says while it is empty
  pub empty: &'static str,
  /// the head it stands under, with those before and after it of the same
  pub group: &'static str,
  /// the shipped value in words, where it is changed from it: it can be put back alone
  /// ([`Value::Shipped`])
  pub shipped: Option<String>,
  /// the shipped value itself, where it has one: marked on its scale
  pub was: Option<Field>,
  /// its icon, one of the kit's
  pub icon: Option<&'static str>,
  /// the ends of its range in words, where they are more than figures
  pub ends: Option<(&'static str, &'static str)>,
  /// what it is called among its group, where its name says the group too
  pub short: Option<&'static str>,
  /// what is written on its button, where that is not its name
  pub press: &'static str,
  /// of a line of words: it says what came of the settings, not what there is to know of the place
  pub said: bool,
  /// of a line of words: it says what stands in the way
  pub warns: bool,
  /// it is set as the hand lets go of it: it moves what the hand is on
  pub let_go: bool,
  /// the switch of its page it hangs on, by its name: with that one off it cannot be set, and a wire under the page says so
  pub needs: Option<&'static str>,
}

impl Setting {
  pub(crate) fn new(name: impl Into<String>, about: impl Into<String>, field: Field) -> Setting {
    Setting { name: name.into(), about: about.into(), field, enabled: Ok(()), empty: "(as shipped)", group: "", shipped: None, was: None, icon: None, ends: None, short: None, press: "", said: false, warns: false, let_go: false, needs: None }
  }
  /// What it is called on its page.
  pub fn title(&self) -> &str {
    self.short.unwrap_or(&self.name)
  }
  pub(crate) fn short(mut self, short: &'static str) -> Setting {
    self.short = Some(short);
    self
  }
  pub(crate) fn press(mut self, words: &'static str) -> Setting {
    self.press = words;
    self
  }
  pub(crate) fn said(mut self) -> Setting {
    self.said = true;
    self
  }
  pub(crate) fn warns(mut self) -> Setting {
    self.warns = true;
    self
  }
  pub(crate) fn let_go(mut self) -> Setting {
    self.let_go = true;
    self
  }
  /// Whether it is set here, and not only read.
  pub fn sets(&self) -> bool {
    !matches!(self.field, Field::Note | Field::Words(_))
  }
  pub(crate) fn icon(mut self, icon: &'static str) -> Setting {
    self.icon = Some(icon);
    self
  }
  pub(crate) fn ends(mut self, from: &'static str, to: &'static str) -> Setting {
    self.ends = Some((from, to));
    self
  }
  /// It stands under this head.
  pub(crate) fn in_group(mut self, g: &'static str) -> Setting {
    self.group = g;
    self
  }
  /// Its shipped value in words, where it is changed from it.
  pub(crate) fn changed_from(mut self, shipped: Option<String>) -> Setting {
    self.shipped = shipped;
    self
  }
  /// What it says where nothing is typed into it.
  pub(crate) fn where_empty(mut self, says: &'static str) -> Setting {
    self.empty = says;
    self
  }
  /// It hangs on the switch `of` its page, which is `on` or not.
  pub(crate) fn needs(mut self, of: &'static str, on: bool) -> Setting {
    self.needs = Some(of);
    let why = format!("{of} is off");
    self.unless((!on).then_some(&why))
  }
  pub(crate) fn unless(mut self, why: Option<&str>) -> Setting {
    if let Some(w) = why {
      self.enabled = Err(w.to_string());
    }
    self
  }
  /// A value a key at the field gives: Left or Right a step, Space or Enter the switch.
  pub fn step(&self, up: bool) -> Option<Value> {
    match &self.field {
      Field::Switch(_) => Some(Value::Bool(up)),
      Field::Number { value, min, max, step, .. } => Some(Value::Num((value + if up { *step } else { -*step }).clamp(*min, *max))),
      Field::Choice { index, options } => {
        let n = options.len().max(1);
        Some(Value::Index(if up { (index + 1) % n } else { (index + n - 1) % n }))
      }
      // (from one rate that holds the post to the next)
      Field::Rate(s) => s.next(up).map(Value::Num),
      _ => None,
    }
  }
}

/// The most of a choice's options that are all in sight: more are in a list, but for figures of one unit.
pub const IN_SIGHT: usize = 4;

/// The figures of a choice whose every option is one with the same unit ("60 a second", "1 minute" and "2 minutes"), and the unit.
pub fn figures(options: &[String]) -> Option<(Vec<&str>, &str)> {
  let parts: Vec<(&str, &str)> = options.iter().map(|o| o.split_once(' ').unwrap_or((o, ""))).collect();
  let unit = parts.iter().map(|p| p.1).max_by_key(|u| u.len())?;
  let one = |u: &str| u.trim_end_matches('s').to_string();
  let same = parts.iter().all(|(n, u)| n.starts_with(|c: char| c.is_ascii_digit()) && n.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',')) && one(u) == one(unit));
  (same && options.len() > 1).then(|| (parts.iter().map(|p| p.0).collect(), unit))
}

impl Field {
  /// Whether it is a choice from a list, which a press opens; else all there is to choose from is in sight.
  pub fn listed(&self) -> bool {
    matches!(self, Field::Choice { options, .. } if options.len() > IN_SIGHT && figures(options).is_none())
  }

  /// Its value in words, as the way back to it says it.
  pub fn words(&self, empty: &str) -> String {
    match self {
      Field::Switch(on) => if *on { "on" } else { "off" }.into(),
      Field::Number { value, unit, .. } => format!("{} {unit}", values::decimal(*value as f64, 2)).trim_end().to_string(),
      Field::States(v) => match v.iter().filter(|g| **g).count() {
        n if n == v.len() => "every state".into(),
        n => format!("{n} of {} states", v.len()),
      },
      Field::Choice { index, options } => options.get(*index).cloned().unwrap_or_default(),
      Field::Text(t) if t.is_empty() => empty.trim_matches(['(', ')']).to_string(),
      Field::Text(t) => t.clone(),
      Field::Rate(r) => r.name.clone(),
      Field::Key(k) if k.key.is_empty() => "none".into(),
      Field::Key(k) => k.key.clone(),
      Field::Colour(c) => c.to_string(),
      Field::Words(w) => w.clone(),
      Field::Button | Field::Note | Field::Tile(_) => String::new(),
    }
  }

  /// The value that gives it ([`App::set`]), where one does.
  fn value(&self) -> Option<Value> {
    Some(match self {
      Field::Switch(on) => Value::Bool(*on),
      Field::Number { value, .. } => Value::Num(*value),
      Field::Choice { index, .. } => Value::Index(*index),
      Field::Text(t) => Value::Text(t.clone()),
      Field::Key(k) => Value::Key(k.key.clone()),
      Field::Colour(c) => Value::Colour(*c),
      _ => return None,
    })
  }

  /// Whether it is as `o` is: of a number, as nearly as it is kept.
  pub(super) fn same(&self, o: &Field) -> bool {
    match (self, o) {
      (Field::Number { value: a, .. }, Field::Number { value: b, .. }) => (a - b).abs() <= 1e-4 * a.abs().max(1.0),
      (Field::Choice { index: a, .. }, Field::Choice { index: b, .. }) => a == b,
      (Field::Rate(a), Field::Rate(b)) => a.fps == b.fps,
      (Field::Key(a), Field::Key(b)) => a.key == b.key,
      (Field::Button | Field::Note | Field::Words(_), _) => true,
      (a, b) => a == b,
    }
  }
}

/// A value given to a setting.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
  Bool(bool),
  Num(f32),
  Index(usize),
  Text(String),
  /// a key as the key table writes one, or none (`""`)
  Key(String),
  Colour(Rgb),
  /// a state's switch turned over
  Toggle(u8),
  /// a button pressed
  Press,
  /// put back to the shipped value
  Shipped,
}

/// The engines' one setting (`run.leave-one`): its name, and what it does and costs. The cost is the
/// engine's bound from the thread counts (3 threads for 4, 15 for 16; implementation.md, "Raised threads"),
/// not a measurement: hence "up to" (`ghl::live::RaisedCap`).
pub const LEAVE_ONE: &str = "Leave one processor free for drawing";
/// The memo's limit (`run.memory`): its name, and what it does and costs.
pub const HOST_MEMORY: &str = "Memory for the engines' results";
pub const HOST_MEMORY_ABOUT: &str = "The most the recursion's memo of results takes of this computer's memory. Past it those least \
likely to be asked for again are dropped, and made again when they are: with less, a large or long-lived universe plays more \
slowly; with more, there is less for other programs. In force from the next step. The graphics card's memory has no setting: it takes what it needs.";
pub const LEAVE_ONE_ABOUT: &str = "The engines' raised threads are one fewer than the machine's logical processors, so that where every processor is busy a frame does not wait for one. Plain cells and the brute force lose a thread: up to a quarter slower on 4 processors, about a sixteenth on 16; the recursion alone loses nothing. It takes effect when a pattern is opened or read again.";

/// "Entry 3": the name of a group there can be any number of, made once and kept for as long as the program runs.
pub(super) fn numbered(what: &'static str, n: usize) -> &'static str {
  static MADE: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
  let name = format!("{what} {n}");
  let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
  match made.iter().find(|m| **m == name) {
    Some(m) => m,
    None => {
      let m: &'static str = Box::leak(name.into_boxed_str());
      made.push(m);
      m
    }
  }
}

/// On the screensaver's page: the order of chance; the first of the entries, the fields each of them has, and which of those takes it out.
pub(super) const SHUFFLE: usize = 1;
const SCREEN_FIRST: usize = 2;
const ENTRY_FIELDS: usize = 6;
pub(super) const OUT: usize = ENTRY_FIELDS - 1;

/// The first field of the `k`th entry on the screensaver's page, its pattern; after the last entry, one more.
pub(super) fn entry_at(k: usize) -> usize {
  SCREEN_FIRST + k * ENTRY_FIELDS
}

/// Which entry the `i`th setting of that page is of, and which of its fields.
pub(super) fn of_entry(i: usize) -> Option<(usize, usize)> {
  i.checked_sub(SCREEN_FIRST).map(|k| (k / ENTRY_FIELDS, k % ENTRY_FIELDS))
}

/// Whether the `i`th setting of the screensaver's page is an entry's pattern.
pub(super) fn names_a_pattern(i: usize) -> bool {
  of_entry(i).is_some_and(|(_, f)| f == 0)
}

impl App {
  /// A section's settings, as they are now, each marked where it is not as the program ships it.
  pub fn page(&self, s: Section) -> Vec<Setting> {
    let mut page = self.page_of(s, &self.settings);
    // (what a person kept under a name is nothing the program ships another of; and a list of folders has one way back, at its end)
    if matches!(s, Section::Arrangements | Section::Files) {
      return page;
    }
    let shipped = self.page_of(s, &self.shipped);
    for (i, st) in page.iter_mut().enumerate() {
      // (a list a person adds to is longer than the one shipped: of what is not in that, nothing was shipped)
      let Some(w) = shipped.get(i).filter(|w| w.name == st.name && w.sets() && w.field != Field::Button) else { continue };
      if st.shipped.is_none() && !st.field.same(&w.field) {
        st.shipped = Some(self.shipped_words(s, i, w));
      }
      st.was = Some(w.field.clone());
    }
    page
  }

  /// What the shipped value of a section's setting is called, where that is more than its figure.
  fn shipped_words(&self, s: Section, i: usize, w: &Setting) -> String {
    let words = w.field.words(w.empty);
    match (s, i) {
      (Section::Light, 1) => "on where the display is in HDR".into(),
      (Section::Light, 2) => format!("{words}, Windows' SDR white here"),
      (Section::Light, 3) => format!("{words}, the display's own"),
      (Section::Light, 7) => format!("{words}, as shipped"),
      _ => words,
    }
  }

  /// A section's settings as `st` has them, here and now.
  pub(super) fn page_of(&self, s: Section, st: &crate::settings::Settings) -> Vec<Setting> {
    let l = &st.light;
    match s {
      Section::Light => {
        let hdr = l.hdr && self.display.hdr;
        let states = self.doc.rule.states() as usize;
        let (paper, peak) = (self.paper_of(l), self.peak_of(l));
        let (display, changed) = ("The display", "What changed");
        vec![
          Setting::new("This display", self.display.describe(), Field::Note).icon("sun"),
          Setting::new(HDR, "Which swapchain the window has; nothing at or under paper white changes appearance", Field::Switch(hdr))
            .icon("sun")
            .in_group(display)
            .unless((!self.display.hdr).then_some("the display is not in HDR")),
          Setting::new(
            "Paper white",
            "Everything that is not lit, together",
            Field::Number { value: paper, min: light::PAPER.0, max: light::PAPER.1, step: light::PAPER_STEP, unit: "nits" },
          )
          .icon("sunrise")
          .in_group(display)
          .needs(HDR, hdr),
          Setting::new("Peak", "The ceiling of every lit thing", Field::Number { value: peak, min: paper, max: self.display.peak.min(light::MAX_PEAK).max(paper), step: 50.0, unit: "nits" })
            .icon("arrow-up-to-line")
            .ends("paper white", "")
            .in_group(display)
            .needs(HDR, hdr),
          Setting::new(
            "Mean limit",
            "The scale applied to a frame that is bright all over",
            Field::Number { value: l.mean, min: light::MEAN.0, max: light::MEAN.1, step: 50.0, unit: "nits" },
          )
          .icon("thermometer-sun")
          .in_group(display),
          Setting::new("Light what changed", "A cell glows five times as bright in the frame it changed", Field::Switch(l.afterglow)).icon("lightbulb").in_group(changed).needs(HDR, hdr),
          Setting::new(
            "Fall",
            "How long a cell that changed takes to fall back to paper white",
            Field::Number { value: l.fall, min: light::FALL.0, max: light::FALL.1, step: 0.05, unit: "s" },
          )
          .in_group(changed),
          Setting::new("Which states glow", "Whether a cell that changes into a state glows", Field::States((0..states.min(256)).map(|s| self.glows_in(l, s as u8)).collect()))
            .icon("list-checks")
            .in_group(changed),
          Setting::new("Sparks", "A cell that changed gives off a spark that drifts off it and fades", Field::Switch(l.sparks)).icon("star-north").in_group(changed),
          Setting::new(
            "Keep large areas from flashing",
            "Where a quarter of the viewport would flash more than three times a second, what changed is drawn at its own light",
            Field::Switch(l.flash_guard),
          )
          .icon("zap-off")
          .in_group(changed),
          Setting::new("Test card", "Steps from 100 to 1000 nits, and where the display clips", Field::Switch(self.card)).icon("monitor-check").in_group("The test card"),
        ]
      }
      Section::Scale => vec![
        Setting::new("The lattice", "Lines between the cells from four pixels a cell, heavier every ten, as Golly draws its grid", Field::Switch(st.scale.grid)),
        Setting::new("Each state's icon", "From sixteen pixels a cell, a cell of a rule that has icons is drawn with its state's icon", Field::Switch(st.scale.icons)),
        Setting::new(
          "Blend the generations within a frame",
          "Up to 64 generations a frame on plain cells, a cell shows the states it held, each by the square root of its share",
          Field::Switch(st.scale.blend),
        ),
      ],
      Section::Frames => self.rates_page(),
      Section::Colours => self.colours_page(st),
      Section::Keys => self.keys_page(st),
      Section::Look => self.look_page(st),
      Section::Arrangements => self.arrangements_page(st),
      Section::Files => self.files_page(st),
      Section::Screen => {
        let sc = &st.screen;
        let mut options = vec!["the one the window is on".to_string()];
        options.extend(self.display.all.iter().cloned());
        let index = sc.display.as_ref().and_then(|d| options.iter().position(|o| o == d)).unwrap_or(0);
        let mut v = vec![
          Setting::new("Display", "The display fullscreen and the screensaver open on", Field::Choice { index, options }).in_group("How it plays").icon("monitor-play"),
          Setting::new("Shuffle", "The entries play in an order of chance, not in their own", Field::Switch(sc.shuffle)).in_group("How it plays").icon("dices"),
        ];
        let views: Vec<String> = EntryView::CHOICES.iter().map(|c| c.name()).collect();
        let entries = sc.entries();
        for (i, e) in entries.iter().enumerate() {
          let n = i + 1;
          let group = numbered("Entry", n);
          let mut put = |s: Setting, short: &'static str| v.push(s.short(short).in_group(group));
          put(
            Setting::new(
              format!("{n}: pattern"),
              "A path, in the library or anywhere, or a soup: soup 512 B3/S23 7; empty, the 8-bit counter",
              Field::Text(e.pattern.clone()),
            )
            .where_empty("the 8-bit counter"),
            "Pattern",
          );
          put(
            Setting::new(format!("{n}: speed"), "As the palette takes one: 4,096; 2^10 a frame; max; empty, the tick sixteen times a second", Field::Text(e.speed.clone()))
              .where_empty("the pattern's tick, or 64 generations a second"),
            "Speed",
          );
          put(
            Setting::new(
              format!("{n}: view"),
              "Fitted, following what moves, or a view kept for the pattern",
              Field::Choice { index: EntryView::CHOICES.iter().position(|c| *c == e.view).unwrap_or(0), options: views.clone() },
            ),
            "View",
          );
          put(Setting::new(format!("{n}: visuals"), self.show_words(&e.visuals), Field::Text(e.visuals.clone())).where_empty("none"), "Visuals");
          put(
            Setting::new(
              format!("{n}: minutes"),
              "How long it plays, unless it settles first",
              Field::Number { value: e.minutes as f32, min: 1.0, max: 240.0, step: 1.0, unit: "min" },
            ),
            "Minutes",
          );
          put(
            Setting::new(format!("{n}: remove"), "Take the entry off the list", Field::Button).press("Remove").unless((entries.len() <= 1).then_some("the list keeps one entry")),
            "The entry",
          );
        }
        v.push(
          Setting::new("Add the open pattern", "A new entry: the pattern on screen, at its speed, fitted, for ten minutes", Field::Button)
            .press("Add it")
            .icon("bookmark-plus")
            .in_group("Another entry"),
        );
        v.push(
          Setting::new("Windows' own screensaver", "The program copied to %LOCALAPPDATA%\\ghl as GHL.scr, and Windows' settings opened at it: how soon it starts is set there", Field::Button)
            .press("Install it")
            .icon("monitor-check")
            .in_group("Windows")
            .unless(self.installs.then_some("it is being copied")),
        );
        v
      }
      Section::Engines => {
        let on = st.engines.leave_one;
        // a session reads its cap once, when it is made: until then the one open keeps its own
        let open_now = match (st.engines.raised_cap() == self.raised_cap, on) {
          (true, _) => "",
          (false, true) => " The one open now plays without it.",
          (false, false) => " The one open now still plays with it.",
        };
        let shipped = ghl::Config::default().host_memory_limit >> 20;
        let options: Vec<String> = crate::settings::HOST_MEMORY_MB
          .iter()
          .map(|&mb| {
            let size = if mb >= 1024 { format!("{} GB", mb / 1024) } else { format!("{mb} MB") };
            match (mb == shipped, mb == 512) {
              (true, _) => format!("{size}, as shipped"),
              (_, true) => format!("{size}, as Golly has it"),
              _ => size,
            }
          })
          .collect();
        let mb = st.engines.host_memory_mb.unwrap_or(shipped);
        let index = crate::settings::HOST_MEMORY_MB.iter().position(|&m| m >= mb).unwrap_or(crate::settings::HOST_MEMORY_MB.len() - 1);
        vec![
          Setting::new(LEAVE_ONE, format!("{LEAVE_ONE_ABOUT}{open_now}"), Field::Switch(on)).icon("cpu"),
          Setting::new(HOST_MEMORY, HOST_MEMORY_ABOUT, Field::Choice { index, options }).icon("database"),
        ]
      }
      Section::Panel(PanelId::Readout) => vec![
        Setting::new("The tick count beside the generation", "", Field::Switch(st.readout.ticks)),
        Setting::new("The population in the pattern's line", "", Field::Switch(st.readout.population)),
      ],
      Section::Panel(PanelId::Drawer) => vec![Setting::new("Each file's rule at the right", "", Field::Switch(st.drawer.rules))],
      Section::Overlays => self.overlays_page(st),
      Section::Overlay(o) => self.overlay_page(o, st),
      Section::Visuals => self.boards_page(),
      Section::Panels => {
        let index = match st.panels.overlap {
          crate::board::Overlap::Overlap => 0,
          crate::board::Overlap::GiveWay => 1,
        };
        vec![Setting::new(
          OVERLAP,
          "Both stay, the one handled last in front; or the one handled longer ago gives way, minimized to its head, or closed where even its head would be covered",
          Field::Choice { index, options: OVERLAP_CHOICES.iter().map(|c| c.to_string()).collect() },
        )]
      }
      Section::Panel(p) => self.instrument_page(p, st),
    }
  }

  /// A setting as the program ships it. (One that follows something else, the display, follows it again.)
  fn as_shipped(&mut self, s: Section, i: usize, was: Option<Field>) {
    let rule = self.doc.rule.name().to_string();
    match (s, i) {
      (Section::Light, 2) => self.settings.light.paper = None,
      (Section::Light, 3) => self.settings.light.peak = None,
      (Section::Light, 7) => drop(self.settings.light.dark_states.remove(&rule)),
      (Section::Files, _) => self.folders_as_shipped(i),
      (Section::Engines, 1) => {
        let mut to = self.settings.clone();
        to.engines.host_memory_mb = None;
        self.settings_given(&to);
      }
      _ => {
        if let Some(v) = was.as_ref().and_then(Field::value) {
          self.given(s, i, v);
        }
      }
    }
    self.chrome_dirty = true;
  }

  /// Every setting the settings window shows as `to` has it, and what hangs on those that are others now done, as each does it by itself
  /// ([`App::set`]).
  pub(super) fn settings_given(&mut self, to: &crate::settings::Settings) {
    let was = self.settings.clone();
    self.settings.take_declared(to);
    let now = &self.settings;
    if now.scale.blend != was.scale.blend {
      self.session.set_blend(now.scale.blend);
    }
    if now.keys != was.keys {
      self.keys_changed();
    }
    if self.settings.palettes != was.palettes {
      self.colours_changed();
    }
    if self.settings.folders != was.folders {
      self.folders_changed(&was.folders);
    }
    if self.settings.theme.size != was.theme.size {
      self.sized();
    }
    let now = &self.settings;
    if now.probe.race_pause_ms != was.probe.race_pause_ms {
      self.session.set_race_pause(now.probe.race_pause_ms.map(|ms| Duration::from_micros((ms * 1e3).round() as u64)));
    }
    if now.engines.host_memory_mb != was.engines.host_memory_mb {
      let limit = now.engines.host_memory(ghl::Config::default().host_memory_limit);
      self.session.set_host_memory_limit(limit);
      self.engines.host_memory_limit = limit;
    }
    if now.overlays != was.overlays {
      let own = now.overlays.own.len();
      self.overlays.list.retain(|o| !matches!(o.ov, super::overlays::Ov::Own(k) if k as usize >= own));
      for o in &mut self.overlays.list {
        o.strength = now.overlays.style(o.ov).fill;
      }
      self.overlays_changed();
    }
    let minutes = self.settings.vis.lengths_minutes;
    if minutes != was.vis.lengths_minutes {
      self.set_lengths_minutes(minutes);
    }
    self.pace_session();
    self.relayout();
    self.chrome_dirty = true;
  }

  /// A setting given a value; a setting that cannot change now is left as it is.
  pub fn set(&mut self, s: Section, i: usize, v: Value) {
    let Some(setting) = self.page(s).get(i).cloned() else { return };
    // (one that cannot change now can still be put back)
    if v != Value::Shipped {
      if let Err(why) = setting.enabled {
        self.refuse(Refusal::NotDone { tag: "Not changed", what: setting.name, why, next: "See to that first".into() });
        return;
      }
    }
    // (the visuals and the frames' rate have their own way back)
    if v == Value::Shipped && !matches!(s, Section::Frames | Section::Panel(PanelId::Vis(_))) {
      self.as_shipped(s, i, setting.was);
      return;
    }
    self.given(s, i, v);
  }

  /// A setting given a value of its own kind, whether a person can change it now or not.
  fn given(&mut self, s: Section, i: usize, v: Value) {
    let num = |v: &Value| if let Value::Num(n) = v { Some(*n) } else { None };
    let on = |v: &Value| if let Value::Bool(b) = v { Some(*b) } else { None };
    self.chrome_dirty = true;
    match s {
      Section::Light => {
        let l = &mut self.settings.light;
        match (i, &v) {
          (1, _) => {
            if let Some(b) = on(&v) {
              l.hdr = b;
            }
          }
          (2, _) => {
            if let Some(n) = num(&v) {
              l.paper = Some(n.clamp(light::PAPER.0, light::PAPER.1));
            }
          }
          (3, _) => {
            if let Some(n) = num(&v) {
              l.peak = Some(n);
            }
          }
          (4, _) => {
            if let Some(n) = num(&v) {
              l.mean = n.clamp(light::MEAN.0, light::MEAN.1);
            }
          }
          (5, _) => {
            if let Some(b) = on(&v) {
              l.afterglow = b;
            }
          }
          (6, _) => {
            if let Some(n) = num(&v) {
              l.fall = ((n * 100.0).round() / 100.0).clamp(light::FALL.0, light::FALL.1);
            }
          }
          (7, Value::Toggle(st)) => {
            let rule = self.doc.rule.name().to_string();
            let d = l.dark_states.entry(rule.clone()).or_default();
            if let Some(p) = d.iter().position(|x| x == st) {
              d.remove(p);
            } else {
              d.push(*st);
              d.sort_unstable();
            }
            if d.is_empty() {
              l.dark_states.remove(&rule);
            }
          }
          (8, _) => {
            if let Some(b) = on(&v) {
              l.sparks = b;
            }
          }
          (9, _) => {
            if let Some(b) = on(&v) {
              l.flash_guard = b;
            }
          }
          (10, _) => {
            if let Some(b) = on(&v) {
              self.show_card(b);
            }
          }
          _ => {}
        }
      }
      Section::Scale => match (i, on(&v)) {
        (0, Some(b)) => self.settings.scale.grid = b,
        (1, Some(b)) => self.settings.scale.icons = b,
        (2, Some(b)) => {
          self.settings.scale.blend = b;
          self.session.set_blend(b);
        }
        _ => {}
      },
      Section::Frames => self.set_rates_page(i, v),
      Section::Keys => {
        if let Value::Key(k) = v {
          self.give_key(i, &k);
        }
      }
      Section::Colours => {
        if let Value::Colour(c) = v {
          self.give_colour((i + 1) as u8, c);
        }
      }
      Section::Look => self.set_look_page(i, v),
      Section::Arrangements => self.set_arrangements_page(i, v),
      Section::Files => self.set_files_page(i, v),
      Section::Screen => self.set_screen(i, v),
      Section::Engines => {
        match (i, &v) {
          (0, _) => {
            if let Some(b) = on(&v) {
              self.settings.engines.leave_one = b;
            }
          }
          (1, Value::Index(k)) => {
            // in force in the session open now from its next step, and in every universe made
            // after
            let mb = crate::settings::HOST_MEMORY_MB[(*k).min(crate::settings::HOST_MEMORY_MB.len() - 1)];
            self.settings.engines.host_memory_mb = Some(mb);
            self.session.set_host_memory_limit(mb << 20);
            self.engines.host_memory_limit = mb << 20;
          }
          _ => {}
        }
      }
      Section::Overlays => self.set_overlays_page(i, v),
      Section::Overlay(o) => self.set_overlay_page(o, i, v),
      Section::Visuals => self.set_boards_page(i, v),
      Section::Panels => {
        if let (0, Value::Index(k)) = (i, v) {
          self.settings.panels.overlap = if k == 0 { crate::board::Overlap::Overlap } else { crate::board::Overlap::GiveWay };
          self.relayout();
        }
      }
      Section::Panel(p @ (PanelId::Readout | PanelId::Drawer)) => {
        let Some(b) = on(&v) else { return };
        match (p, i) {
          (PanelId::Readout, 0) => self.settings.readout.ticks = b,
          (PanelId::Readout, 1) => self.settings.readout.population = b,
          (PanelId::Drawer, 0) => self.settings.drawer.rules = b,
          _ => {}
        }
      }
      Section::Panel(p) => self.set_instrument_page(p, i, v),
    }
  }

  fn set_screen(&mut self, i: usize, v: Value) {
    let sc = &mut self.settings.screen;
    let n = sc.entries().len();
    if i == 0 {
      if let Value::Index(k) = v {
        sc.display = if k == 0 { None } else { self.display.all.get(k - 1).cloned() };
      }
      return;
    }
    if i == SHUFFLE {
      if let Value::Bool(b) = v {
        sc.shuffle = b;
      }
      return;
    }
    if i == entry_at(n) + 1 {
      // the program made Windows' screensaver
      self.installs = true;
      self.requests.push(Request::Install);
      return;
    }
    if i == entry_at(n) {
      // the open pattern, as an entry
      if sc.playlist.is_empty() {
        sc.playlist = sc.entries();
      }
      let pattern = match (&self.doc.soup, &self.doc.path) {
        (Some((size, seed)), _) => format!("soup {} {} {seed}", values::soup_size(*size), self.doc.rule.name()),
        (None, Some(p)) => p.display().to_string(),
        _ => String::new(),
      };
      let speed = match self.asked {
        Asked::PerSecond(e) if e >= 0 => values::group(1u64 << e),
        Asked::PerSecond(e) => format!("1/{}", 1u64 << (-e).min(62)),
        Asked::Stride(k) => format!("2^{k} a frame"),
        Asked::Max => "max".into(),
      };
      sc.playlist.push(Entry { pattern, speed, ..Entry::default() });
      return;
    }
    let Some((k, f)) = of_entry(i) else { return };
    if sc.playlist.is_empty() {
      sc.playlist = sc.entries();
    }
    if f == OUT {
      if sc.playlist.len() > 1 && k < sc.playlist.len() {
        sc.playlist.remove(k);
      }
      return;
    }
    let boards = &self.settings.vis.boards;
    let Some(e) = sc.playlist.get_mut(k) else { return };
    match (f, v) {
      (0, Value::Text(t)) => e.pattern = t,
      (1, Value::Text(t)) => e.speed = t,
      (2, Value::Index(c)) => e.view = EntryView::CHOICES[c.min(EntryView::CHOICES.len() - 1)],
      // (its names in full, where each is one; else as it was typed, the page says which is not)
      (3, Value::Text(t)) => {
        let n = super::vis_open::visuals_named(boards, &t);
        e.visuals = if n.unknown.is_empty() { n.text } else { t };
      }
      (4, Value::Num(n)) => e.minutes = (n.round() as u32).clamp(1, 240),
      _ => {}
    }
  }
}
