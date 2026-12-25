//! Keys and characters: where a key goes given what is open, the palette's line, hint letters,
//! the focus going round (ui/spec.html, Anatomy: Getting about; Palette and keys).

use super::*;
use crate::keys::{Mods, Outcome, Place};

/// Hint labels for `n` controls: single letters while they last, then pairs.
pub fn hint_labels(n: usize) -> Vec<String> {
  const L: &[u8] = b"asdfgjklqwertyuiopzxcvbnm";
  if n <= L.len() {
    return L[..n].iter().map(|&c| (c as char).to_string()).collect();
  }
  let mut v = Vec::with_capacity(n);
  'outer: for &a in L {
    for &b in L {
      v.push(format!("{}{}", a as char, b as char));
      if v.len() == n {
        break 'outer;
      }
    }
  }
  v
}

impl App {
  /// The place the keys go to, as the key table names places.
  pub fn place(&self) -> Place {
    if self.palette.is_some() || self.library.typing || self.settings_typing() || self.rules_typing() {
      Place::Text
    } else if self.settings_focused() {
      Place::Settings
    } else {
      self.place_of_focus()
    }
  }

  /// The same, of what lies under a text being typed: where the keys go once that is away.
  pub fn place_of_focus(&self) -> Place {
    match self.focus {
      // (in the clean view the panels are away: the keys are the universe's)
      Focus::Panel(id) if self.put_away(id) => Place::Viewport,
      Focus::Panel(PanelId::Vis(_)) => Place::Visual,
      Focus::Panel(PanelId::Settings) if self.settings_focused() => Place::Settings,
      Focus::Panel(_) => Place::Panel,
      Focus::Universe => Place::Viewport,
    }
  }

  pub(super) fn key(&mut self, p: Press) {
    if p.key == Key::Escape && p.mods == Mods::NONE {
      // (held, it backs out of one thing, not of all there is)
      if !p.repeat {
        self.escape();
      }
      return;
    }
    if self.moving.is_some() && self.move_key(p) {
      return;
    }
    if self.linking {
      self.linking = false;
      self.chrome_dirty = true;
      if let Some(d) = Dir::of(p.key) {
        self.link_side(d);
      }
      return;
    }
    if self.hints.is_some() {
      if let (Key::Char(c), false) = (p.key, p.mods.ctrl || p.mods.alt) {
        if c.is_ascii_alphabetic() {
          self.hint_letter(c);
          return;
        }
      }
    }
    if self.palette.is_some() && self.palette_key(p) {
      return;
    }
    if self.library.typing && self.drawer_key(p) {
      return;
    }
    if self.palette.is_none() && self.group.is_none() && self.settings_focused() && self.settings_key(p) {
      return;
    }
    if self.focus == Focus::Panel(PanelId::Drawer) && !self.put_away(PanelId::Drawer) && self.palette.is_none() && self.group.is_none() && self.drawer_nav(p) {
      return;
    }
    if self.palette.is_none() && self.group.is_none() && self.rules_typing() && self.rules_key(p) {
      return;
    }
    // (a visual's arrows go from mark to mark, and repeat while held as Windows repeats them)
    if self.palette.is_none() && self.visual_key(p) {
      return;
    }
    let place = self.place();
    let open = self.group;
    let found = match self.keymap.lookup(p, place, open) {
      Outcome::Action(hit) => Some((hit.action.to_string(), hit.arg)),
      Outcome::Open(g) => {
        self.group = Some(g);
        self.chrome_dirty = true;
        None
      }
      Outcome::Nothing => {
        if self.group.take().is_some() {
          self.chrome_dirty = true;
        }
        None
      }
    };
    if let Some((a, arg)) = found {
      self.group = None;
      if self.help && !p.repeat {
        self.key_hit = Some((p.key, self.now));
        self.chrome_dirty = true;
      }
      // a held arrow moves by time: Windows' own repeat of it is not a press
      if p.repeat && Dir::of(p.key).is_some() {
        return;
      }
      // in the clean view a key does what it does, and its name shows for a second
      if self.clean && self.saver.is_none() && a != "full.clean" {
        let label = self.keymap.row(&a).map_or(a.clone(), |r| r.label.trim_end_matches('…').to_string());
        self.key_shown = Some((label, self.now));
      }
      self.apply(Command::Act(a, arg));
    }
  }

