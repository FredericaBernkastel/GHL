//! The palette (ui/spec.html, Palette and keys): a line to type in, and the commands that match
//! it, each with its key; or, for a command that needs a value, the value, with completion.

use std::ops::Range;

use controls::Edit;

/// What the palette's line is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
  /// finding a command by name
  Commands,
  /// the value of `action`
  Value { action: String, ask: Ask },
}

/// The kinds of value a command asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
  /// a count of generations
  Count,
  /// a power of two of generations (a frame's)
  Stride,
  /// a cell
  Cell,
  /// a rule
  Rule,
  /// a path to a pattern
  Path,
  /// a soup's side, rule and seed
  Soup,
  /// one of the recent patterns
  Recent,
  /// a level of light
  Nits,
  /// a strength of glow
  Glow,
  /// states of the rule
  States,
  /// a scale
  Scale,
  /// how many frames a second a run is drawn with
  Frames,
  /// an engine to hold the run on, or none
  Engine,
  /// a visual to open, or close
  Visual,
  /// a case of the paper's logs
  Case,
  /// a state of the rule for the pencil to draw with, in a honeycomb of them all
  State,
  /// where the pattern is to be saved
  Save,
  /// the rule of a new universe
  New,
  /// a name to keep what is on screen under
  Arrangement,
  /// the name of an arrangement to bring back
  Arranged,
}

impl Ask {
  pub fn prompt(self) -> &'static str {
    match self {
      Ask::Count => "generations: 65536, 2^16, 1e6, 272*16, 16 ticks",
      Ask::Stride => "generations a frame, a power of two: 4096, 2^12",
      Ask::Cell => "a cell: x,y (1024,-7, 2^40,0)",
      Ask::Rule => "a rule: B3/S23, a name, or a path to a .rule, .table or .tree file",
      Ask::Path => "a pattern: a path, completed from the disk (<file.open> again: Windows' dialog)",
      Ask::Soup => "side, rule, seed: 512, 512 B3/S23, 512 B3/S23 7",
      Ask::Recent => "a recent pattern, newest first",
      Ask::Nits => "nits: 600, 1000",
      Ask::Glow => "none, 1.5, 3.4 (the reference's)",
      Ask::States => "the states that glow: all, none, 1 3 5-7",
      Ask::Engine => "an engine to hold the run on, or release it to race again",
      Ask::Scale => "3 pixels a cell, 1.5 cells a pixel, 2^10.5",
      Ask::Frames => "at most so many a second while a universe plays: 240; display, for one a refresh; no cap",
      Ask::Visual => "by its name or what it shows; Enter opens it, or closes one that is open",
      Ask::Case => "a case of the paper's by its pattern, its rule or its run length: squares hutton32 65536",
      Ask::State => "its number, a part of its name, or the arrows",
      Ask::Save => "a file: .rle or .mc, either with .gz (<file.save> again: Windows' dialog)",
      Ask::New => "the rule it has: B3/S23, a name, or a path to a .rule, .table or .tree file",
      Ask::Arrangement => "a name: the panels, the visuals and the overlays on screen are kept under it",
      Ask::Arranged => "by its name: the panels, the visuals and the overlays stand as it has them",
    }
  }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette {
  pub mode: Mode,
  pub text: Edit,
  /// the row chosen among the matches
  pub selected: usize,
  /// the commands that apply to what is under the pointer, listed first (opened by the right
  /// button)
  pub first: Vec<String>,
}

impl Palette {
  pub fn commands() -> Palette {
    Palette { mode: Mode::Commands, text: Edit::default(), selected: 0, first: Vec::new() }
  }
  pub fn value(action: &str, ask: Ask, text: String) -> Palette {
    Palette { mode: Mode::Value { action: action.to_string(), ask }, text: Edit::new(text), selected: 0, first: Vec::new() }
  }
}

/// How well `query` matches `label`: `None` for not at all; lower is better. Words that begin
/// with the query's letters first, then the letters as a run anywhere, then in order with gaps.
pub fn score(query: &str, label: &str) -> Option<u32> {
  found(query, label).map(|f| f.0)
}

