//! Every refusal the program can make: one value of one type, with what was asked, what stopped
//! it and what can be done next (ui/spec.html, What every surface shares, Refusals). Nothing has
//! changed when one is made; it stays in the message row until it is dismissed or replaced.

use crate::keys::{Keymap, Printed};

/// What an engine's error tells a person: its words, without the name of its kind that it puts before them for a log ("pattern: ").
pub fn told(e: ghl::Error) -> String {
  e.message().to_string()
}

/// A refusal, by what refused it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
  /// a pattern without a tick asked to step by one
  NoTick,
  /// a value typed in the palette that the command cannot take
  Value { asked: String, why: String },
  /// a file that could not be read at all
  Unreadable { file: String, why: String },
  /// a file read, and wrong at a line
  AtLine { file: String, line: usize, what: String },
  /// a rule nothing answers to
  UnknownRule { file: Option<String>, rule: String, looked: Vec<String> },
  /// a file of no kind the program reads
  NotAPattern { file: String },
  /// cells in states the rule asked for does not have
  States { rule: String, has: u32, needs: u32 },
  /// run to a generation before the start
  BeforeOrigin { asked: u64, origin: u64 },
  /// a universe with no live cell asked to be fitted or found
  Empty { asked: String },
  /// a recent file that has gone from the disk
  Gone { file: String },
  /// a panel command with no panel in the focus
  NoPanel { asked: String },
  /// no panel snapped at the side an arrow named
  NoNeighbour { side: String },
  /// a kept view that was never kept
  NoView { slot: u8 },
  /// a command that needs something not there yet (a GPU, a pattern on disk)
  Unavailable { asked: String, why: String, next: String },
  /// an edit, a copy or a file that came to nothing: what it did not do, of what, where that says more
  NotDone { tag: &'static str, what: String, why: String, next: String },
  /// the session's thread stopped (it panicked): nothing more runs in this session
  Stopped { asked: String, why: String },
  /// a run, a step or a play past the end of the count (2^62): `left` generations are left to it
  End { asked: String, left: u64 },
  /// a run that stopped where a live cell reached the universe's edge, at generation `at`, or a
  /// run asked for from there
  Edge { asked: String, at: u64 },
}

impl Refusal {
  /// The run is not held on an engine that cannot have it.
  pub fn not_held(engine: &str, why: String) -> Refusal {
    Refusal::NotDone { tag: "Not held", what: format!("the run on {engine}"), why, next: "Hold it on another engine, or on none".into() }
  }