  /// A key went down, or came up: the keys panel shows which are down.
  pub(super) fn note_down(&mut self, k: Key, down: bool) {
    let was = self.down.len();
    self.down.retain(|d| *d != k);
    if down {
      self.down.push(k);
    } else if self.down.len() == was {
      // (what came up is none that went down: Shift was let go of before it, and it had another name)
      self.down.clear();
    }
    self.chrome_dirty |= self.down.len() != was && (self.help || self.mods.alt || self.group.is_some());
  }

  /// Esc backs out of the innermost thing that is open. It never quits.
  pub fn escape(&mut self) {
    self.chrome_dirty = true;
    if self.group.take().is_some() || std::mem::take(&mut self.linking) || std::mem::take(&mut self.help) {
      return;
    }
    if self.aim.take().is_some() {
      // (the padlock still under the pointer's button locks nothing when it is let go)
      return;
    }
    if let Some(g) = self.drag.take() {
      // the panel back where it was taken; the pointer still held moves nothing
      self.settings.board = g.start;
      self.relayout();
      return;
    }
    if let Some((_, before)) = self.moving.take() {
      self.settings.board = before;
      self.relayout();
      return;
    }
    if self.palette.take().is_some() {
      return;
    }
    if self.hints.take().is_some() {
      return;
    }
    if self.library.typing {
      self.library.typing = false;
      return;
    }
    // (what is typed or asked in a window; then what shows this key in the message row; then the window)
    if self.settings_escape() || self.rules_escape() {
      return;
    }
    if let Some(o) = &self.opening {
      o.job.progress.stop();
      self.opening = None;
      self.message = Some(Message::Note(About::Stopped, "Opening stopped; the universe on screen is unchanged.".into()));
      return;
    }
    if self.long.is_some() {
      self.pause_long();
      return;
    }
    // (in the clean view there is no message row)
    if matches!(self.message, Some(Message::Refusal(_))) && !self.clean {
      self.message = None;
      return;
    }
    if self.settings_focused() {
      self.setting(super::settings_window::SettingCmd::Close(false));
      return;
    }
    if self.rules_typing() {
      self.close_panel(PanelId::Rules);
      return;
    }
    if self.saver.is_some() {
      self.stop_saver();
      return;
    }
    if self.clean {
      self.set_clean(false);
      return;
    }
    if self.message.take().is_some() {
      return;
    }
    if self.marks_escape() {
      return;
    }
    if self.cursor.is_some() && self.follow.is_none() {
      self.cursor = None;
    }
  }

  pub(super) fn text(&mut self, t: &str) {
    let t: String = t.chars().filter(|c| !c.is_control()).collect();
    if t.is_empty() {
      return;
    }
    if let Some(p) = &mut self.palette {
      p.text.insert(&t);
      p.selected = 0;
      self.chrome_dirty = true;
    } else if self.library.typing {
      self.library.filter.insert(&t);
      self.library.selected = 0;
      self.chrome_dirty = true;
    } else if self.settings_typing() {
      self.settings_text(&t);
    } else if self.rules_typing() {
      self.rules_text(&t);
    }
  }

  fn hint_letter(&mut self, c: char) {
    let typed = format!("{}{}", self.hints.clone().unwrap_or_default(), c);
    let labels = hint_labels(self.controls.len());
    if let Some(i) = labels.iter().position(|l| *l == typed) {
      self.apply(Command::Control(i));
    } else if labels.iter().any(|l| l.starts_with(&typed)) {
      self.hints = Some(typed);
    } else {
      self.hints = Some(String::new());
    }
    self.chrome_dirty = true;
  }

  /// The regions the focus goes round: the universe, then the panels on the board in its order, but
  /// for those a visual covers; in the clean view, the universe alone.
  pub fn regions(&self) -> Vec<Focus> {
    let mut v = vec![Focus::Universe];
    if self.clean {
      return v;
    }
    for b in &self.layout.panels {
      if b.shown.on_screen() && !self.hidden(b.id) {
        v.push(Focus::Panel(b.id));
      }
    }
    v
  }

