//! A line of text being edited, as a value: what is in it, where the caret stands and what is selected. It asks nothing of egui: the program
//! gives it the keys it takes for itself, and a field ([`crate::Field`]) draws it.

use std::ops::{Deref, Range};

/// Where a key takes the caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
  Left,
  Right,
  /// to the beginning of the word before, and past the end of the one after
  WordLeft,
  WordRight,
  /// to the ends of the line the caret is on
  Start,
  End,
  /// a line up and a line down
  Up,
  Down,
  /// to the ends of all of it
  Top,
  Foot,
}

/// A text being edited. It reads as the text it holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Edit {
  text: String,
  /// the caret, and the other end of what is selected, in bytes
  caret: usize,
  from: usize,
  /// what it was before each change, the newest last, and what was undone
  was: Vec<(String, usize)>,
  undone: Vec<(String, usize)>,
  /// the last change put letters in after one another: the next one belongs to it
  typing: bool,
}

/// How many changes are kept to be undone.
const KEPT: usize = 200;

impl Deref for Edit {
  type Target = str;
  fn deref(&self) -> &str {
    &self.text
  }
}

impl From<&str> for Edit {
  fn from(t: &str) -> Edit {
    Edit::new(t)
  }
}

impl From<String> for Edit {
  fn from(t: String) -> Edit {
    Edit::new(t)
  }
}

impl std::fmt::Display for Edit {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_str(&self.text)
  }
}

impl PartialEq<str> for Edit {
  fn eq(&self, o: &str) -> bool {
    self.text == o
  }
}
impl PartialEq<&str> for Edit {
  fn eq(&self, o: &&str) -> bool {
    self.text == *o
  }
}

/// Whether a character is part of a word.
fn word(c: char) -> bool {
  c.is_alphanumeric() || c == '_'
}

impl Edit {
  /// `text` with the caret after it.
  pub fn new(text: impl Into<String>) -> Edit {
    let text = text.into();
    let end = text.len();
    Edit { text, caret: end, from: end, ..Default::default() }
  }

  /// `text` with all of it selected: the next letter takes its place.
  pub fn chosen(text: impl Into<String>) -> Edit {
    let mut e = Edit::new(text);
    e.from = 0;
    e
  }

  pub fn text(&self) -> &str {
    &self.text
  }
  /// The caret's place, in bytes.
  pub fn caret(&self) -> usize {
    self.caret
  }
  /// What is selected, in bytes: empty, nothing is.
  pub fn selected(&self) -> Range<usize> {
    self.caret.min(self.from)..self.caret.max(self.from)
  }
  /// What is selected, as text.
  pub fn selection(&self) -> &str {
    &self.text[self.selected()]
  }

  /// Another text in its place, the caret after it.
  pub fn set(&mut self, text: impl Into<String>) {
    self.keep();
    self.text = text.into();
    self.caret = self.text.len();
    self.from = self.caret;
    self.typing = false;
  }

  /// Nothing in it. Whether there was something.
  pub fn clear(&mut self) -> bool {
    let had = !self.text.is_empty();
    if had {
      self.set("");
    }
    had
  }

  /// `t` where the caret is, in place of what is selected.
  pub fn insert(&mut self, t: &str) {
    if t.is_empty() {
      return;
    }
    let sel = self.selected();
    // (letters typed one after another are undone together, a word at a time)
    let goes_on = self.typing && sel.is_empty() && t.chars().count() == 1 && t.chars().all(|c| !c.is_whitespace());
    if !goes_on {
      self.keep();
    }
    self.text.replace_range(sel.clone(), t);
    self.caret = sel.start + t.len();
    self.from = self.caret;
    self.typing = true;
  }

  /// Backspace: what is selected, else the character before the caret, or (`all`) the word.
  pub fn back(&mut self, all: bool) -> bool {
    if self.selected().is_empty() {
      self.from = self.place(if all { Go::WordLeft } else { Go::Left });
    }
    self.take()
  }

  /// Delete: what is selected, else the character after the caret, or (`all`) the word.
  pub fn delete(&mut self, all: bool) -> bool {
    if self.selected().is_empty() {
      self.from = self.place(if all { Go::WordRight } else { Go::Right });
    }
    self.take()
  }

