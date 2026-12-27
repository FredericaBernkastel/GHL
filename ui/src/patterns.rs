//! How a universe gets into the window (ui/spec.html, Patterns and rules): pattern files read
//! and refused with the line that is wrong, rules found by name or by file, the library's
//! folders and what each file's header says, soups.

use std::path::{Path, PathBuf};

use ghl::{Grid, Macrocell, Pattern, Rule};

use crate::{
  app::{
    edit::size_words,
    refusal::{told, Refusal},
    values,
  },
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
  /// the cell the pattern's first is put on: (0, 0), or where it was as this program saved it
  pub at: (i64, i64),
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

/// A rule as a person names one: by its file, else as [`find_rule`] finds one.
pub fn rule_by(text: &str, beside: Option<&Path>, dirs: &[PathBuf]) -> Result<(Rule, RuleAt), Refusal> {
  let path = files::expand(text);
  match kind(&path).0 {
    Kind::Rule => rule_file(&path).map(|r| (r, RuleAt::File(path))),
    _ => find_rule(text, beside, dirs),
  }
}

/// The rule a pattern is opened under in place of the one its file names.
#[derive(Clone, Debug)]
pub enum Under {
  /// by its name, or its file
  Named(String),
  /// one that is at hand
  This(Rule, RuleAt),
}

/// The rule a file's pattern gets: `under`, where one is, else the one it names.
fn rule_of(under: Option<&Under>, named: Option<&str>, beside: Option<&Path>, dirs: &[PathBuf]) -> Result<(Rule, RuleAt), Refusal> {
  match under {
    Some(Under::This(rule, at)) => Ok((rule.clone(), at.clone())),
    Some(Under::Named(n)) => rule_by(n, beside, dirs),
    None => find_rule(named.unwrap_or(""), beside, dirs),
  }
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
  use ghl::io::McNode;
  match p {
    Pattern::Cells(g) => g.cells.iter().copied().max().unwrap_or(0) as u32,
    Pattern::Sparse(c) => c.iter().map(|c| c.1).max().unwrap_or(0) as u32,
    Pattern::Macrocell(m) => m
      .nodes
      .iter()
      .map(|n| match n {
        McNode::Inner(1, s) => s.iter().copied().max().unwrap_or(0) as u32,
        McNode::Inner(..) => 0,
        McNode::Leaf8(b) => u32::from(*b != 0),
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
  rle_cells_within(text, MOST_LIVE)
}

/// The most live cells an RLE file is read of: 24 bytes each until the universe has them, and a count says whatever was typed.
const MOST_LIVE: usize = 1 << 27;
/// How far from its first cell an RLE's cells may lie: a universe is as many cells wide.
const FARTHEST: usize = 1 << 62;

/// [`rle_cells`] of a text with no more than `most` live cells.
pub fn rle_cells_within(text: &str, most: usize) -> Result<Rle, (usize, String)> {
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
        '$' if y.saturating_add(n) > FARTHEST => return Err((i + 1, "its rows go on past the universe's edge".into())),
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
        if x.saturating_add(n) > FARTHEST {
          return Err((i + 1, "a row goes on past the universe's edge".into()));
        }
        if s != 0 {
          if cells.len().saturating_add(n) > most {
            return Err((i + 1, format!("more than {} of its cells live", values::group(most as u64))));
          }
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
pub fn open_under(path: &Path, under: Option<&Under>, rule_dirs: &[PathBuf], progress: &Progress) -> Result<Opened, Refusal> {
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
      let (rule, rule_at) = rule_of(under, named.as_deref(), beside, rule_dirs).map_err(|r| match r {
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
      Ok(Opened { path: path.to_path_buf(), pattern, rule, rule_at, at: Wrote::read(&t).map_or((0, 0), |w| w.corner) })
    }
    Kind::Macrocell => {
      let (rule, rule_at) = rule_of(under, mc_rule(&t).as_deref(), beside, rule_dirs).map_err(|r| match r {
        Refusal::UnknownRule { rule, looked, .. } => Refusal::UnknownRule { file: Some(f.clone()), rule, looked },
        r => r,
      })?;
      let m = Macrocell::parse(&t).map_err(|e| located(&f, &t, told(e)))?;
      let at = Wrote::read(&t).map_or((0, 0), |w| root_at(&m, w.corner));
      let pattern = Pattern::Macrocell(m);
      let max = max_state(&pattern);
      if max >= rule.states() {
        // (the states of single cells stand in the lines of the smallest nodes: "1 nw ne sw se")
        let has = |l: &str| l.strip_prefix("1 ").is_some_and(|l| l.split_whitespace().any(|s| s.parse() == Ok(max)));
        let line = t.lines().position(has).map_or(1, |i| i + 1);
        return Err(Refusal::AtLine { file: f, line, what: format!("state {max}, and {} has {}", rule.name(), rule.states()) });
      }
      Ok(Opened { path: path.to_path_buf(), pattern, rule, rule_at, at })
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

/// The cells of a new universe: none.
pub fn nothing() -> Grid {
  Grid::new(1, 1)
}

/// What this program says of a pattern it saved, on a line of its own among the file's comments: at which generation, and where in the
/// universe the upper left corner of its live cells' box was. (Golly reads both out of an RLE's `#CXRLE` line, which is there for it. That line
/// is not taken for this one: the patterns of the library that have it are opened at (0, 0), as they always were.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wrote {
  pub generation: u64,
  pub corner: (i64, i64),
}

const WROTE: &str = "#C saved by GHL: ";

impl Wrote {
  fn line(&self) -> String {
    format!("{WROTE}generation {}, corner {},{}", self.generation, self.corner.0, self.corner.1)
  }
  /// The line in a file's text, where it is one this program wrote.
  pub fn read(text: &str) -> Option<Wrote> {
    let l = head(text).find_map(|l| l.strip_prefix(WROTE))?;
    let (g, c) = l.strip_prefix("generation ")?.split_once(", corner ")?;
    let (x, y) = c.trim().split_once(',')?;
    // (within the universe: a line changed by hand puts no cell past its edge)
    let within = |v: i64| (-(1i64 << 61)..1 << 61).contains(&v).then_some(v);
    Some(Wrote { generation: g.parse().ok()?, corner: (within(x.parse().ok()?)?, within(y.parse().ok()?)?) })
  }
}

/// The box of a macrocell's live cells from its root's corner: its first column and row, and past its last. None where nothing lives.
pub fn mc_box(m: &Macrocell) -> Option<[i128; 4]> {
  use ghl::io::McNode;
  let mut boxes: Vec<Option<[i128; 4]>> = Vec::with_capacity(m.nodes.len());
  // (the four parts of a node, each half its side)
  let of = |half: i128, part: &dyn Fn(usize) -> Option<[i128; 4]>| {
    (0..4)
      .filter_map(|i| {
        let (dx, dy) = ((i & 1) as i128 * half, (i >> 1) as i128 * half);
        part(i).map(|[x0, y0, x1, y1]| [x0 + dx, y0 + dy, x1 + dx, y1 + dy])
      })
      .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
  };
  for n in &m.nodes {
    let b = match n {
      McNode::Leaf8(0) => None,
      McNode::Leaf8(bits) => {
        let rows = |y: i128| bits >> (8 * y) & 255 != 0;
        let columns = |x: i128| bits & 0x0101_0101_0101_0101 << x != 0;
        let ends = |is: &dyn Fn(i128) -> bool| (0..8).filter(|&i| is(i)).fold((8, 0), |(a, b), i| (a.min(i), b.max(i + 1)));
        let ((x0, x1), (y0, y1)) = (ends(&columns), ends(&rows));
        Some([x0, y0, x1, y1])
      }
      McNode::Inner(1, s) => of(1, &|i| (s[i] != 0).then_some([0, 0, 1, 1])),
      McNode::Inner(l, c) => of(1i128 << (l - 1).min(120), &|i| (c[i] as usize).checked_sub(1).and_then(|k| boxes.get(k).copied().flatten())),
    };
    boxes.push(b);
  }
  boxes.last().copied().flatten()
}

/// Where a macrocell's root goes for the first corner of its live cells to come to `corner`.
pub fn root_at(m: &Macrocell, corner: (i64, i64)) -> (i64, i64) {
  let Some([x0, y0, ..]) = mc_box(m) else { return (0, 0) };
  let of = |c: i64, from: i128| i64::try_from(c as i128 - from).unwrap_or(0);
  (of(corner.0, x0), of(corner.1, y0))
}

/// What a pattern's file says besides its cells, which is kept as they are written anew: its comments, and what follows an RLE's end.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Remarks {
  head: Vec<String>,
  tail: String,
}

impl Remarks {
  pub fn of(text: &str, kind: Kind) -> Remarks {
    let mut head = Vec::new();
    for l in text.lines() {
      let t = l.trim_end();
      if t.starts_with('#') {
        // (what is written anew: the rule, the generation, where it was)
        let own = t.starts_with(WROTE) || t.starts_with("#CXRLE") || ["#R", "#r", "#G", "#P", "#F"].iter().any(|k| t.starts_with(k));
        if !own {
          head.push(t.to_string());
        }
      } else if !t.is_empty() && !t.starts_with('[') {
        break;
      }
    }
    let tail = match kind {
      Kind::Rle => text.lines().skip_while(|l| l.trim_start().starts_with('#') || l.trim().is_empty()).collect::<Vec<_>>().join("\n").split_once('!').map_or(String::new(), |t| t.1.trim_end().to_string()),
      _ => String::new(),
    };
    Remarks { head, tail }
  }
}

/// The most cells the box of a pattern written as RLE has: the engine writes it from all of them, a byte each.
const MOST_RLE: u128 = 1 << 30;

/// A pattern to be written to a file: the universe that has it, the name its rule is found by, and what is kept of the file it was opened from.
pub struct Writes<'a> {
  pub of: &'a ghl::Universe,
  pub rule: &'a str,
  pub remarks: &'a Remarks,
}

impl Writes<'_> {
  /// The file's bytes, for a name of this `kind`, gzipped or not.
  pub fn bytes(&self, (kind, gz): (Kind, bool)) -> Result<Vec<u8>, String> {
    let format = if kind == Kind::Macrocell { ghl::Format::Macrocell } else { ghl::Format::Rle };
    let b = self.of.bounding_box();
    if let Some(b) = b.filter(|b| format == ghl::Format::Rle && b.w as u128 * b.h as u128 > MOST_RLE) {
      return Err(format!("its box is {} cells, and an RLE is written of {} at the most", size_words(b.w, b.h), values::group(MOST_RLE)));
    }
    let mut out = Vec::new();
    self.of.save(format, &mut out).map_err(told)?;
    let cells = String::from_utf8(out).map_err(|e| e.to_string())?;
    let wrote = Wrote { generation: self.of.generation(), corner: b.map_or((0, 0), |b| (b.x, b.y)) };
    let mut remarks: Vec<&str> = self.remarks.head.iter().map(String::as_str).collect();
    let line = wrote.line();
    remarks.push(&line);
    let remarks = remarks.join("\n");
    // (the engine names the rule by its own name; one from a file is found by the file's)
    let text = match format {
      ghl::Format::Macrocell => {
        let (first, rest) = cells.split_once('\n').unwrap_or((&cells, ""));
        let rest: Vec<&str> = rest.lines().skip_while(|l| l.starts_with('#')).collect();
        format!("{first}\n#R {}\n#G {}\n{remarks}\n{}\n", self.rule, wrote.generation, rest.join("\n"))
      }
      ghl::Format::Rle => {
        let (head, body) = cells.split_once('\n').unwrap_or((&cells, "!\n"));
        let size = head.split(", rule").next().unwrap_or(head);
        let golly = format!("#CXRLE Pos={},{} Gen={}", wrote.corner.0, wrote.corner.1, wrote.generation);
        format!("{golly}\n{remarks}\n{size}, rule = {}\n{}{}\n", self.rule, body.trim_end(), self.remarks.tail)
      }
    };
    if !gz {
      return Ok(text.into_bytes());
    }
    use std::io::Write;
    let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(text.as_bytes()).and_then(|()| z.finish()).map_err(|e| e.to_string())
  }
}

/// A file's name of a pattern's, without what a disk takes for something else.
pub fn as_a_file(name: &str) -> String {
  let of: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '-' } else { c }).collect();
  let of = of.trim_matches([' ', '.']).to_string();
  if of.is_empty() { "untitled".into() } else { of }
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

  use super::*;
  use ghl::{Config, Universe};

  fn universe(rule: &str, cells: &[((i64, i64), u8)]) -> Universe {
    let mut u = Universe::new(Rule::named(rule).unwrap(), Config::cpu()).unwrap();
    u.set_cells(cells);
    u
  }
  /// What a universe has in a rectangle about the origin.
  fn cells(u: &Universe) -> Vec<u8> {
    let mut g = Grid::new(400, 400);
    u.read_region(ghl::Rect::new(-200, -200, 400, 400), &mut g.cells);
    g.cells
  }

  /// spec: edit.save
  #[test]
  fn a_pattern_written_and_read_again_has_the_same_cells_at_the_same_places_in_every_kind_of_file() {
    let dir = files::Scratch::new("patterns");
    for (rule, of) in [("B3/S23", 1u8), ("Hutton32b", 29)] {
      let u = universe(rule, &[((-37, -5), 1), ((-36, -5), of), ((150, 199), of), ((0, 0), 1), ((-200, 13), of)]);
      let remarks = Remarks::of("#N Three\n#C one, two!\n#CXRLE Pos=1,2\n#r 23/3\nx = 1, y = 1\no!\n\nby hand: 3!\n", Kind::Rle);
      assert_eq!((remarks.head.as_slice(), remarks.tail.as_str()), (&["#N Three".to_string(), "#C one, two!".to_string()][..], "\n\nby hand: 3!"));
      for name in ["a.rle", "a.mc", "b.rle.gz", "b.mc.gz"] {
        let p = dir.at(name);
        let bytes = Writes { of: &u, rule, remarks: &remarks }.bytes(kind(&p)).unwrap();
        files::write(&p, &bytes).unwrap();
        let o = open(&p, &[], &Progress::default()).unwrap_or_else(|r| panic!("{name}: {}", r.sentence()));
        let mut v = Universe::new(o.rule, Config::cpu()).unwrap();
        v.load(&o.pattern, o.at).unwrap();
        assert!(cells(&u) == cells(&v), "{name} of {rule}, put at {:?}", o.at);
        assert_eq!((v.population(), v.bounding_box()), (u.population(), u.bounding_box()), "{name}");
        // (written once more, its remarks are there once)
        let t = text(files::read(&p).unwrap()).unwrap();
        let again = Remarks::of(&t, kind(&p).0);
        assert_eq!(again.head, remarks.head, "{name}");
        assert_eq!(again.tail.trim(), if name.contains("rle") { "by hand: 3!" } else { "" }, "{name}");
        assert_eq!(Wrote::read(&t), Some(Wrote { generation: 0, corner: (-200, -5) }));
      }
    }
  }

  #[test]
  fn a_file_that_another_program_wrote_is_opened_at_the_origin() {
    assert_eq!(Wrote::read("#CXRLE Pos=-12,-10 Gen=17\nx = 1, y = 1, rule = B3/S23\no!\n"), None);
    assert_eq!(Wrote::read("x = 1, y = 1\no!\n#C saved by GHL: generation 1, corner 2,3\n"), None, "after its cells it is a word like others");
    assert_eq!(Wrote::read("#C saved by GHL: generation 1, corner 9223372036854775807,3\n"), None, "past the edge");
    assert_eq!(as_a_file("soup 512×512, seed 7"), "soup 512×512, seed 7");
    assert_eq!((as_a_file("soup:64:1").as_str(), as_a_file(" a/b?. ").as_str(), as_a_file("...").as_str()), ("soup-64-1", "a-b-", "untitled"));
  }
}
