//! How a universe gets into the window (ui/spec.html, Patterns and rules): pattern files read
//! and refused with the line that is wrong, rules found by name or by file, the library's
//! folders and what each file's header says, soups.

use std::path::{Path, PathBuf};

use ghl::{Grid, Macrocell, Pattern, Rule};

use crate::{
  app::refusal::{told, Refusal},
  files,
  work::Progress,
};

/// The rules the library knows by name, for completion (B/S notation besides).
pub const NAMED: [&str; 5] = ["Hutton32", "Hutton32b", "Nobili32", "JvN29", "Life"];

/// Where a rule is from.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RuleAt {
  /// one ghl knows by its name, or one written in B/S notation
  Named(String),
  File(PathBuf),
}

/// A pattern read, with its rule and where that is from.
#[derive(Clone, Debug)]
pub struct Opened {
  pub path: PathBuf,
  pub pattern: Pattern,
  pub rule: Rule,
  pub rule_at: RuleAt,
}

/// The kind of a file, by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
  Rle,
  Macrocell,
  Rule,
  Other,
}

/// The kind of `path`, and whether it is gzipped (by its last extension).
pub fn kind(path: &Path) -> (Kind, bool) {
  let name = path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
  let (stem, gz) = match name.strip_suffix(".gz") {
    Some(s) => (s.to_string(), true),
    None => (name, false),
  };
  let k = if stem.ends_with(".rle") {
    Kind::Rle
  } else if stem.ends_with(".mc") {
    Kind::Macrocell
  } else if stem.ends_with(".rule") || stem.ends_with(".table") || stem.ends_with(".tree") {
    Kind::Rule
  } else {
    Kind::Other
  };
  (k, gz)
}

pub fn file_name(path: &Path) -> String {
  path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string())
}

/// Bytes as text, gunzipped where they are gzipped (by their first two bytes).
pub fn text(bytes: Vec<u8>) -> Result<String, String> {
  let bytes = if bytes.starts_with(&[0x1f, 0x8b]) {
    use std::io::Read;
    let mut out = Vec::new();
    flate2::read::MultiGzDecoder::new(&bytes[..]).read_to_end(&mut out).map_err(|e| format!("it is gzipped and could not be unpacked: {e}"))?;
    out
  } else {
    bytes
  };
  String::from_utf8(bytes).map_err(|e| format!("byte {} is not text", e.utf8_error().valid_up_to()))
}

/// The rule that goes by a name of its own, in notation.
pub fn known_as(name: &str) -> Option<&'static str> {
  match name.to_ascii_lowercase().as_str() {
    "life" | "conway's life" => Some("B3/S23"),
    "highlife" => Some("B36/S23"),
    _ => None,
  }
}

/// The rule a pattern names, as Golly reads it: by name (B/S notation, a canonical rule), else a
/// file of that name beside the pattern, then in `dirs`, in order.
pub fn find_rule(name: &str, beside: Option<&Path>, dirs: &[PathBuf]) -> Result<(Rule, RuleAt), Refusal> {
  let name = name.trim();
  let name = if name.is_empty() { "B3/S23" } else { name };
  if let Ok(r) = Rule::named(known_as(name).unwrap_or(name)) {
    let at = RuleAt::Named(r.name().to_string());
    return Ok((r, at));
  }
  let mut looked: Vec<String> = Vec::new();
  let mut places: Vec<PathBuf> = Vec::new();
  if let Some(d) = beside {
    places.push(d.to_path_buf());
  }
  places.extend(dirs.iter().cloned());
  for d in &places {
    for ext in ["rule", "table", "tree"] {
      let p = d.join(format!("{name}.{ext}"));
      if files::exists(&p) {
        return rule_file(&p).map(|r| (r, RuleAt::File(p)));
      }
    }
  }
  for d in dirs {
    looked.push(d.display().to_string());
  }
  Err(Refusal::UnknownRule { file: None, rule: name.to_string(), looked })
}

/// A rule file, read.
pub fn rule_file(path: &Path) -> Result<Rule, Refusal> {
  let f = file_name(path);
  let bytes = files::read(path).map_err(|why| Refusal::Unreadable { file: f.clone(), why })?;
  let t = text(bytes).map_err(|why| Refusal::Unreadable { file: f.clone(), why })?;
  let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
  let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
  Rule::from_rule_text(&t, &stem, &ext).map_err(|e| Refusal::Unreadable { file: f, why: told(e) })
}

