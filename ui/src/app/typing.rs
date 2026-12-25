//! Text being typed: which of the program's fields has the keys, and what a key does in one. It is the same in every one of them: the
//! palette's line, the drawer's field, the Rules window's, the settings'.

use super::*;
use crate::keys::Mods;

/// What a key did in a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyed {
  /// it is none of a field's own
  Not,
  /// the caret went, something was selected or copied
  Moved,
  /// its words are others now
  Changed,
}

/// A key's part in a field of one line: the caret and what is selected, the letters taken out, what was done taken back.
pub fn edit_key(e: &mut Edit, p: Press) -> Keyed {
  let Mods { ctrl, shift, alt } = p.mods;
  if alt {
    return Keyed::Not;
  }
  let go = |e: &mut Edit, to: Go| {
    e.go(to, shift);
    Keyed::Moved
  };
  let done = |did: bool| if did { Keyed::Changed } else { Keyed::Moved };
  match (p.key, ctrl) {
    (Key::Left, false) => go(e, Go::Left),
    (Key::Right, false) => go(e, Go::Right),
    (Key::Left, true) => go(e, Go::WordLeft),
    (Key::Right, true) => go(e, Go::WordRight),
    (Key::Home, _) => go(e, Go::Start),
    (Key::End, _) => go(e, Go::End),
    (Key::Backspace, all) => done(e.back(all)),
    (Key::Delete, all) => done(e.delete(all)),
    (Key::Char('a'), true) => {
      e.all();
      Keyed::Moved
    }
    (Key::Char('z'), true) => done(if shift { e.redo() } else { e.undo() }),
    (Key::Char('y'), true) => done(e.redo()),
    _ => Keyed::Not,
  }
}

impl App {
  /// The field that is typed into, wherever the keys are.
  pub fn typed_into(&mut self) -> Option<&mut Edit> {
    let (settings, rules) = (self.settings_typing(), self.rules_typing());
    match &mut self.palette {
      Some(p) => Some(&mut p.text),
      None if self.library.typing => Some(&mut self.library.filter),
      None if settings => self.settings_window.as_mut().map(|w| w.typed_into()),
      None => rules.then_some(&mut self.rules.filter),
    }
  }

  /// A key in the field that is typed into, with the clipboard's: what of the field is selected copied, cut, or something else put in its
  /// place.
  pub(super) fn edit(&mut self, p: Press) -> Keyed {
    let Some(e) = self.typed_into() else { return Keyed::Not };
    let done = match (p.key, p.mods) {
      (Key::Char('c'), Mods::CTRL) if !e.selection().is_empty() => {
        let t = e.selection().to_string();
        self.requests.push(Request::Copy(t));
        Keyed::Moved
      }
      (Key::Char('x'), Mods::CTRL) => match e.cut() {
        Some(t) => {
          self.requests.push(Request::Copy(t));
          Keyed::Changed
        }
        None => Keyed::Moved,
      },
      (Key::Char('v'), Mods::CTRL) => {
        self.requests.push(Request::Paste);
        Keyed::Moved
      }
      _ => edit_key(e, p),
    };
    if done != Keyed::Not {
      self.chrome_dirty = true;
    }
    done
  }

  /// The clipboard's text, asked for by a field: on one line, where the caret is.
  pub(super) fn paste(&mut self, t: &str) {
    let one = t.split(['\r', '\n']).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    self.text(&one);
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_fields_own_keys_move_its_caret_and_change_its_words_and_no_others_do() {
    let mut e = Edit::new("squares.rle");
    let key = |e: &mut Edit, k: Key, m: Mods| edit_key(e, Press::new(k, m));
    assert_eq!(key(&mut e, Key::Left, Mods::CTRL), Keyed::Moved);
    assert_eq!(&e[..e.caret()], "squares.");
    assert_eq!(key(&mut e, Key::Backspace, Mods::NONE), Keyed::Changed);
    assert_eq!(e.text(), "squaresrle");
    assert_eq!((key(&mut e, Key::Home, Mods::SHIFT), e.selection().to_string()), (Keyed::Moved, "squares".to_string()));
    assert_eq!((key(&mut e, Key::Delete, Mods::NONE), e.text()), (Keyed::Changed, "rle"));
    assert_eq!((key(&mut e, Key::Char('z'), Mods::CTRL), e.text()), (Keyed::Changed, "squaresrle"));
    for (k, m) in [(Key::Up, Mods::NONE), (Key::Enter, Mods::NONE), (Key::Char('a'), Mods::NONE), (Key::F(5), Mods::NONE), (Key::Char('k'), Mods::CTRL)] {
      assert_eq!(key(&mut e, k, m), Keyed::Not, "{k:?}");
    }
  }
}