  /// What wears the one focus mark on screen (`frame.focus`): the region the keys go to, its reticle or
  /// its bar; none while the palette has them, which has a mark of its own, nor where there is nothing but the
  /// universe to see.
  pub fn focus_mark(&self) -> Option<Focus> {
    (!self.clean && !self.card && self.palette.is_none()).then_some(self.focus)
  }

  /// The main window has the keyboard: the keys go to what had them in it, where they were last in a window of a panel's own.
  pub(super) fn keys_here(&mut self) {
    if let Focus::Panel(id) = self.focus {
      if self.in_own_window(id) {
        self.focus = Some(self.focus_here).filter(|f| self.regions().contains(f)).unwrap_or(Focus::Universe);
        self.library.typing = false;
        self.chrome_dirty = true;
      }
    }
  }

  /// Whether a panel is in a window of its own.
  pub(super) fn in_own_window(&self, id: PanelId) -> bool {
    self.settings.board.panel(id).shown == Shown::Undocked
  }

  pub(super) fn cycle_focus(&mut self, forward: bool) {
    // (a panel in a window of its own is all there is in it, and has the keyboard)
    if matches!(self.focus, Focus::Panel(id) if self.in_own_window(id)) {
      return;
    }
    let r = self.regions();
    let i = r.iter().position(|f| *f == self.focus).unwrap_or(0);
    let n = r.len();
    self.focus = r[if forward { (i + 1) % n } else { (i + n - 1) % n }];
    self.library.typing = false;
    self.chrome_dirty = true;
  }

  // ---- the palette ------------------------------------------------------------------------

  /// What an action asks for before it runs, if anything.
  pub fn asks(action: &str) -> Option<Ask> {
    Some(match action {
      "run.set-tick" | "run.step-n" | "run.goto" => Ask::Count,
      "run.stride" => Ask::Stride,
      "view.goto" => Ask::Cell,
      "file.open" => Ask::Path,
      "file.rule" => Ask::Rule,
      "file.soup" => Ask::Soup,
      "file.recent" => Ask::Recent,
      "light.peak" | "light.limit" => Ask::Nits,
      "light.glow" => Ask::Glow,
      "light.states" => Ask::States,
      "view.scale" => Ask::Scale,
      "view.frames" => Ask::Frames,
      "probe.engine" => Ask::Engine,
      "vis.find" => Ask::Visual,
      "vis.case" => Ask::Case,
      _ => return None,
    })
  }

  /// The palette's rows as they are now: commands that match, or the value's completions.
  pub fn palette_rows(&self) -> Vec<PaletteRow> {
    let Some(p) = &self.palette else { return Vec::new() };
    match &p.mode {
      palette::Mode::Commands => {
        let mut rows: Vec<(u32, usize, PaletteRow)> = self
          .keymap
          .rows
          .iter()
          .enumerate()
          .filter_map(|(i, r)| {
            let (s, lit) = palette::found(&p.text, &r.label)?;
            let first = p.first.iter().position(|a| *a == r.action).map_or(0, |_| 0);
            let s = if p.first.contains(&r.action) { first as u32 } else { s + 100 };
            let row = PaletteRow { lit, key: r.key.clone(), tag: Some(r.menu().to_string()), action: Some(r.action.clone()), ..PaletteRow::new(&r.label).icon(&r.icon).if_so(self.can(&r.action)) };
            Some((s, i, row))
          })
          .collect();
        rows.sort_by_key(|(s, i, _)| (*s, *i));
        rows.into_iter().map(|r| r.2).collect()
      }
      palette::Mode::Value { ask: Ask::Engine, .. } => self.engine_rows(&p.text),
      palette::Mode::Value { ask: Ask::Visual, .. } => self.visual_rows(&p.text),
      palette::Mode::Value { ask: Ask::Case, .. } => self.case_rows(&p.text),
      palette::Mode::Value { ask: Ask::Frames, .. } => self.rate_rows(&p.text),
      palette::Mode::Value { ask, .. } => self.completions(*ask, &p.text),
    }
  }