/// The first line that holds `needle`, counted from 1.
fn line_of(text: &str, needle: &str) -> Option<usize> {
  let n = needle.trim();
  if n.is_empty() {
    return None;
  }
  text.lines().position(|l| l.contains(n)).map(|i| i + 1)
}

/// The highest state a pattern's cells use.
pub fn max_state(p: &Pattern) -> u32 {
  match p {
    Pattern::Cells(g) => g.cells.iter().copied().max().unwrap_or(0) as u32,
    Pattern::Sparse(c) => c.iter().map(|c| c.1).max().unwrap_or(0) as u32,
    Pattern::Macrocell(m) => m
      .nodes
      .iter()
      .map(|n| match n {
        ghl::io::McNode::Inner(1, s) => s.iter().copied().max().unwrap_or(0) as u32,
        ghl::io::McNode::Inner(..) => 0,
        ghl::io::McNode::Leaf8(b) => u32::from(*b != 0),
      })
      .max()
      .unwrap_or(0),
  }
}

/// The highest state an RLE's cells use, and the first line it is on.
fn rle_states(text: &str) -> (u32, usize) {
  let (mut max, mut at) = (0u32, 0usize);
  let mut prefix: u32 = 0;
  let mut in_header = true;
  // (to the pattern's end, `!`: what follows is text, as Golly reads it; a letter there was taken
  // for a state, and Turing-Machine-3-state.rle's "With" refused as state 23 of Life's 2)
  'lines: for (i, line) in text.lines().enumerate() {
    let l = line.trim();
    if l.starts_with('#') || l.is_empty() {
      continue;
    }
    if in_header && l.starts_with('x') {
      in_header = false;
      continue;
    }
    in_header = false;
    for c in l.chars() {
      let s = match c {
        'o' => Some(1),
        'A'..='X' => Some(prefix * 24 + (c as u32 - 'A' as u32) + 1),
        'p'..='y' => {
          prefix = c as u32 - 'p' as u32 + 1;
          None
        }
        '!' => break 'lines,
        _ => None,
      };
      if !matches!(c, 'p'..='y') {
        prefix = 0;
      }
      if let Some(s) = s {
        if s > max {
          max = s;
          at = i + 1;
        }
      }
    }
  }
  (max, at)
}

/// An RLE's live cells `(x, y, state)` and its box, or the line that is wrong and what is
/// wrong there. Golly's forms: `b`/`.` dead, `o` or `A` to `X` (with a prefix `p` to `y`) a
/// state, `$` a row, a count before any of them, `!` the end.
pub fn rle_cells(text: &str) -> Result<Rle, (usize, String)> {
  let mut cells = Vec::new();
  let (mut w, mut h) = (0usize, 0usize);
  let (mut x, mut y) = (0usize, 0usize);
  let mut header = false;
  let mut count: usize = 0;
  let mut prefix: Option<u32> = None;
  'lines: for (i, line) in text.lines().enumerate() {
    let l = line.trim();
    if l.is_empty() || l.starts_with('#') {
      continue;
    }
    if !header {
      if !l.starts_with('x') {
        return Err((i + 1, format!("the header x = .., y = .. is missing: {l}")));
      }
      let (_, size) = rle_header(l);
      let Some((hw, hh)) = size else { return Err((i + 1, format!("the header's size cannot be read: {l}"))) };
      (w, h) = (hw as usize, hh as usize);
      header = true;
      continue;
    }
    for c in l.chars() {
      match c {
        '0'..='9' => {
          count = count.saturating_mul(10).saturating_add(c as usize - '0' as usize);
          continue;
        }
        'p'..='y' => {
          prefix = Some(c as u32 - 'p' as u32 + 1);
          continue;
        }
        _ => {}
      }
      let n = count.max(1);
      count = 0;
      let state = match c {
        'b' | '.' => Some(0),
        'o' => Some(1),
        'A'..='X' => Some(prefix.unwrap_or(0) * 24 + (c as u32 - 'A' as u32) + 1),
        '$' => {
          y += n;
          x = 0;
          prefix = None;
          continue;
        }
        '!' => break 'lines,
        c if c.is_whitespace() => continue,
        c => return Err((i + 1, format!("{c:?} is not a cell, a run or a row of RLE"))),
      };
      prefix = None;
      if let Some(s) = state {
        if s > 255 {
          return Err((i + 1, format!("state {s} is past 255")));
        }
        if s != 0 {
          for k in 0..n {
            cells.push((x + k, y, s as u8));
          }
        }
        x += n;
        w = w.max(x);
        h = h.max(y + 1);
      }
    }
  }
  if !header {
    return Err((1, "the header x = .., y = .. is missing".into()));
  }
  Ok(Rle { cells, w, h })
}

