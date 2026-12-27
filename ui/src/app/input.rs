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
    let universe = if self.edit.tool.is_some() { Place::Hand } else { Place::Viewport };
    match self.focus {
      // (in the clean view the panels are away: the keys are the universe's)
      Focus::Panel(id) if self.put_away(id) => universe,
      Focus::Panel(PanelId::Vis(_)) => Place::Visual,
      Focus::Panel(PanelId::Settings) if self.settings_focused() => Place::Settings,
      Focus::Panel(_) => Place::Panel,
      Focus::Universe => universe,
    }
  }

  pub(super) fn key(&mut self, p: Press) {
    if self.question.is_some() {
      self.question_key(p);
      return;
    }
    if self.dialog.is_some() {
      self.dialog_key(p);
      return;
    }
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
      // a held arrow moves by time: Windows' own repeat of it is not a press; nor is a pencil held down put down again, or one thing pasted over
      // and over
      if p.repeat && (Dir::of(p.key).is_some() || a == "file.save" || a.starts_with("edit.") && !matches!(a.as_str(), "edit.undo" | "edit.redo")) {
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
    if self.stop_saving() {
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
    if self.put_tool_away() {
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
    // (a note goes with whatever else this key lets go of: a selection thought gone and still there is cleared by the next key)
    let noted = self.message.take().is_some();
    if self.marks_escape() || noted {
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
      self.narrowed();
    } else if self.library.typing {
      self.library.filter.insert(&t);
      self.drawer_narrowed();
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
      "edit.state" => Ask::State,
      "file.save" => Ask::Save,
      "file.new" => Ask::New,
      "own.layout" => Ask::Arrangement,
      "own.arrange" => Ask::Arranged,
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
            // (those meant for what the pointer is on come first, in the order they are given)
            let s = p.first.iter().position(|a| *a == r.action).map_or(s + 100, |i| i as u32);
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
      palette::Mode::Value { ask: Ask::State, .. } => self.state_rows(),
      palette::Mode::Value { ask: Ask::Save, .. } => self.save_rows(&p.text),
      palette::Mode::Value { ask: Ask::New, .. } => self.new_rows(&p.text),
      palette::Mode::Value { ask: Ask::Arrangement, .. } => self.arrangement_names(&p.text),
      palette::Mode::Value { ask: Ask::Arranged, .. } => self.arrangement_rows(&p.text),
      palette::Mode::Value { ask, .. } => self.completions(*ask, &p.text),
    }
  }

  /// The palette as it is drawn, while it is open.
  pub(super) fn palette_scene(&self) -> Option<palette::PaletteScene> {
    let p = self.palette.as_ref()?;
    let rows = self.palette_rows();
    let n = rows.len();
    let (ask, what, enter) = match &p.mode {
      palette::Mode::Commands => (None, format!("{n} of {} commands", self.keymap.rows.len()), (n > 0).then_some("run it")),
      palette::Mode::Value { action, ask } => {
        let label = self.keymap.row(action).map_or(action.as_str(), |r| r.label.trim_end_matches('…')).to_string();
        let (one, many, enter) = ask.rows();
        // (the name as it is typed is none of those that are there)
        let n = n - usize::from(as_typed(&rows));
        let what = if many.is_empty() { String::new() } else { format!("{} {}", values::group(n as u64), if n == 1 { one } else { many }) };
        let takes_a_row = matches!(ask, Ask::Recent | Ask::Engine | Ask::Visual | Ask::Save | Ask::Arrangement | Ask::Arranged);
        (Some((label, self.printed.said(ask.prompt()).into_owned())), what, (!rows.is_empty() || !takes_a_row).then_some(enter))
      }
    };
    let comb = matches!(p.mode, palette::Mode::Value { ask: Ask::State, .. }).then(|| self.comb_scene(p));
    let rows = if comb.is_some() { Vec::new() } else { rows };
    Some(palette::PaletteScene { ask, text: p.text.clone(), rows, selected: p.selected, what, enter, comb })
  }

  /// The rules by name whose name begins with what is typed.
  pub(super) fn rules_named(&self, text: &str) -> Vec<PaletteRow> {
    let t = text.trim().to_lowercase();
    let mut v: Vec<String> = patterns::NAMED.iter().map(|s| s.to_string()).collect();
    for d in &self.settings.folders.rules {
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
      Ask::Rule => self.rules_named(text),
      Ask::Recent => self
        .settings
        .here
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

  /// Another text in the palette's line: the row in hand is the first again, or the state it names.
  fn narrowed(&mut self) {
    let state = match &self.palette {
      Some(Palette { mode: palette::Mode::Value { ask: Ask::State, .. }, text, selected, .. }) => Some(self.state_by(text).map_or(*selected, usize::from)),
      _ => None,
    };
    if let Some(p) = &mut self.palette {
      p.selected = state.unwrap_or(0);
    }
    self.chrome_dirty = true;
  }

  /// Open the palette for an action's value.
  pub(super) fn ask(&mut self, action: &str, ask: Ask) {
    if ask == Ask::Save {
      // (what is to be saved is kept first)
      self.save_action();
      return;
    }
    let text = match ask {
      Ask::Path => self.settings.here.last_folder.as_ref().map(|f| format!("{}\\", f.display())).unwrap_or_default(),
      _ => String::new(),
    };
    let selected = if ask == Ask::State { self.edit.state as usize } else { 0 };
    self.palette = Some(Palette { selected, ..Palette::value(action, ask, text) });
    self.chrome_dirty = true;
  }

  fn palette_key(&mut self, p: Press) -> bool {
    let Some(pal) = self.palette.clone() else { return false };
    let rows = self.palette_rows();
    let asks = |a: Ask| matches!(pal.mode, palette::Mode::Value { ask, .. } if ask == a);
    match (p.key, p.mods.ctrl) {
      // over the honeycomb of the states every arrow goes to the next one that way
      (Key::Up | Key::Down | Key::Left | Key::Right, false) if asks(Ask::State) => {
        let (at, per, n) = (pal.selected as i64, palette::COMB as i64, rows.len() as i64);
        let to = Dir::of(p.key).map_or(at, |d| at + d.step().0 + d.step().1 * per);
        if let Some(q) = self.palette.as_mut().filter(|_| (0..n).contains(&to)) {
          q.selected = to as usize;
        }
      }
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
          let typed = usize::from(as_typed(&rows));
          let vals: Vec<String> = rows.iter().skip(typed).filter_map(|r| r.value.clone()).collect();
          let pick = rows.get(pal.selected).and_then(|r| r.value.clone()).filter(|_| vals.len() == 1 && typed == 0 || pal.selected > 0).unwrap_or_else(|| palette::common_prefix(&vals));
          if let Some(q) = &mut self.palette {
            if !pick.is_empty() && !matches!(q.mode, palette::Mode::Value { ask: Ask::Recent | Ask::State, .. }) {
              q.text.set(pick);
              q.selected = 0;
            }
          }
        }
      }
      (Key::Enter, false) => self.palette_enter(false),
      // Ctrl+O again on a path, or Ctrl+S on a name: Windows' own dialog (and not by the same press, held)
      (Key::Char('o'), true) if asks(Ask::Path) => {
        if !p.repeat {
          self.palette = None;
          self.requests.push(Request::FileDialog(self.settings.here.last_folder.clone()));
        }
      }
      (Key::Char('s'), true) if asks(Ask::Save) => {
        if !p.repeat {
          self.save_dialog(&pal.text);
        }
      }
      // the field's own keys and every other key without a modifier stay in the field
      _ => match self.edit(p) {
        super::typing::Keyed::Changed => self.narrowed(),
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
          Some(ask) => self.ask(&action, ask),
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
              self.refuse(Refusal::not_held(&r.label, why));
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
          // (the state in hand of the honeycomb, but for a name typed that none has)
          Ask::State if !pressed && !pal.text.trim().is_empty() && self.state_by(&pal.text).is_none() => pal.text.to_string(),
          Ask::State => chosen.unwrap_or_default(),
          // the name as it is typed, or what is there under the row in hand: into a folder, with the palette left open; and one that no file
          // can have stays to be changed
          Ask::Save => {
            let folder = |t: &str| !t.trim().is_empty() && crate::files::is_dir(&crate::files::expand(t));
            let t = match rows.get(pal.selected) {
              _ if pal.selected == 0 && folder(&pal.text) => pal.text.to_string(),
              Some(r) => {
                if let Err(why) = &r.enabled {
                  self.refuse(Refusal::NotDone { tag: "Not saved", what: r.label.clone(), why: why.clone(), next: "Change the name".into() });
                  return;
                }
                r.value.clone().unwrap_or_default()
              }
              None => return,
            };
            if folder(&t) {
              if let Some(q) = &mut self.palette {
                q.text.set(if t.ends_with(['\\', '/']) { t } else { format!("{t}\\") });
                q.selected = 0;
              }
              return;
            }
            t
          }
          // (a name that none can have stays to be changed)
          Ask::Arrangement | Ask::Arranged => match rows.get(pal.selected) {
            Some(r) if r.enabled.is_ok() => chosen.unwrap_or_default(),
            Some(r) => {
              self.refuse(Refusal::NotDone { tag: "Not kept", what: r.label.clone(), why: r.enabled.clone().err().unwrap_or_default(), next: "Give it another name".into() });
              return;
            }
            None => return,
          },
          Ask::New if !pressed && pal.selected == 0 && names_a_rule(&pal.text, &rows) => pal.text.to_string(),
          Ask::New => chosen.unwrap_or(pal.text.to_string()),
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

/// Whether the first of the palette's rows is the file as it is named, and not one that is there ([`App::save_rows`]).
fn as_typed(rows: &[PaletteRow]) -> bool {
  rows.first().is_some_and(|r| r.icon == "floppy-disk")
}

/// Whether what is typed is a rule by itself, whatever else begins with it: one in notation (B3/S23) or by its path, or a name that is whole.
fn names_a_rule(text: &str, rows: &[PaletteRow]) -> bool {
  let t = text.trim();
  t.contains(['/', '\\']) || patterns::known_as(t).is_some() || rows.iter().any(|r| r.value.as_deref().is_some_and(|v| v.eq_ignore_ascii_case(t)))
}