/// [`score`], and which of the label's letters were found, in runs of bytes.
pub fn found(query: &str, label: &str) -> Option<(u32, Vec<Range<usize>>)> {
  let small = |c: char| c.to_lowercase().next().unwrap_or(c);
  let q: Vec<char> = query.trim().chars().map(small).collect();
  if q.is_empty() {
    return Some((1000, Vec::new()));
  }
  // the label's letters, each with where it stands
  let l: Vec<(usize, char)> = label.char_indices().map(|(i, c)| (i, small(c))).collect();
  let of = |at: &[usize]| {
    let mut v: Vec<Range<usize>> = Vec::new();
    for &k in at {
      let r = l[k].0..l.get(k + 1).map_or(label.len(), |n| n.0);
      match v.last_mut() {
        Some(o) if o.end == r.start => o.end = r.end,
        _ => v.push(r),
      }
    }
    v
  };
  let run = |from: usize| l.len() >= from + q.len() && l[from..from + q.len()].iter().zip(&q).all(|((_, a), b)| a == b);
  let whole = |from: usize| of(&(from..from + q.len()).collect::<Vec<_>>());
  if run(0) {
    return Some((0, whole(0)));
  }
  let begins = |k: usize| l[k].1.is_alphanumeric() && (k == 0 || !l[k - 1].1.is_alphanumeric());
  let words: Vec<usize> = (0..l.len()).filter(|&k| begins(k)).collect();
  if let Some(&k) = words.iter().find(|&&k| run(k)) {
    return Some((10, whole(k)));
  }
  if let Some(k) = (0..l.len()).find(|&k| run(k)) {
    return Some((20, whole(k)));
  }
  // initials: "rtg" for "Run to a generation"
  let q: Vec<char> = q.into_iter().filter(|c| !c.is_whitespace()).collect();
  if words.len() >= q.len() && words.iter().zip(&q).all(|(&k, c)| l[k].1 == *c) {
    return Some((30, of(&words[..q.len()])));
  }
  // in order, with gaps: the fewer gaps the better
  let (mut i, mut gaps) = (0, 0);
  let mut at: Vec<usize> = Vec::new();
  for &c in &q {
    i += l[i..].iter().position(|(_, b)| *b == c)?;
    gaps += u32::from(at.last().is_some_and(|p| i > p + 1));
    at.push(i);
    i += 1;
  }
  Some((40 + gaps, of(&at)))
}

/// A row of the palette.
#[derive(Clone, Debug, PartialEq)]
pub struct PaletteRow {
  pub label: String,
  /// what of it was found by what is typed
  pub lit: Vec<Range<usize>>,
  /// after it, fainter: more of what it is
  pub note: Option<String>,
  pub key: Option<String>,
  /// where it is from, how it stands: at its right, before its key
  pub tag: Option<String>,
  pub icon: String,
  /// a pictogram of its own in place of a kit icon: its key and its drawing (the visuals')
  pub svg: Option<(&'static str, &'static str)>,
  /// it is a file's name or a rule's code
  pub mono: bool,
  /// the action it runs (commands), or the value it gives (completions)
  pub action: Option<String>,
  pub value: Option<String>,
  pub enabled: Result<(), String>,
}

impl PaletteRow {
  pub fn new(label: impl Into<String>) -> PaletteRow {
    PaletteRow { label: label.into(), lit: Vec::new(), note: None, key: None, tag: None, icon: String::new(), svg: None, mono: false, action: None, value: None, enabled: Ok(()) }
  }
  pub fn icon(mut self, icon: &str) -> PaletteRow {
    self.icon = icon.into();
    self
  }
  /// It gives this value.
  pub fn gives(mut self, value: impl Into<String>) -> PaletteRow {
    self.value = Some(value.into());
    self
  }
  pub fn tag(mut self, tag: Option<String>) -> PaletteRow {
    self.tag = tag;
    self
  }
  pub fn note(mut self, note: Option<String>) -> PaletteRow {
    self.note = note;
    self
  }
  pub fn if_so(mut self, enabled: Result<(), String>) -> PaletteRow {
    self.enabled = enabled;
    self
  }
}