/// An RLE's live cells `(x, y, state)` and its box.
pub struct Rle {
  pub cells: Vec<(usize, usize, u8)>,
  pub w: usize,
  pub h: usize,
}

/// The rule an RLE's header names, its box, without reading its cells.
pub fn rle_header(text: &str) -> (Option<String>, Option<(u64, u64)>) {
  for line in text.lines() {
    let l = line.trim();
    if l.starts_with('#') || l.is_empty() {
      continue;
    }
    if l.starts_with('x') {
      let mut w = None;
      let mut h = None;
      let mut rule = None;
      for part in l.split(',') {
        if let Some((k, v)) = part.split_once('=') {
          match k.trim() {
            "x" => w = v.trim().parse().ok(),
            "y" => h = v.trim().parse().ok(),
            "rule" => rule = Some(v.trim().to_string()),
            _ => {}
          }
        }
      }
      return (rule, w.zip(h));
    }
    break;
  }
  (None, None)
}

/// The lines before a file's cells: its comments, and the first of a macrocell.
fn head(text: &str) -> impl Iterator<Item = &str> {
  text.lines().take_while(|l| l.starts_with(['#', '[']) || l.trim().is_empty())
}

/// The rule a macrocell file names (its `#R` line, however many comments come before it).
pub fn mc_rule(text: &str) -> Option<String> {
  head(text).find_map(|l| l.strip_prefix("#R").map(|r| r.trim().to_string()))
}

/// Read a pattern file: its cells and its rule, or the refusal that names the line.
pub fn open(path: &Path, rule_dirs: &[PathBuf], progress: &Progress) -> Result<Opened, Refusal> {
  open_under(path, None, rule_dirs, progress)
}

/// [`open`] with the pattern under the rule named in place of its file's own.
pub fn open_under(path: &Path, under: Option<&str>, rule_dirs: &[PathBuf], progress: &Progress) -> Result<Opened, Refusal> {
  let f = file_name(path);
  let (k, _) = kind(path);
  if k == Kind::Other || k == Kind::Rule {
    return Err(Refusal::NotAPattern { file: f });
  }
  if !files::exists(path) {
    return Err(Refusal::Unreadable { file: f, why: "no such file".into() });
  }
  let bytes = files::read_with(path, &|d, t| progress.set(d, t), &|| progress.stopped()).map_err(|why| Refusal::Unreadable { file: f.clone(), why })?;
  let t = text(bytes).map_err(|why| Refusal::Unreadable { file: f.clone(), why })?;
  let beside = path.parent();
  match k {
    Kind::Rle => {
      let (named, _) = rle_header(&t);
      let (rule, rule_at) = find_rule(under.or(named.as_deref()).unwrap_or(""), beside, rule_dirs).map_err(|r| match r {
        Refusal::UnknownRule { rule, looked, .. } => Refusal::UnknownRule { file: Some(f.clone()), rule, looked },
        r => r,
      })?;
      let (max, at) = rle_states(&t);
      if max >= rule.states() {
        return Err(Refusal::AtLine { file: f, line: at, what: format!("state {max}, and {} has {}", rule.name(), rule.states()) });
      }
      let Rle { cells, w, h } = rle_cells(&t).map_err(|(line, what)| Refusal::AtLine { file: f.clone(), line, what })?;
      let pattern = if (w as u64).saturating_mul(h as u64) > 1 << 26 {
        Pattern::Sparse(cells.into_iter().map(|(x, y, s)| ((x as i64, y as i64), s)).collect())
      } else {
        let mut g = Grid::new(w, h);
        for (x, y, s) in cells {
          g.set(x, y, s);
        }
        Pattern::Cells(g)
      };
      Ok(Opened { path: path.to_path_buf(), pattern, rule, rule_at })
    }
    Kind::Macrocell => {
      let (rule, rule_at) = find_rule(under.or(mc_rule(&t).as_deref()).unwrap_or(""), beside, rule_dirs).map_err(|r| match r {
        Refusal::UnknownRule { rule, looked, .. } => Refusal::UnknownRule { file: Some(f.clone()), rule, looked },
        r => r,
      })?;
      let m = Macrocell::parse(&t).map_err(|e| located(&f, &t, told(e)))?;
      let pattern = Pattern::Macrocell(m);
      let max = max_state(&pattern);
      if max >= rule.states() {
        // (the states of single cells stand in the lines of the smallest nodes: "1 nw ne sw se")
        let has = |l: &str| l.strip_prefix("1 ").is_some_and(|l| l.split_whitespace().any(|s| s.parse() == Ok(max)));
        let line = t.lines().position(has).map_or(1, |i| i + 1);
        return Err(Refusal::AtLine { file: f, line, what: format!("state {max}, and {} has {}", rule.name(), rule.states()) });
      }
      Ok(Opened { path: path.to_path_buf(), pattern, rule, rule_at })
    }
    _ => unreachable!(),
  }
}

