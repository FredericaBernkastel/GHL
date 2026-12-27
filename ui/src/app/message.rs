//! What the message row says (ui/spec.html, What every surface shares): a word of the program's, work in flight with how much of it is done, or
//! a refusal in its three parts; each with a tag that says what it is about.

use super::*;

/// What a note is about: its tag in the message row, and its icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
  /// something is kept under a digit
  Kept,
  Copied,
  /// something under way was ended
  Stopped,
  Pointer,
  Light,
  Lock,
  Graphics,
  Overlays,
  Measuring,
  Race,
  Held,
  Frames,
  Visuals,
  Still,
  Paper,
  Timed,
  /// a pattern opened under what it is of
  Opened,
  Picture,
  /// the state the pencil draws with
  State,
  /// a step taken back, and one done again
  Undone,
  Redone,
  Turned,
  Saved,
  /// what is on screen, brought back or kept under a name
  Arranged,
  /// the settings' own file
  Settings,
}

impl About {
  pub fn tag(self) -> (&'static str, &'static str) {
    match self {
      About::Kept => ("kept", "bookmark-plus"),
      About::Copied => ("copied", "copy"),
      About::Stopped => ("stopped", "pause"),
      About::Pointer => ("pointer", "mouse-pointer-ban"),
      About::Light => ("light", "sun"),
      About::Lock => ("lock", "lock"),
      About::Graphics => ("graphics", "gpu"),
      About::Overlays => ("overlays", "layers"),
      About::Measuring => ("measuring", "timer"),
      About::Race => ("race", "flag"),
      About::Held => ("held", "pin"),
      About::Frames => ("frames", "activity"),
      About::Visuals => ("visuals", "chart-network"),
      About::Still => ("held still", "snowflake"),
      About::Paper => ("the paper", "file-chart-column"),
      About::Timed => ("timed", "timer"),
      About::Opened => ("opened", "folder-open"),
      About::Picture => ("picture", "camera"),
      About::State => ("state", "swatch-book"),
      About::Undone => ("undone", "undo-2"),
      About::Redone => ("redone", "redo-2"),
      About::Turned => ("turned", "rotate-cw-square"),
      About::Saved => ("saved", "floppy-disk"),
      About::Arranged => ("arranged", "layout-dashboard"),
      About::Settings => ("settings", "settings"),
    }
  }
}

/// What the message row says.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
  Refusal(Refusal),
  /// work in flight: what, how far, the key that stops it
  Work {
    what: String,
    done: u64,
    total: u64,
  },
  /// something the program says once, which goes on the next command
  Note(About, String),
}

/// The kind of what is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
  Word,
  Work,
  Refused,
}

/// The message row as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct MessageScene {
  pub said: Said,
  pub tag: String,
  pub icon: &'static str,
  /// what it is about, stronger; the sentence; and what follows, fainter
  pub bold: String,
  pub words: String,
  pub then: String,
  /// the key that sends it away, or stops the work
  pub key: Option<&'static str>,
  /// how much of the work is done
  pub done: Option<f32>,
  /// all of it, for a reader of the screen
  pub text: String,
}

fn stop(t: &str) -> String {
  if t.is_empty() || t.ends_with(['.', '!', '?', '…']) {
    t.to_string()
  } else {
    format!("{t}.")
  }
}

impl App {
  /// All that the message row says; nothing, where there is no message.
  pub fn said(&self) -> String {
    self.message.as_ref().map(|m| m.text(&self.printed)).unwrap_or_default()
  }
}

impl Message {
  /// All it says, with the keys as they are now.
  pub fn text(&self, keys: &Printed) -> String {
    match self {
      Message::Refusal(r) => r.with(keys),
      Message::Work { what, done, total } if *total > 0 => format!("{what}: {} of {}. Esc stops it.", values::group(*done), values::group(*total)),
      Message::Work { what, .. } => format!("{what}. Esc stops it."),
      Message::Note(_, s) => keys.said(&values::one(s)).into_owned(),
    }
  }