  /// The palette as it is drawn, while it is open.
  pub(super) fn palette_scene(&self) -> Option<palette::PaletteScene> {
    let p = self.palette.as_ref()?;
    let rows = self.palette_rows();
    let n = rows.len();
    let (ask, what, enter) = match &p.mode {
      palette::Mode::Commands => (None, format!("{n} of {} commands", self.keymap.rows.len()), Some("run it").filter(|_| n > 0)),
      palette::Mode::Value { action, ask } => {
        let label = self.keymap.row(action).map_or(action.as_str(), |r| r.label.trim_end_matches('…')).to_string();
        let (one, many, enter) = ask.rows();
        let what = if many.is_empty() { String::new() } else { format!("{} {}", values::group(n as u64), if n == 1 { one } else { many }) };
        let takes_a_row = matches!(ask, Ask::Recent | Ask::Engine | Ask::Visual);
        (Some((label, ask.prompt())), what, Some(enter).filter(|_| n > 0 || !takes_a_row))
      }
    };
    Some(palette::PaletteScene { ask, text: p.text.clone(), rows, selected: p.selected, what, enter })
  }

  fn completions(&self, ask: Ask, text: &str) -> Vec<PaletteRow> {
    match ask {
      Ask::Path => crate::files::complete(text)
        .into_iter()
        .take(200)
        .map(|c| {
          let size = (!c.dir).then(|| format!("{} KB", values::group(c.size.div_ceil(1024))));
          PaletteRow { mono: true, ..PaletteRow::new(c.name).icon(if c.dir { "folder" } else { "file" }).gives(c.path).tag(size) }
        })
        .collect(),
      Ask::Rule => {
        let t = text.trim().to_lowercase();
        let mut v: Vec<String> = patterns::NAMED.iter().map(|s| s.to_string()).collect();
        for d in &self.settings.rule_folders {
          for e in crate::files::list(d) {
            if matches!(patterns::kind(&e.path).0, patterns::Kind::Rule) {
              if let Some(stem) = e.path.file_stem() {
                v.push(stem.to_string_lossy().into_owned());
              }
            }
          }
        }
        v.sort();
        v.dedup();
        v.into_iter().filter(|n| n.to_lowercase().starts_with(&t)).take(200).map(|n| PaletteRow { mono: true, ..PaletteRow::new(&n).icon("file-code").gives(&n) }).collect()
      }
      Ask::Recent => self
        .settings
        .recent
        .iter()
        .enumerate()
        .filter(|(_, r)| palette::score(text, &r.path.display().to_string()).is_some())
        .map(|(i, r)| {
          let gone = (!crate::files::exists(&r.path)).then(|| "no longer on the disk".to_string());
          PaletteRow { mono: true, ..PaletteRow::new(r.path.display().to_string()).icon("file").gives(i.to_string()).tag(Some(r.rule.clone())).note(gone) }
        })
        .collect(),
      _ => Vec::new(),
    }
  }

  /// Open the palette for an action's value.
  pub(super) fn ask(&mut self, action: &str, ask: Ask) {
    let text = match ask {
      Ask::Path => self.settings.last_folder.as_ref().map(|f| format!("{}\\", f.display())).unwrap_or_default(),
      _ => String::new(),
    };
    self.palette = Some(Palette::value(action, ask, text));
    self.chrome_dirty = true;
  }

  fn palette_key(&mut self, p: Press) -> bool {
    let Some(pal) = self.palette.clone() else { return false };
    let rows = self.palette_rows();
    match (p.key, p.mods.ctrl) {
      (Key::Up, false) => {
        if let Some(q) = &mut self.palette {
          q.selected = q.selected.saturating_sub(1);
        }
      }
      (Key::Down, false) => {
        if let Some(q) = &mut self.palette {
          q.selected = (q.selected + 1).min(rows.len().saturating_sub(1));
        }
      }
      (Key::Tab, false) => {
        // completion: the chosen row, or what all rows share
        if let palette::Mode::Value { .. } = pal.mode {
          let vals: Vec<String> = rows.iter().filter_map(|r| r.value.clone()).collect();
          let pick = rows.get(pal.selected).and_then(|r| r.value.clone()).filter(|_| vals.len() == 1 || pal.selected > 0).unwrap_or_else(|| palette::common_prefix(&vals));
          if let Some(q) = &mut self.palette {
            if !pick.is_empty() && !matches!(q.mode, palette::Mode::Value { ask: Ask::Recent, .. }) {
              q.text.set(pick);
              q.selected = 0;
            }
          }
        }
      }
      (Key::Enter, false) => self.palette_enter(false),
      // Ctrl+O again on a path: Windows' own dialog
      (Key::Char('o'), true) if matches!(pal.mode, palette::Mode::Value { ask: Ask::Path, .. }) => {
        self.palette = None;
        self.requests.push(Request::FileDialog(self.settings.last_folder.clone()));
      }
      // the field's own keys and every other key without a modifier stay in the field
      _ => match self.edit(p) {
        super::typing::Keyed::Changed => {
          if let Some(q) = &mut self.palette {
            q.selected = 0;
          }
        }
        super::typing::Keyed::Moved => {}
        super::typing::Keyed::Not => return !self.leaves_a_field(p),
      },
    }
    self.chrome_dirty = true;
    true
  }