/// A parser's message as a refusal at the line it quotes.
fn located(file: &str, text: &str, msg: String) -> Refusal {
  let quoted = msg.rsplit_once(": ").map(|(_, q)| q.to_string()).unwrap_or_default();
  match line_of(text, &quoted) {
    Some(line) => Refusal::AtLine { file: file.to_string(), line, what: msg.rsplit_once(": ").map_or(msg.clone(), |(w, _)| w.to_string()) },
    None => Refusal::Unreadable { file: file.to_string(), why: msg },
  }
}

/// A soup of `w` by `h` cells, each live with probability one half in a random live state of the
/// rule's; the same seed gives the same soup (and a square one the soup it always gave).
pub fn soup((w, h): (u32, u32), states: u32, seed: u64) -> Grid {
  let mut g = Grid::new(w as usize, h as usize);
  let mut x = seed ^ 0x9E37_79B9_7F4A_7C15;
  let mut next = || {
    // splitmix64
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
  };
  let live = states.max(2) as u64 - 1;
  for c in g.cells.iter_mut() {
    let r = next();
    if r & 1 == 1 {
      *c = (1 + (r >> 1) % live) as u8;
    }
  }
  g
}

/// What the library shows of a file without opening it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Header {
  pub rule: Option<String>,
  pub size: Option<(u64, u64)>,
  pub population: Option<u128>,
}

/// A file's header, read from its text: the rule, the box and the population (an RLE's cells
/// counted; a macrocell's tree summed).
pub fn header(path: &Path) -> Header {
  let Ok(bytes) = files::read(path) else { return Header::default() };
  let Ok(t) = text(bytes) else { return Header::default() };
  match kind(path).0 {
    Kind::Rle => {
      let (rule, size) = rle_header(&t);
      let population = rle_cells(&t).ok().map(|r| r.cells.len() as u128);
      Header { rule: Some(rule.unwrap_or_else(|| "B3/S23".into())), size, population }
    }
    Kind::Macrocell => {
      let rule = Some(mc_rule(&t).unwrap_or_else(|| "B3/S23".into()));
      let m = Macrocell::parse(&t).ok();
      let (size, population) = m.map(|m| mc_facts(&m)).unwrap_or((None, None));
      Header { rule, size, population }
    }
    _ => Header::default(),
  }
}

/// A macrocell's box and population, from its tree.
fn mc_facts(m: &Macrocell) -> (Option<(u64, u64)>, Option<u128>) {
  // the box and the population need no rule but one with states enough: Hutton32's 32
  let mut u = match ghl::Universe::new(Rule::named("Hutton32").unwrap(), ghl::Config::cpu()) {
    Ok(u) => u,
    Err(_) => return (None, None),
  };
  if u.load(&Pattern::Macrocell(m.clone()), (0, 0)).is_err() {
    return (None, None);
  }
  let b = u.bounding_box();
  (b.map(|b| (b.w, b.h)), Some(u.population()))
}