  /// How much of the work it says is done, in hundredths, where it is work whose end is known.
  pub(super) fn percent(&self) -> Option<u64> {
    match self {
      Message::Work { done, total, .. } if *total > 0 => Some((*done as u128 * 100 / *total as u128) as u64),
      _ => None,
    }
  }

  pub fn scene(&self, keys: &Printed) -> MessageScene {
    let text = self.text(keys);
    match self {
      Message::Note(about, _) => {
        let (tag, icon) = about.tag();
        // (what the tag says is not said again)
        let words = text.split_once(": ").filter(|(a, _)| a.eq_ignore_ascii_case(tag)).map_or(text.clone(), |(_, rest)| rest.to_string());
        MessageScene { said: Said::Word, tag: tag.into(), icon, bold: String::new(), words, then: String::new(), key: None, done: None, text }
      }
      Message::Work { what, done, total } => {
        let (tag, words) = what.split_once(' ').unwrap_or((what, ""));
        let then = if *total > 0 { format!("{} of {}", values::group(*done), values::group(*total)) } else { String::new() };
        MessageScene {
          said: Said::Work,
          tag: tag.to_lowercase(),
          icon: "",
          bold: String::new(),
          words: words.into(),
          then,
          key: Some("Esc"),
          done: (*total > 0).then(|| (*done as f64 / *total as f64) as f32),
          text,
        }
      }
      Message::Refusal(r) => {
        let tag = r.tag();
        let asked = r.asked();
        // (what was asked, but for what the tag says of it)
        let what = asked.strip_prefix(tag).map_or(asked.as_str(), |t| t.trim_start_matches(": ").trim_start());
        let bold = if what.is_empty() { String::new() } else { format!("{what}:") };
        MessageScene {
          said: Said::Refused,
          tag: tag.into(),
          icon: "triangle-exclamation-point",
          bold,
          words: stop(&r.stopped()),
          then: stop(&keys.said(&r.next())),
          key: Some("Esc"),
          done: None,
          text,
        }
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_refusal_has_its_three_parts_under_a_tag_that_says_what_it_refused() {
    let keys = Keymap::default().printed();
    for r in Refusal::examples() {
      let m = Message::Refusal(r.clone()).scene(&keys);
      assert!(!m.tag.is_empty() && !m.words.is_empty() && !m.then.is_empty(), "{r:?}: {m:?}");
      assert!(!m.bold.to_lowercase().starts_with(&m.tag.to_lowercase()), "{r:?}: the tag is not said again: {m:?}");
      assert_eq!(m.text, r.sentence());
      assert!(!m.text.contains(['[', '<']), "a key of no action: {m:?}");
    }
    let r = Refusal::AtLine { file: "counter.rle".into(), line: 14, what: "state 33, and Hutton32b has 32".into() };
    let m = Message::Refusal(r).scene(&keys);
    assert_eq!(
      (m.tag.as_str(), m.bold.as_str(), m.words.as_str(), m.then.as_str()),
      ("Not opened", "counter.rle:", "line 14: state 33, and Hutton32b has 32.", "The universe on screen is unchanged.")
    );
  }

  #[test]
  fn work_says_how_much_of_it_is_done_and_a_note_what_it_is_about() {
    let keys = Printed::default();
    let m = Message::Work { what: "Reading metapixel-galaxy.mc.gz".into(), done: 12_288, total: 33_554 }.scene(&keys);
    assert_eq!((m.tag.as_str(), m.words.as_str(), m.then.as_str()), ("reading", "metapixel-galaxy.mc.gz", "12,288 of 33,554"));
    assert!((m.done.unwrap() - 0.366).abs() < 1e-3);
    assert_eq!(Message::Work { what: "Reading a.rle".into(), done: 0, total: 0 }.scene(&keys).done, None);
    let m = Message::Note(About::Copied, "Copied: state 9 …".into()).scene(&keys);
    assert_eq!((m.tag.as_str(), m.words.as_str(), m.text.as_str()), ("copied", "state 9 …", "Copied: state 9 …"));
  }
}