  /// What is selected taken out. Whether anything was.
  fn take(&mut self) -> bool {
    let sel = self.selected();
    if sel.is_empty() {
      return false;
    }
    let (caret, from) = (self.caret, self.from);
    self.keep();
    (self.caret, self.from) = (caret, from);
    self.text.replace_range(sel.clone(), "");
    self.caret = sel.start;
    self.from = sel.start;
    self.typing = false;
    true
  }

  /// What is selected, cut out of it.
  pub fn cut(&mut self) -> Option<String> {
    let t = self.selection().to_string();
    self.take().then_some(t)
  }

  /// The caret moved, what it passes selected where `keep` (Shift held). With something selected and nothing kept, Left and Right go to
  /// its ends.
  pub fn go(&mut self, to: Go, keep: bool) {
    let sel = self.selected();
    self.caret = match to {
      Go::Left if !keep && !sel.is_empty() => sel.start,
      Go::Right if !keep && !sel.is_empty() => sel.end,
      _ => self.place(to),
    };
    if !keep {
      self.from = self.caret;
    }
    self.typing = false;
  }

  /// The caret put at `at` (bytes; the nearest character's edge), what lies between selected where `keep`.
  pub fn put(&mut self, at: usize, keep: bool) {
    let mut at = at.min(self.text.len());
    while !self.text.is_char_boundary(at) {
      at -= 1;
    }
    self.caret = at;
    if !keep {
      self.from = at;
    }
    self.typing = false;
  }

  /// The word at `at` selected (a double click); of a place between words, what lies between them.
  pub fn choose_word(&mut self, at: usize) {
    self.put(at, false);
    let here = self.text[self.caret..].chars().next().or_else(|| self.text[..self.caret].chars().next_back());
    let Some(kind) = here.map(word) else { return };
    let back = |t: &str| t.char_indices().rev().take_while(|(_, c)| word(*c) == kind).last().map(|(i, _)| i);
    self.from = back(&self.text[..self.caret]).unwrap_or(self.caret);
    let on = self.text[self.caret..].char_indices().find(|(_, c)| word(*c) != kind).map_or(self.text.len(), |(i, _)| self.caret + i);
    self.caret = on;
  }

  /// All of it selected.
  pub fn all(&mut self) {
    self.from = 0;
    self.caret = self.text.len();
    self.typing = false;
  }

  /// The last change taken back. Whether there was one.
  pub fn undo(&mut self) -> bool {
    let Some((t, c)) = self.was.pop() else { return false };
    self.undone.push((std::mem::replace(&mut self.text, t), self.caret));
    self.put(c, false);
    true
  }

  /// And made again.
  pub fn redo(&mut self) -> bool {
    let Some((t, c)) = self.undone.pop() else { return false };
    self.was.push((std::mem::replace(&mut self.text, t), self.caret));
    self.put(c, false);
    true
  }

  /// What it is now, kept to be come back to.
  fn keep(&mut self) {
    self.undone.clear();
    if self.was.len() == KEPT {
      self.was.remove(0);
    }
    self.was.push((self.text.clone(), self.caret));
  }

