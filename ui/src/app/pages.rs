//! The settings window's pages, declared as data (ui/spec.html, Making it one's own: settings are
//! declared, not drawn): each setting a name, what it changes, a kind of field and its value. The
//! window's sections, its keys and the tests are made from the declarations.

use super::*;
use crate::settings::{Entry, EntryView};

/// The setting of what two panels do where they come to overlap, and its choices.
pub const OVERLAP: &str = "Where panels overlap";
pub const OVERLAP_CHOICES: [&str; 2] = ["Both stay, the last handled in front", "The one handled longer ago gives way"];

/// A section of the settings window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
  Light,
  Scale,
  /// how many frames a second a run is drawn with, and what they cost it
  Frames,
  Screen,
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

impl Section {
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
  pub const ALL: [Section; 23] = [
    Section::Light,
    Section::Scale,
    Section::Frames,
    Section::Screen,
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
  pub fn name(self) -> &'static str {
    match self {
      Section::Light => "Light",
      Section::Scale => "Scale",
      Section::Frames => "Frame rate",
      Section::Screen => "Fullscreen and screensaver",
      Section::Engines => "Engines",
      Section::Overlays => "Overlays",
      Section::Overlay(o) => match o {
        super::overlays::Ov::Bbox => "Overlays: box of the live cells",
        super::overlays::Ov::Tiles => "Overlays: tiles and strips",
        super::overlays::Ov::Events => "Overlays: events",
        super::overlays::Ov::Nodes => "Overlays: nodes by ID",
        super::overlays::Ov::Gpu => "Overlays: the GPU's grid",
        super::overlays::Ov::Outcomes => "Overlays: hit or missed",
        super::overlays::Ov::Changed => "Overlays: changed cells",
        super::overlays::Ov::Epoch => "Overlays: epoch",
        super::overlays::Ov::Cone => "Overlays: light cone",
        _ => "Overlays: one's own",
      },
      Section::Visuals => "Visuals",
      Section::Panels => "Panels",
      // (the engines' panel beside the engines' own section)
      Section::Panel(PanelId::Engines) => "The engines' panel",
      Section::Panel(PanelId::Console) => "The console",
      Section::Panel(PanelId::Log) => "The engines' log",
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
  Text(String),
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
}

impl Setting {
  pub(crate) fn new(name: impl Into<String>, about: impl Into<String>, field: Field) -> Setting {
    Setting { name: name.into(), about: about.into(), field, enabled: Ok(()), empty: "(as shipped)", group: "", shipped: None }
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

/// A value given to a setting.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
  Bool(bool),
  Num(f32),
  Index(usize),
  Text(String),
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
pub const HOST_MEMORY_ABOUT: &str = "The most the recursion's memo of results takes of this computer's memory. Above it the results \
least likely to be asked for again are dropped, and made again if they are (a reclaim, while the generation stands still): \
less memory plays a large or long-lived universe more slowly, more leaves less for other programs. Plain cells hold the \
state only while their tiles fit a share of it. The graphics card's memory has no setting: it takes what it needs and gives \
the state to the processor where the card has no more. A change is in force from the next step.";
pub const LEAVE_ONE_ABOUT: &str = "The engines' raised threads are one fewer than the machine's logical processors, so that where every processor is busy a frame does not wait for one. Plain cells and the brute force lose a thread: up to a quarter slower on 4 processors, about a sixteenth on 16; the recursion alone loses nothing. It takes effect when a pattern is opened or read again.";

/// The fields an entry of the playlist has, and the first of the entries.
const ENTRY_FIELDS: usize = 6;
const SCREEN_FIRST: usize = 2;

impl App {
  /// A section's settings, as they are now.
  pub fn page(&self, s: Section) -> Vec<Setting> {
    let l = &self.settings.light;
    match s {
      Section::Light => {
        let hdr = self.levels().hdr;
        let no_hdr = (!hdr).then_some("HDR output is off");
        let states = self.doc.rule.states() as usize;
        vec![
          Setting::new(self.display.describe(), "", Field::Note),
          Setting::new("HDR output", "Which swapchain the window has; nothing at or under paper white changes appearance", Field::Switch(hdr))
            .unless((!self.display.hdr).then_some("the display is not in HDR")),
          Setting::new(
            "Paper white",
            "Everything that is not lit, together",
            Field::Number { value: self.paper(), min: light::PAPER.0, max: light::PAPER.1, step: light::PAPER_STEP, unit: "nits" },
          )
          .unless(no_hdr),
          Setting::new("Peak", "The ceiling of every lit thing", Field::Number { value: self.peak(), min: self.paper(), max: self.peak_max(), step: 50.0, unit: "nits" })
            .unless(no_hdr),
          Setting::new(
            "Mean limit",
            "The scale applied to a frame that is bright all over",
            Field::Number { value: l.mean, min: light::MEAN.0, max: light::MEAN.1, step: 50.0, unit: "nits" },
          ),
          Setting::new("Light what changed", "A cell glows five times as bright in the frame it changed", Field::Switch(l.afterglow)).unless(no_hdr),
          Setting::new(
            "Fall",
            "How long a cell that changed takes to fall back to paper white",
            Field::Number { value: l.fall, min: light::FALL.0, max: light::FALL.1, step: 0.05, unit: "s" },
          ),
          Setting::new("Which states glow", "Whether a cell that changes into a state glows", Field::States((0..states.min(256)).map(|s| self.glows(s as u8)).collect())),
          Setting::new(
            "Glow",
            "Line work, plates and numbers spread light onto what is around them; the cells never",
            Field::Number { value: l.glow, min: 0.0, max: light::GLOW_MAX, step: 0.2, unit: "×" },
          ),
          Setting::new("Halo", "A soft light of the holo blue around the line work, plates, words and numbers; the cells never", Field::Switch(l.halo)),
          Setting::new("Ground", "Empty cells and the space past the pattern on a ramp of deep navy, as the drawings have it; off, pure black", Field::Switch(l.ground)),
          Setting::new("Sparks", "A cell that changed gives off a spark that drifts off it and fades", Field::Switch(l.sparks)),
          Setting::new(
            "Keep large areas from flashing",
            "Where a quarter of the viewport would flash more than three times a second, what changed is drawn at its own light",
            Field::Switch(l.flash_guard),
          ),
          Setting::new("Test card", "Steps from 100 to 1000 nits, and where the display clips", Field::Switch(self.card)),
        ]
      }
      Section::Scale => vec![
        Setting::new("The lattice", "Lines between the cells from four pixels a cell, heavier every ten, as Golly draws its grid; under that, a cross at the corners of the tiles", Field::Switch(self.settings.scale.grid)),
        Setting::new("Each state's icon", "From sixteen pixels a cell, a cell of a rule that has icons is drawn with its state's icon", Field::Switch(self.settings.scale.icons)),
        Setting::new(
          "Blend the generations within a frame",
          "Up to 64 generations a frame on plain cells, a cell shows the states it held, each by the square root of its share",
          Field::Switch(self.settings.scale.blend),
        ),
      ],
      Section::Frames => self.rates_page(),
      Section::Screen => {
        let sc = &self.settings.screen;
        let mut options = vec!["the one the window is on".to_string()];
        options.extend(self.display.all.iter().cloned());
        let index = sc.display.as_ref().and_then(|d| options.iter().position(|o| o == d)).unwrap_or(0);
        let mut v = vec![
          Setting::new("Display", "The display fullscreen and the screensaver open on", Field::Choice { index, options }),
          Setting::new("Shuffle", "The entries play in an order of chance, not in their own", Field::Switch(sc.shuffle)),
        ];
        let views: Vec<String> = EntryView::CHOICES.iter().map(|c| c.name()).collect();
        let entries = sc.entries();
        for (i, e) in entries.iter().enumerate() {
          let n = i + 1;
          v.push(Setting::new(
            format!("{n}: pattern"),
            "A path, in the library or anywhere, or a soup: soup 512 B3/S23 7; empty, the 8-bit counter",
            Field::Text(e.pattern.clone()),
          ).where_empty("the 8-bit counter"));
          v.push(
            Setting::new(format!("{n}: speed"), "As the palette takes one: 4,096; 2^10 a frame; max; empty, the tick sixteen times a second", Field::Text(e.speed.clone()))
              .where_empty("the pattern's tick, or 64 generations a second"),
          );
          v.push(Setting::new(
            format!("{n}: view"),
            "Fitted, following what moves, or a view kept for the pattern",
            Field::Choice { index: EntryView::CHOICES.iter().position(|c| *c == e.view).unwrap_or(0), options: views.clone() },
          ));
          v.push(Setting::new(format!("{n}: visuals"), self.show_words(&e.visuals), Field::Text(e.visuals.clone())).where_empty("none"));
          v.push(Setting::new(
            format!("{n}: minutes"),
            "How long it plays, unless it settles first",
            Field::Number { value: e.minutes as f32, min: 1.0, max: 240.0, step: 1.0, unit: "min" },
          ));
          v.push(Setting::new(format!("{n}: remove"), "Take the entry off the list", Field::Button).unless((entries.len() <= 1).then_some("the list keeps one entry")));
        }
        v.push(Setting::new("Add the open pattern", "A new entry: the pattern on screen, at its speed, fitted, for ten minutes", Field::Button));
        v
      }
      Section::Engines => {
        let on = self.settings.engines.leave_one;
        // a session reads its cap once, when it is made: until then the one open keeps its own
        let open_now = match (self.settings.engines.raised_cap() == self.raised_cap, on) {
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
        let mb = self.settings.engines.host_memory_mb.unwrap_or(shipped);
        let index = crate::settings::HOST_MEMORY_MB.iter().position(|&m| m >= mb).unwrap_or(crate::settings::HOST_MEMORY_MB.len() - 1);
        vec![Setting::new(LEAVE_ONE, format!("{LEAVE_ONE_ABOUT}{open_now}"), Field::Switch(on)), Setting::new(HOST_MEMORY, HOST_MEMORY_ABOUT, Field::Choice { index, options })]
      }
      Section::Panel(PanelId::Readout) => vec![
        Setting::new("The tick count beside the generation", "", Field::Switch(self.settings.readout.ticks)),
        Setting::new("The population in the pattern's line", "", Field::Switch(self.settings.readout.population)),
      ],
      Section::Panel(PanelId::Drawer) => vec![Setting::new("Each file's rule at the right", "", Field::Switch(self.settings.drawer.rules))],
      Section::Overlays => self.overlays_page(),
      Section::Overlay(o) => self.overlay_page(o),
      Section::Visuals => self.boards_page(),
      Section::Panels => {
        let index = match self.settings.panels.overlap {
          crate::board::Overlap::Overlap => 0,
          crate::board::Overlap::GiveWay => 1,
        };
        vec![Setting::new(
          OVERLAP,
          "Both stay, the one handled last in front; or the one handled longer ago gives way, minimized to its head, or closed where even its head would be covered",
          Field::Choice { index, options: OVERLAP_CHOICES.iter().map(|c| c.to_string()).collect() },
        )]
      }
      Section::Panel(p) => self.instrument_page(p),
    }
  }

  /// A setting given a value; a setting that cannot change now is left as it is.
  pub fn set(&mut self, s: Section, i: usize, v: Value) {
    let Some(setting) = self.page(s).get(i).cloned() else { return };
    if setting.enabled.is_err() {
      self.refuse(Refusal::Value { asked: setting.name.clone(), why: setting.enabled.err().unwrap_or_default() });
      return;
    }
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
            if let Some(n) = num(&v) {
              l.glow = ((n * 10.0).round() / 10.0).clamp(0.0, light::GLOW_MAX);
            }
          }
          (9, _) => {
            if let Some(b) = on(&v) {
              l.halo = b;
            }
          }
          (10, _) => {
            if let Some(b) = on(&v) {
              l.ground = b;
            }
          }
          (11, _) => {
            if let Some(b) = on(&v) {
              l.sparks = b;
            }
          }
          (12, _) => {
            if let Some(b) = on(&v) {
              l.flash_guard = b;
            }
          }
          (13, _) => {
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
    let page_len = self.page(Section::Screen).len();
    let sc = &mut self.settings.screen;
    if i == 0 {
      if let Value::Index(k) = v {
        sc.display = if k == 0 { None } else { self.display.all.get(k - 1).cloned() };
      }
      return;
    }
    if i == 1 {
      if let Value::Bool(b) = v {
        sc.shuffle = b;
      }
      return;
    }
    if i + 1 == page_len {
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
    let (k, f) = ((i - SCREEN_FIRST) / ENTRY_FIELDS, (i - SCREEN_FIRST) % ENTRY_FIELDS);
    if sc.playlist.is_empty() {
      sc.playlist = sc.entries();
    }
    if f == 5 {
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