/// How many states a row of the honeycomb has.
pub const COMB: usize = 16;

/// The states of the rule as the honeycomb of them is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct CombScene {
  /// each state's colour; and how large the rule's pictures of them are, where it has some
  pub colours: Vec<[u8; 3]>,
  pub pictures: Option<super::scene::Pictures>,
  /// the one the pencil draws with, and the one the keys are on
  pub drawn: usize,
  pub at: usize,
  /// what the rule calls each, where it names them ([`CombScene::name`]); and whether what is typed is none of them
  pub names: Vec<String>,
  pub unknown: bool,
}

impl CombScene {
  /// What the rule calls a state, where it says it.
  pub fn name(&self, state: usize) -> Option<&str> {
    self.names.get(state).map(String::as_str).filter(|n| !n.is_empty())
  }
}

/// The palette as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct PaletteScene {
  /// the command whose value is asked for, and what it takes
  pub ask: Option<(String, String)>,
  pub text: Edit,
  pub rows: Vec<PaletteRow>,
  pub selected: usize,
  /// what the rows are, said at its foot; and what Enter does with one, or with what is typed: nothing, where it takes a row and there is none
  pub what: String,
  pub enter: Option<&'static str>,
  /// the states of the rule in place of rows
  pub comb: Option<CombScene>,
}

impl Ask {
  /// What its rows are, one and many, and what Enter does with one.
  pub fn rows(self) -> (&'static str, &'static str, &'static str) {
    match self {
      Ask::Path => ("file or folder", "files and folders", "open it"),
      Ask::Recent => ("pattern", "patterns", "open it"),
      Ask::Rule => ("rule", "rules", "take it"),
      Ask::Engine => ("engine", "engines", "hold it"),
      Ask::Visual => ("visual", "visuals", "open or close it"),
      Ask::Case => ("case", "cases", "find it"),
      Ask::Frames => ("rate", "rates", "take it"),
      Ask::Save => ("file or folder", "files and folders", "save it"),
      Ask::New => ("rule", "rules", "make it"),
      Ask::State => ("", "", "draw with it"),
      Ask::Arrangement => ("arrangement", "arrangements", "keep it"),
      Ask::Arranged => ("arrangement", "arrangements", "bring it back"),
      _ => ("", "", "give it"),
    }
  }
}

/// The longest prefix all of `items` share.
pub fn common_prefix(items: &[String]) -> String {
  let Some(first) = items.first() else { return String::new() };
  let mut n = first.len();
  for s in &items[1..] {
    n = n.min(first.chars().zip(s.chars()).take_while(|(a, b)| a.eq_ignore_ascii_case(b)).map(|(a, _)| a.len_utf8()).sum());
  }
  first[..n].to_string()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_letters_found_are_told_where_they_stand() {
    let of = |q: &str, l: &str| found(q, l).map(|(s, v)| (s, v.into_iter().map(|r| l[r].to_string()).collect::<Vec<_>>()));
    let say = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(of("fra", "As fast as the frames allow"), Some((10, say(&["fra"]))));
    assert_eq!(of("RTG", "Run to a generation…"), None.or(of("rtg", "Run to a generation…")));
    assert_eq!(of("rtag", "Run to a generation…"), Some((30, say(&["R", "t", "a", "g"]))));
    assert_eq!(of("run to", "Run to a generation…"), Some((0, say(&["Run to"]))));
    assert_eq!(of("ptrn", "Fit the pattern"), Some((42, say(&["p", "t", "rn"]))), "those that stand together as one");
    assert_eq!(of("²", "a²"), Some((20, say(&["²"]))), "a letter of more than a byte");
  }

  #[test]
  fn a_few_letters_find_a_command() {
    assert!(score("run to", "Run to a generation…").unwrap() < score("run to", "Back to the start").unwrap_or(999));
    assert_eq!(score("rtag", "Run to a generation…"), Some(30));
    assert!(score("zzz", "Play or pause").is_none());
    assert!(score("fit", "Fit the pattern").is_some());
  }
}
