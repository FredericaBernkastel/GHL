//! The settings window (ui/spec.html, Making it one's own): opened at a section, its keys, a
//! setting given a value, and closed keeping what was changed or putting it back.

use super::pages::{Field, Section, Value};
use super::*;

impl App {
  /// The settings window at a section, its first setting focused; it comes forward if it is
  /// open.
  /// The settings window at a section, as Windows' `/c` asks for the screensaver's.
  pub fn settings_at(&mut self, section: Section) {
    self.open_settings(section);
  }

  pub(super) fn open_settings(&mut self, section: Section) {
    let before = self.settings_window.as_ref().map_or_else(|| self.settings.clone(), |w| w.before.clone());
    let focused = self.page(section).iter().position(|s| s.field != Field::Note).unwrap_or(0);
    self.settings_window = Some(SettingsWindow { section, focused, sub: 0, typing: None, before });
    self.chrome_dirty = true;
  }

  pub(super) fn setting(&mut self, s: SettingCmd) {
    self.chrome_dirty = true;
    match s {
      SettingCmd::Set(id, i, v) => {
        if let Some(w) = &mut self.settings_window {
          w.section = id;
          w.focused = i;
          if let Value::Toggle(st) = v {
            w.sub = st as usize;
          }
        }
        self.set(id, i, v);
      }
      SettingCmd::Type(id, i) => {
        let text = match self.page(id).get(i).map(|s| s.field.clone()) {
          Some(Field::Text(t)) => t,
          _ => return,
        };
        if let Some(w) = &mut self.settings_window {
          w.section = id;
          w.focused = i;
          w.typing = Some(text);
        }
      }
      SettingCmd::Section(id) => {
        let focused = self.page(id).iter().position(|s| s.field != Field::Note).unwrap_or(0);
        if let Some(w) = &mut self.settings_window {
          w.section = id;
          w.focused = focused;
          w.sub = 0;
          w.typing = None;
        }
      }
      SettingCmd::Close(keep) => {
        if let Some(w) = self.settings_window.take() {
          if !keep {
            // what was changed since it opened goes back; the board stays as it is now, and what was measured meanwhile is no change
            let (board, costs) = (self.settings.board.clone(), self.settings.frame_costs.clone());
            self.settings = w.before;
            (self.settings.board, self.settings.frame_costs) = (board, costs);
          }
        }
      }
    }
  }

  /// Keys in the settings window: Up and Down through its settings, Page Up and Page Down
  /// through its sections, Left and Right a step of the focused value (a state, in a field of
  /// states), Space or Enter its switch, its button, its state, or typing into its text; Delete puts
  /// a changed one back as shipped.
  pub(super) fn settings_key(&mut self, p: Press) -> bool {
    let Some(w) = self.settings_window.clone() else { return false };
    if let Some(t) = &w.typing {
      match p.key {
        Key::Enter => {
          let t = t.clone();
          if let Some(w) = &mut self.settings_window {
            w.typing = None;
          }
          self.setting(SettingCmd::Set(w.section, w.focused, Value::Text(t)));
        }
        Key::Backspace => {
          if let Some(t) = self.settings_window.as_mut().and_then(|w| w.typing.as_mut()) {
            t.pop();
          }
        }
        _ => {}
      }
      self.chrome_dirty = true;
      return true;
    }
    let page = self.page(w.section);
    let n = page.len();
    let sections = Section::all();
    let si = sections.iter().position(|s| *s == w.section).unwrap_or(0);
    let cur = page.get(w.focused).cloned();
    // a line of text takes no focus
    let skip = |i: usize| page.get(i).is_some_and(|s| s.field == Field::Note);
    match p.key {
      Key::Up => {
        let mut i = w.focused;
        while i > 0 {
          i -= 1;
          if !skip(i) {
            break;
          }
        }
        if let Some(w) = &mut self.settings_window {
          if !skip(i) {
            w.focused = i;
          }
          w.sub = 0;
        }
      }
      Key::Down => {
        if let Some(w) = &mut self.settings_window {
          w.focused = (w.focused + 1..n).find(|&i| !skip(i)).unwrap_or(w.focused);
          w.sub = 0;
        }
      }
      Key::PageUp | Key::PageDown => {
        let j = if p.key == Key::PageDown { (si + 1) % sections.len() } else { (si + sections.len() - 1) % sections.len() };
        self.setting(SettingCmd::Section(sections[j]));
      }
      Key::Left | Key::Right => {
        let up = p.key == Key::Right;
        match cur.as_ref().map(|s| &s.field) {
          Some(Field::States(v)) => {
            if let Some(w) = &mut self.settings_window {
              w.sub = if up { (w.sub + 1).min(v.len().saturating_sub(1)) } else { w.sub.saturating_sub(1) };
            }
          }
          _ => {
            if let Some(v) = cur.as_ref().and_then(|s| s.step(up)) {
              self.setting(SettingCmd::Set(w.section, w.focused, v));
            }
          }
        }
      }
      Key::Space | Key::Enter if p.mods == crate::keys::Mods::NONE => match cur.as_ref().map(|s| &s.field) {
        Some(Field::Switch(on)) => self.setting(SettingCmd::Set(w.section, w.focused, Value::Bool(!on))),
        Some(Field::States(_)) => self.setting(SettingCmd::Set(w.section, w.focused, Value::Toggle(w.sub as u8))),
        Some(Field::Button) => self.setting(SettingCmd::Set(w.section, w.focused, Value::Press)),
        Some(Field::Text(t)) => {
          let t = t.clone();
          if let Some(w) = &mut self.settings_window {
            w.typing = Some(t);
          }
        }
        _ => {}
      },
      Key::Delete if p.mods == crate::keys::Mods::NONE => {
        self.setting_as_shipped();
      }
      _ => return false,
    }
    self.chrome_dirty = true;
    true
  }

  /// The setting with the focus put back as shipped, where it is changed (`own.reset`).
  pub(super) fn setting_as_shipped(&mut self) -> bool {
    let Some(w) = self.settings_window.as_ref() else { return false };
    let (section, i) = (w.section, w.focused);
    let changed = self.page(section).get(i).is_some_and(|s| s.shipped.is_some());
    if changed {
      self.setting(SettingCmd::Set(section, i, Value::Shipped));
    }
    changed
  }
}