  /// Enter in the palette, or a row of it `pressed`: the chosen command runs, or the value is given.
  pub(super) fn palette_enter(&mut self, pressed: bool) {
    let Some(pal) = self.palette.clone() else { return };
    let rows = self.palette_rows();
    self.chrome_dirty = true;
    match pal.mode {
      palette::Mode::Commands => {
        let Some(row) = rows.get(pal.selected).or(rows.first()).cloned() else { return };
        let action = row.action.unwrap_or_default();
        self.palette = None;
        match Self::asks(&action) {
          Some(ask) if Self::later(&action).is_none() => self.ask(&action, ask),
          _ => self.apply(Command::Act(action, Arg::None)),
        }
      }
      palette::Mode::Value { action, ask } => {
        let chosen = rows.get(pal.selected).and_then(|r| r.value.clone());
        let text = match ask {
          // a folder chosen: into it, and the palette stays
          Ask::Path => {
            // (what was typed, where it is the path of something; else the row in hand, as the list's foot says: of a folder typed to its end that is in it)
            let typed = crate::files::expand(&pal.text);
            let whole = !pal.text.trim().is_empty() && crate::files::exists(&typed) && !pal.text.ends_with(['\\', '/']);
            let t = if whole && !pressed && pal.selected == 0 { pal.text.to_string() } else { chosen.unwrap_or(pal.text.to_string()) };
            if crate::files::is_dir(&crate::files::expand(&t)) && !t.is_empty() {
              if let Some(q) = &mut self.palette {
                q.text.set(if t.ends_with('\\') || t.ends_with('/') { t } else { format!("{t}\\") });
                q.selected = 0;
              }
              return;
            }
            t
          }
          Ask::Rule if !pressed && pal.selected == 0 && names_a_rule(&pal.text, &rows) => pal.text.to_string(),
          Ask::Rule => chosen.unwrap_or(pal.text.to_string()),
          Ask::Recent => match chosen {
            Some(i) => i,
            None => return,
          },
          Ask::Engine => match rows.get(pal.selected) {
            Some(r) if r.enabled.is_ok() => chosen.unwrap_or_default(),
            Some(r) => {
              let why = r.enabled.clone().err().unwrap_or_default();
              self.refuse(Refusal::Value { asked: format!("hold the run on {}", r.label), why });
              return;
            }
            None => return,
          },
          // (one that cannot be shown stays in the list, and says why)
          Ask::Visual => match rows.get(pal.selected) {
            Some(r) if r.enabled.is_ok() => chosen.unwrap_or_default(),
            Some(r) => {
              let v = chosen.as_deref().and_then(crate::vis::VisId::of_item);
              self.refuse_visual(v, r.enabled.clone().err().unwrap_or_default());
              return;
            }
            None => return,
          },
          // (a number of frames typed has a row of its own)
          Ask::Case | Ask::Frames => chosen.unwrap_or(pal.text.to_string()),
          _ => pal.text.to_string(),
        };
        self.palette = None;
        self.apply(Command::Value(action, text));
      }
    }
  }
}

/// Whether what is typed is a rule by itself, whatever else begins with it: one in notation (B3/S23) or by its path, or a name that is whole.
fn names_a_rule(text: &str, rows: &[PaletteRow]) -> bool {
  let t = text.trim();
  t.contains(['/', '\\']) || patterns::known_as(t).is_some() || rows.iter().any(|r| r.value.as_deref().is_some_and(|v| v.eq_ignore_ascii_case(t)))
}