  /// What it did not do, in a word or two: its tag in the message row.
  pub fn tag(&self) -> &'static str {
    match self {
      Refusal::NoTick => "Not stepped",
      Refusal::Value { .. } | Refusal::BeforeOrigin { .. } => "Not run",
      Refusal::Unreadable { .. } | Refusal::AtLine { .. } | Refusal::NotAPattern { .. } | Refusal::UnknownRule { file: Some(_), .. } | Refusal::Gone { .. } => "Not opened",
      Refusal::UnknownRule { file: None, .. } | Refusal::States { .. } => "Rule not changed",
      Refusal::Empty { .. } => "Nothing there",
      Refusal::NoPanel { .. } => "No panel",
      Refusal::NoNeighbour { .. } => "Not linked",
      Refusal::NoView { .. } => "No view",
      Refusal::Unavailable { .. } => "Not now",
      Refusal::NotDone { tag, .. } => tag,
      Refusal::Stopped { .. } => "Stopped",
      Refusal::End { .. } => "The end",
      Refusal::Edge { .. } => "The edge",
    }
  }

  /// What was asked.
  pub fn asked(&self) -> String {
    match self {
      Refusal::NoTick => "Not stepped by a tick".into(),
      Refusal::Value { asked, .. } => format!("Not run: {asked}"),
      Refusal::Unreadable { file, .. } | Refusal::AtLine { file, .. } | Refusal::NotAPattern { file } => format!("Not opened: {file}"),
      Refusal::UnknownRule { file: Some(f), .. } => format!("Not opened: {f}"),
      Refusal::UnknownRule { file: None, rule, .. } => format!("Rule not changed to {rule}"),
      Refusal::States { rule, .. } => format!("Rule not changed to {rule}"),
      Refusal::BeforeOrigin { asked, .. } => format!("Not run to generation {}", super::values::group(*asked)),
      Refusal::Empty { asked } => asked.clone(),
      Refusal::Gone { file } => format!("Not opened: {file}"),
      Refusal::NoPanel { asked } => asked.clone(),
      Refusal::NoNeighbour { .. } => "Not linked".into(),
      Refusal::NoView { slot } => format!("Not back to view {slot}"),
      Refusal::Unavailable { asked, .. } => asked.clone(),
      Refusal::NotDone { tag, what, .. } if what.is_empty() => tag.to_string(),
      Refusal::NotDone { tag, what, .. } => format!("{tag}: {what}"),
      Refusal::Stopped { asked, .. } => asked.clone(),
      Refusal::End { asked, .. } => asked.clone(),
      Refusal::Edge { asked, .. } => asked.clone(),
    }
  }

  /// What stopped it.
  pub fn stopped(&self) -> String {
    match self {
      Refusal::NoTick => "the pattern has no tick".into(),
      Refusal::Value { why, .. } => why.clone(),
      Refusal::Unreadable { why, .. } => why.clone(),
      Refusal::AtLine { line, what, .. } => format!("line {line}: {what}"),
      Refusal::UnknownRule { file: Some(_), rule, looked } => format!("it names the rule {rule}; no file of that name beside it{}", folders(looked, " or")),
      Refusal::UnknownRule { file: None, rule, looked } if looked.is_empty() => format!("no rule is named {rule}{}", folders(looked, "")),
      Refusal::UnknownRule { file: None, rule, looked } => format!("no rule is named {rule}, and no file of that name{}", folders(looked, "")),
      Refusal::NotAPattern { .. } => "it is neither a pattern (RLE, macrocell, gzipped or not) nor a rule (.rule, .table, .tree)".into(),
      Refusal::States { rule, has, needs } => format!("the cells use {needs} states, and {rule} has {has}"),
      Refusal::BeforeOrigin { origin, .. } => format!("the run starts at generation {}", super::values::group(*origin)),
      Refusal::Empty { .. } => "the universe has no live cell".into(),
      Refusal::Gone { .. } => "the file is no longer on the disk".into(),
      Refusal::NoPanel { .. } => "the focus is on the universe, not on a panel".into(),
      Refusal::NoNeighbour { side } => format!("no panel is snapped at the {side} of this one"),
      Refusal::NoView { .. } => "no view was kept under that digit for this pattern".into(),
      Refusal::Unavailable { why, .. } | Refusal::NotDone { why, .. } => why.clone(),
      Refusal::Stopped { why, .. } => format!("the engines' thread stopped ({why})"),
      Refusal::End { left: 0, .. } => {
        "the count of generations ends at 2^62 (∞ in the readout), and the universe stands there: no engine counts past it".into()
      }
      Refusal::Edge { at, .. } => format!(
        "a live cell reached the universe's edge, 2^61 cells from the origin, at generation {}, and no cell lives past it",
        super::values::group(*at)
      ),
      Refusal::End { left, .. } => format!(
        "the count of generations ends at 2^62, and {} {} left to it",
        super::values::group(*left),
        if *left == 1 { "generation is" } else { "generations are" }
      ),
    }
  }

  /// What can be done next, the keys of it by their actions ([`Printed::said`]).
  pub fn next(&self) -> String {
    match self {
      Refusal::NoTick => "Set it with Set the pattern's tick, in the palette [keys.palette]".into(),
      Refusal::Value { .. } => "Type it again".into(),
      Refusal::Unreadable { .. } | Refusal::AtLine { .. } => "The universe on screen is unchanged".into(),
      Refusal::UnknownRule { .. } => "Add the rule's folder in the settings, or choose a rule by name (Choose the rule…)".into(),
      Refusal::NotAPattern { .. } => "Open a pattern or a rule file".into(),
      Refusal::States { .. } => "Choose a rule with as many states; the universe is unchanged".into(),
      Refusal::BeforeOrigin { .. } => "Rewind [run.rewind], or make an earlier generation the start".into(),
      Refusal::Empty { .. } => "Open a pattern [file.open] or draw some cells [edit.draw]".into(),
      Refusal::Gone { .. } => "It stays in the list, marked; open another".into(),
      Refusal::NoPanel { .. } => "Go to a panel first [frame.next]".into(),
      Refusal::NoNeighbour { .. } => "Snap a panel to it first [panel.move, then the arrows]".into(),
      Refusal::NoView { .. } => "Keep one first [view.keep]".into(),
      Refusal::Unavailable { next, .. } | Refusal::NotDone { next, .. } => next.clone(),
      Refusal::Stopped { .. } => "The last frame stays on screen; reload the pattern [file.reload] or open another to run again".into(),
      Refusal::End { .. } => "Rewind [run.rewind], or run to an earlier generation from the palette [keys.palette]".into(),
      Refusal::Edge { .. } => "The universe stays as it is there; rewind [run.rewind], or run to an earlier generation from the palette [keys.palette]".into(),
    }
  }

  /// The one sentence the message row shows, with the keys as they are now.
  pub fn with(&self, keys: &Printed) -> String {
    keys.said(&format!("{}: {}. {}.", self.asked(), self.stopped(), self.next())).into_owned()
  }
  /// The same with the keys the program ships.
  pub fn sentence(&self) -> String {
    self.with(&Keymap::default().printed())
  }

  /// One refusal of every kind, for the test that walks the type.
  pub fn examples() -> Vec<Refusal> {
    let s = String::from;
    vec![
      Refusal::NoTick,
      Refusal::Value { asked: s("Run to a generation"), why: s("1.5 is a fraction") },
      Refusal::Unreadable { file: s("counter.rle"), why: s("access is denied") },
      Refusal::AtLine { file: s("counter.rle"), line: 14, what: s("state 33, and Hutton32b has 32") },
      Refusal::UnknownRule { file: Some(s("loop.rle")), rule: s("Langtons-Loops"), looked: vec![s("D:\\golly\\Rules")] },
      Refusal::UnknownRule { file: None, rule: s("Nonesuch"), looked: vec![] },
      Refusal::NotAPattern { file: s("notes.txt") },
      Refusal::States { rule: s("B3/S23"), has: 2, needs: 32 },
      Refusal::BeforeOrigin { asked: 5, origin: 272 },
      Refusal::Empty { asked: s("Not fitted") },
      Refusal::Gone { file: s("old.rle") },
      Refusal::NoPanel { asked: s("Panel not minimized") },
      Refusal::NoNeighbour { side: s("left") },
      Refusal::NoView { slot: 3 },
      Refusal::Unavailable { asked: s("Not reloaded"), why: s("the pattern came from no file"), next: s("Open a pattern [file.open]") },
      Refusal::NotDone { tag: "Not pasted", what: String::new(), why: s("the clipboard holds no text"), next: s("Copy a pattern as RLE, here or in Golly, and paste it again") },
      Refusal::NotDone { tag: "Not saved", what: s("glider.rle"), why: s("access is denied"), next: s("Save it under another name [file.save]") },
      Refusal::Stopped { asked: s("Not run"), why: s("index out of bounds") },
      Refusal::End { asked: s("Not played"), left: 0 },
      Refusal::End { asked: s("Not run: Step 1,000"), left: 12 },
      Refusal::Edge { asked: s("Stopped at generation 2,305,843,009,213,693,824"), at: 2305843009213693824 },
    ]
  }
}

/// Where else a rule's file was looked for, after what was said before it (`or`).
fn folders(looked: &[String], or: &str) -> String {
  if looked.is_empty() {
    ", and no folder of rules is set".into()
  } else {
    format!("{or} in {}", looked.join(", "))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn what_a_rule_was_looked_for_in_reads_as_a_sentence() {
    let s = |t: &str| t.to_string();
    let of = |file: Option<&str>, looked: &[&str]| Refusal::UnknownRule { file: file.map(s), rule: s("Loops"), looked: looked.iter().map(|d| s(d)).collect() }.stopped();
    assert_eq!(of(None, &[]), "no rule is named Loops, and no folder of rules is set");
    assert_eq!(of(None, &["A", "B"]), "no rule is named Loops, and no file of that name in A, B");
    assert_eq!(of(Some("x.rle"), &[]), "it names the rule Loops; no file of that name beside it, and no folder of rules is set");
    assert_eq!(of(Some("x.rle"), &["A"]), "it names the rule Loops; no file of that name beside it or in A");
  }
}