/// A folder of the library, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
  pub path: PathBuf,
  pub name: String,
  pub folders: Vec<Folder>,
  pub files: Vec<files::Entry>,
}

impl Folder {
  pub fn count(&self) -> usize {
    self.files.len() + self.folders.iter().map(Folder::count).sum::<usize>()
  }
}

/// The patterns under `dir`, folder by folder, `depth` folders down.
pub fn folder(dir: &Path, depth: u32) -> Folder {
  // a program's own "Patterns" folder is named by the folder it is in (research/golly/Patterns reads as golly)
  let own = file_name(dir);
  let name = if own.eq_ignore_ascii_case("patterns") { dir.parent().map(file_name).filter(|n| !n.is_empty() && n != "research").unwrap_or(own) } else { own };
  let mut f = Folder { path: dir.to_path_buf(), name, folders: Vec::new(), files: Vec::new() };
  for e in files::list(dir) {
    if e.dir {
      if depth > 0 {
        let sub = folder(&e.path, depth - 1);
        if sub.count() > 0 {
          f.folders.push(sub);
        }
      }
    } else if matches!(kind(&e.path).0, Kind::Rle | Kind::Macrocell) {
      f.files.push(e);
    }
  }
  f
}

/// The folders the program knows of patterns, and of rules: the project's own, then Hutton32-Computer's and Golly's
/// collection, which the repository holds as submodules (`research/hutton32-computer`, and `research/golly`, the
/// files of Golly 5.1). Rules are looked up in the order
/// `research/tools/sources.py` gives (`rule_dirs`): the project's, the rules it takes out of other repositories
/// (`research/out/rules`, there once it has run), then Golly's. A Golly installed on the machine is not read: its files
/// are the submodule's, and a library that read both would list each of them twice.
pub fn known_folders() -> (Vec<PathBuf>, Vec<PathBuf>) {
  let research = files::repo().join("research");
  let mut patterns = vec![research.join("patterns"), research.join("hutton32-computer"), research.join("golly").join("Patterns")];
  let mut rules = vec![research.join("rules"), research.join("out").join("rules"), research.join("golly").join("Rules")];
  patterns.retain(|p| files::is_dir(p));
  rules.retain(|p| files::is_dir(p));
  (patterns, rules)
}

/// The default preset: the squares of the Hutton32 computer (650 × 423 cells), the pattern the
/// main window's drawing shows.
pub fn preset() -> PathBuf {
  files::repo().join("research").join("hutton32-computer").join("misc").join("squares.rle")
}

/// Hutton32b's 8-bit counter, a tick of [`COUNTER_TICK`] generations.
pub fn counter() -> PathBuf {
  files::repo().join("research").join("patterns").join("presets").join("hutton32b_8bit_counter.rle")
}
pub const COUNTER_TICK: u64 = 272;

/// A path as a playlist entry gives it: as typed, or, where it is relative, in the first of the library's folders
/// that holds it (`research/patterns`, `research/hutton32-computer`, then Golly's collection, `research/golly/Patterns`).
pub fn library_path(typed: &str) -> PathBuf {
  let p = files::expand(typed);
  if p.is_relative() {
    if let Some(found) = known_folders().0.into_iter().map(|d| d.join(&p)).find(|q| q.exists()) {
      return found;
    }
  }
  p
}

/// Whether there is a file of what [`library_path`] takes `typed` for.
pub fn in_library(typed: &str) -> bool {
  library_path(typed).is_file()
}

#[cfg(test)]
mod tests {
  /// What follows an RLE's end (`!`) is text, as Golly reads it: its letters are no states
  /// (Turing-Machine-3-state.rle ends in an email: "With" was taken for state 23 and refused).
  #[test]
  fn text_after_the_end_of_an_rle_is_no_state() {
    let rle = "#C a pattern\nx = 2, y = 1, rule = B3/S23\n2o!\n\nDate: Thu Mar 2, 2000\nWith 2 1's on the tape\n";
    assert_eq!(super::rle_states(rle), (1, 3));
    let cells = super::rle_cells(rle).unwrap();
    assert_eq!(cells.cells.len(), 2);
  }
}