  /// Where the caret would go.
  fn place(&self, to: Go) -> usize {
    let (before, after) = self.text.split_at(self.caret);
    let line = before.rfind('\n').map_or(0, |i| i + 1);
    let foot = after.find('\n').map_or(self.text.len(), |i| self.caret + i);
    match to {
      Go::Left => before.char_indices().next_back().map_or(0, |(i, _)| i),
      Go::Right => after.chars().next().map_or(self.caret, |c| self.caret + c.len_utf8()),
      Go::WordLeft => {
        let end = before.trim_end_matches(|c| !word(c)).len();
        before[..end].trim_end_matches(word).len()
      }
      Go::WordRight => {
        let start = after.len() - after.trim_start_matches(|c| !word(c)).len();
        let rest = after[start..].trim_start_matches(word).len();
        self.text.len() - rest
      }
      Go::Start => line,
      Go::End => foot,
      Go::Up if line == 0 => 0,
      Go::Down if foot == self.text.len() => foot,
      Go::Up | Go::Down => {
        // as many characters into the other line as into this one
        let into = self.text[line..self.caret].chars().count();
        let of = if to == Go::Up { self.text[..line - 1].rfind('\n').map_or(0, |i| i + 1) } else { foot + 1 };
        let there = &self.text[of..];
        let there = &there[..there.find('\n').unwrap_or(there.len())];
        of + there.char_indices().nth(into).map_or(there.len(), |(i, _)| i)
      }
      Go::Top => 0,
      Go::Foot => self.text.len(),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn letters_go_in_where_the_caret_is_and_take_the_place_of_what_is_selected() {
    let mut e = Edit::new("squares.rle");
    e.go(Go::Start, false);
    e.insert("my ");
    assert_eq!((e.text(), e.caret()), ("my squares.rle", 3));
    e.go(Go::WordRight, true);
    assert_eq!(e.selection(), "squares");
    e.insert("counter");
    assert_eq!((e.text(), e.selected().is_empty()), ("my counter.rle", true));
  }

  #[test]
  fn the_caret_goes_by_characters_and_by_words() {
    let mut e = Edit::new("32x32 movie/32×32 movie.mc");
    let mut stops = Vec::new();
    while e.caret() > 0 {
      e.go(Go::WordLeft, false);
      stops.push(e[e.caret()..].to_string());
    }
    assert_eq!(stops, ["mc", "movie.mc", "32 movie.mc", "32×32 movie.mc", "movie/32×32 movie.mc", "32x32 movie/32×32 movie.mc"]);
    // a sign of two bytes is one step
    let mut e = Edit::new("a×b");
    e.go(Go::Left, false);
    e.go(Go::Left, false);
    assert_eq!(e.caret(), 1);
    e.go(Go::Right, false);
    assert_eq!(e.caret(), 3);
    // with something selected, an arrow goes to its end
    e.all();
    e.go(Go::Left, false);
    assert_eq!((e.caret(), e.selected().is_empty()), (0, true));
  }

  #[test]
  fn backspace_and_delete_take_a_character_a_word_or_what_is_selected() {
    let mut e = Edit::new("soup 512 B3/S23");
    assert!(e.back(false));
    assert_eq!(e.text(), "soup 512 B3/S2");
    assert!(e.back(true));
    assert_eq!(e.text(), "soup 512 B3/");
    e.go(Go::Start, false);
    assert!(e.delete(true));
    assert_eq!(e.text(), " 512 B3/");
    assert!(!e.back(false), "nothing before the caret");
    e.all();
    assert_eq!(e.cut().as_deref(), Some(" 512 B3/"));
    assert!(e.is_empty() && e.cut().is_none());
  }

  #[test]
  fn a_double_click_chooses_a_word() {
    let mut e = Edit::new("16x16 movie/16x16 movie.mc");
    e.choose_word(8);
    assert_eq!(e.selection(), "movie");
    e.choose_word(e.len());
    assert_eq!(e.selection(), "mc");
  }

  #[test]
  fn what_was_typed_is_undone_a_word_at_a_time_and_made_again() {
    let mut e = Edit::default();
    for c in "glow of".chars() {
      e.insert(&c.to_string());
    }
    assert!(e.undo());
    assert_eq!(e.text(), "glow");
    assert!(e.undo());
    assert_eq!(e.text(), "");
    assert!(!e.undo());
    assert!(e.redo() && e.redo() && !e.redo());
    assert_eq!(e.text(), "glow of");
    e.insert("!");
    e.undo();
    e.insert("?");
    assert!(!e.redo(), "another change made: what was undone is gone");
  }

  #[test]
  fn up_and_down_keep_the_column_as_far_as_a_line_goes() {
    let mut e = Edit::new("x = 3, y = 3\nbob$\n2bo$3o!");
    e.go(Go::Up, false);
    assert_eq!(&e[..e.caret()], "x = 3, y = 3\nbob$", "the line above is shorter: its end");
    e.go(Go::Up, false);
    assert_eq!(&e[..e.caret()], "x = ");
    e.go(Go::Up, false);
    assert_eq!(e.caret(), 0);
    e.go(Go::Foot, false);
    e.go(Go::Start, false);
    assert_eq!(&e[e.caret()..], "2bo$3o!");
  }

  #[test]
  fn a_text_all_chosen_gives_way_to_the_first_letter() {
    let mut e = Edit::chosen("64");
    e.insert("1");
    assert_eq!(e.text(), "1");
  }
}
