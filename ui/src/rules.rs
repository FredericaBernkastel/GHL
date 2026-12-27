//! The rules the library holds, as the Rules window reads them (ui/spec.html, The Rules window; `rules.*`):
//! the list, folder by folder; a rule's text as it was written, each line told by what it is; and what the
//! rule amounts to, counted from the text and from the rule the engine makes of it.

use std::{collections::HashSet, path::PathBuf, sync::Arc};

use ghl::{
  rule::{parse_bs, Inversion},
  Neighbourhood, Network, Rule,
};

pub use crate::patterns::RuleAt;
use crate::{
  app::{refusal::told, values::group},
  files, patterns,
  vis::NetInfo,
};

/// What stands at a rule's right in the list: its circuit's gates, or the form it is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
  Gates(u32),
  Table,
  Tree,
  /// a file of Golly's may give a rule as a table with a tree beside it: it is the table
  Both,
  Notation,
  /// the file could not be read as a rule
  Unread,
}

impl Form {
  pub fn words(self) -> String {
    match self {
      Form::Gates(n) => format!("{} gates", group(n as u64)),
      Form::Table => "a table".into(),
      Form::Tree => "a tree".into(),
      Form::Both => "a table and a tree".into(),
      Form::Notation => "B/S notation".into(),
      Form::Unread => "not read".into(),
    }
  }
}

/// A rule of the list, and a folder of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
  pub name: String,
  pub at: RuleAt,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
  pub title: String,
  pub rules: Vec<Row>,
}

/// Life, and von Neumann's family as ghl holds it: each rule's name and its table.
pub const LIFE: &str = "B3/S23";
const FAMILY: [(&str, &str); 4] =
  [("Hutton32", ghl::rule::HUTTON32_TABLE), ("Hutton32b", ghl::rule::HUTTON32B_RULE), ("Nobili32", ghl::rule::NOBILI32_TABLE), ("JvN29", ghl::rule::JVN29_TABLE)];

/// The heads of the rules ghl knows by name, and of the rule that runs where no folder has it.
pub const BY_NAME: &str = "In ghl, by name";
pub const RUNNING: &str = "Running now";

/// What a folder of rules is called: Golly's, the other repositories', the project's; else by its last two names.
fn title(dir: &std::path::Path) -> String {
  let repo = files::repo().join("research");
  let own = [(repo.join("golly").join("Rules"), "Golly's rules"), (repo.join("out").join("rules"), "Other repositories' rules"), (repo.join("rules"), "research/rules")];
  if let Some((_, t)) = own.iter().find(|(d, _)| d == dir) {
    return t.to_string();
  }
  let last: Vec<String> = dir.components().rev().take(2).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
  last.into_iter().rev().collect::<Vec<_>>().join("/")
}

/// The files of rules a folder holds.
pub fn in_folder(dir: &std::path::Path) -> Vec<PathBuf> {
  files::list(dir).into_iter().filter(|e| !e.dir && patterns::kind(&e.path).0 == patterns::Kind::Rule).map(|e| e.path).collect()
}

/// Every rule: those ghl knows by name, with the one that runs among them where it is written in B/S notation;
/// then each folder's, in the order the library looks in them, by name; a rule once, where it is found first. A
/// rule that runs from a file no folder of the library's holds (beside its pattern, or dropped on the window)
/// stands before them all.
pub fn library(dirs: &[PathBuf], running: &RuleAt) -> Vec<Folder> {
  let mut seen: HashSet<String> = HashSet::new();
  let mut out: Vec<Folder> = Vec::new();
  let stem = |p: &std::path::Path| p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
  if let RuleAt::File(p) = running {
    if !dirs.iter().any(|d| p.parent() == Some(d)) {
      let name = stem(p);
      seen.insert(name.to_lowercase());
      out.push(Folder { title: RUNNING.into(), rules: vec![Row { name, at: running.clone() }] });
    }
  }
  let mut named: Vec<Row> = Vec::new();
  let run = if let RuleAt::Named(n) = running { Some(n.as_str()) } else { None };
  for n in std::iter::once(LIFE).chain(FAMILY.iter().map(|f| f.0)).chain(run) {
    if seen.insert(n.to_lowercase()) {
      named.push(Row { name: n.to_string(), at: RuleAt::Named(n.to_string()) });
    }
  }
  out.push(Folder { title: BY_NAME.into(), rules: named });
  for d in dirs {
    let mut rows: Vec<Row> = in_folder(d).into_iter().map(|p| Row { name: stem(&p), at: RuleAt::File(p) }).collect();
    rows.sort_by_key(|r| r.name.to_lowercase());
    // (the running rule's own file is in the list whatever else has its name)
    rows.retain(|r| seen.insert(r.name.to_lowercase()) || r.at == *running);
    if !rows.is_empty() {
      out.push(Folder { title: title(d), rules: rows });
    }
  }
  out
}

// ---- a rule as it was written --------------------------------------------------------------------------

/// What a piece of a line is, by which it is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
  /// a comment, from its `#` on
  Note,
  /// `@TABLE` and the like, with what follows on its line
  Section,
  /// `n_states:` and the like, and the value after it
  Key,
  Value,
  /// `var a = {…}`
  Variable,
  /// a line of the table, or a node of the tree
  Transition,
  Text,
}

/// A line of a file: its pieces, one after another.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
  pub pieces: Vec<(Kind, String)>,
}

impl Line {
  pub fn text(&self) -> String {
    self.pieces.iter().map(|p| p.1.as_str()).collect()
  }
}

/// A rule's text, and what is counted in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Written {
  pub lines: Vec<Line>,
  /// what its file says it is: the first paragraph under its name, with the next where that is a line's end long
  pub about: String,
  /// whether it has a table and a tree, or is a name in B/S notation
  pub table: bool,
  pub tree: bool,
  pub notation: bool,
  /// the states and the neighbourhood as its head gives them
  pub states: Option<u32>,
  pub nbhd: Option<Neighbourhood>,
  /// `symmetries`, where it is a table
  pub symmetries: Option<String>,
  pub transitions: u64,
  pub variables: u64,
  pub nodes: u64,
}

impl Written {
  /// The form it is written in.
  pub fn form(&self) -> Form {
    match (self.table, self.tree) {
      _ if self.notation => Form::Notation,
      (true, true) => Form::Both,
      (true, false) => Form::Table,
      _ => Form::Tree,
    }
  }
}

/// The letters a paragraph has at the least to say what a rule is alone.
const ABOUT_LEAST: usize = 60;

/// The names a head's lines begin with, of a table and of a tree.
const KEYS: [&str; 6] = ["n_states", "neighborhood", "symmetries", "num_states", "num_neighbors", "num_nodes"];

/// A rule file's text as it was written. `ext`: a `.table` has no sections and is the table's whole, and so with a
/// `.tree`. As Golly reads a `.rule` file (and [`Rule::from_rule_text`]), of two sections of one name the first
/// counts.
pub fn written(text: &str, ext: &str) -> Written {
  let mut w = Written { table: ext == "table", tree: ext == "tree", ..Default::default() };
  // the section it is in, where that one counts: none before the first
  let whole = ["table", "tree"].contains(&ext);
  let mut section: Option<String> = whole.then(|| format!("@{}", ext.to_uppercase()));
  let mut seen: HashSet<String> = HashSet::new();
  let mut about: Vec<Vec<&str>> = vec![Vec::new()];
  let (mut named, mut opened) = (whole, false);
  for raw in text.trim_end().lines() {
    let raw = raw.trim_end_matches('\r');
    let (body, note) = match raw.find('#') {
      Some(i) => (&raw[..i], Some(&raw[i..])),
      None => (raw, None),
    };
    let t = body.trim();
    let head = KEYS.iter().find(|k| t.strip_prefix(**k).is_some_and(|r| r.trim_start().starts_with([':', '='])));
    let mut line = Line::default();
    let inside = section.as_deref();
    if t.starts_with('@') && !whole {
      let name = t.split_whitespace().next().unwrap_or(t).to_string();
      w.table |= name == "@TABLE";
      w.tree |= name == "@TREE";
      named |= name == "@RULE";
      opened |= name != "@RULE";
      section = seen.insert(name.clone()).then_some(name);
      line.pieces.push((Kind::Section, body.to_string()));
    } else if let (Some(key), Some(i), true) = (head, body.find([':', '=']), matches!(inside, Some("@TABLE" | "@TREE"))) {
      let (k, v) = body.split_at(i + 1);
      let value = v.trim();
      match *key {
        "n_states" => w.states = value.parse().ok(),
        "num_states" => w.states = w.states.or(value.parse().ok()),
        "symmetries" => w.symmetries = Some(value.to_string()),
        "neighborhood" => {
          w.nbhd = match value {
            "vonNeumann" => Some(Neighbourhood::VonNeumann),
            "Moore" => Some(Neighbourhood::Moore),
            "hexagonal" => Some(Neighbourhood::Hexagonal),
            "oneDimensional" => Some(Neighbourhood::OneDimensional),
            _ => None,
          }
        }
        "num_neighbors" => w.nbhd = w.nbhd.or(if value == "4" { Some(Neighbourhood::VonNeumann) } else { Some(Neighbourhood::Moore) }),
        _ => {}
      }
      line.pieces.extend([(Kind::Key, k.to_string()), (Kind::Value, v.to_string())]);
      opened = true;
    } else if !t.is_empty() {
      let kind = match inside {
        Some("@TABLE") if t.starts_with("var ") => {
          w.variables += 1;
          Kind::Variable
        }
        Some("@TABLE") => {
          w.transitions += 1;
          Kind::Transition
        }
        Some("@TREE") => {
          w.nodes += 1;
          Kind::Transition
        }
        _ => Kind::Text,
      };
      line.pieces.push((kind, body.to_string()));
      opened |= kind != Kind::Text;
    } else if !body.is_empty() && note.is_some() {
      line.pieces.push((Kind::Text, body.to_string()));
    }
    if let Some(n) = note {
      line.pieces.push((Kind::Note, n.to_string()));
    }
    // (its own words on what it is: under its name and before what it is made of; of a bare table, its first
    // comments)
    if named && !opened && !t.starts_with('@') {
      let words = raw.trim().trim_start_matches('#').split_whitespace();
      let n = about.len();
      about[n - 1].extend(words.clone().filter(|w| !address(w)));
      if words.count() == 0 && !about[n - 1].is_empty() {
        about.push(Vec::new());
      }
    }
    w.lines.push(line);
  }
  for p in &about {
    if w.about.chars().count() < ABOUT_LEAST && !p.is_empty() {
      w.about.push_str(if w.about.is_empty() { "" } else { " " });
      w.about.push_str(&p.join(" "));
    }
  }
  w
}

/// Whether a word is somebody's address, which is no word on what a rule is.
fn address(word: &str) -> bool {
  let ends = |c: char| "<>().,;:".contains(c);
  matches!(word.trim_matches(ends).split_once('@'), Some((who, at)) if !who.is_empty() && at.split_once('.').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()))
}

/// The words of `B3/S23`: born with 3 live neighbours, survives with 2 or 3.
fn notation(rule: &Rule, (b, s): (u16, u16)) -> Written {
  let any = |v: &[String]| match v.split_last() {
    Some((last, first)) if !first.is_empty() => format!("{} or {last}", first.join(", ")),
    _ => v.concat(),
  };
  let (b, s) = (counts(b), counts(s));
  let born = if b.is_empty() { "no cell is born".to_string() } else { format!("a cell is born with {} {}", any(&b), live(&b)) };
  let lives = match (b.is_empty(), s.is_empty()) {
    (_, true) => "none survives".to_string(),
    (true, _) => format!("a live one survives with {}", any(&s)),
    _ => format!("survives with {}", any(&s)),
  };
  let mut about = format!("Life-like, in B/S notation: {born} and {lives}; written as a name, not a file.");
  if let Some((words, _)) = filling(rule) {
    about.push(' ');
    about.push_str(&words);
  }
  Written {
    lines: vec![Line { pieces: vec![(Kind::Transition, rule.name().to_string())] }],
    about,
    notation: true,
    states: Some(rule.states()),
    nbhd: Some(rule.neighbourhood()),
    ..Default::default()
  }
}

/// The counts of live neighbours in a set.
fn counts(m: u16) -> Vec<String> {
  (0..=8).filter(|i| m >> i & 1 == 1).map(|i| i.to_string()).collect()
}

/// What the counts of a set are of.
fn live(v: &[String]) -> &'static str {
  if v == ["1"] {
    "live neighbour"
  } else {
    "live neighbours"
  }
}

/// The counts a Life-like rule is born and survives with, as its name has them. (The engine's own are another rule's
/// where cells are born of nothing: [`filling`].)
fn named_counts(rule: &Rule) -> Option<(u16, u16)> {
  parse_bs(rule.name()).map(|(b, s, _)| (b, s)).or_else(|| rule.life_like_masks())
}

/// How a rule under which cells are born of nothing is stepped, as Golly steps it: by one or two under which none are,
/// on the complement of its cells at every generation or at every other. In words, and those rules a row each.
fn filling(rule: &Rule) -> Option<(String, Vec<(&'static str, String)>)> {
  let name = |r: &Rule| {
    let of = |m: u16| counts(m).concat();
    let suffix = match r.neighbourhood() {
      Neighbourhood::Hexagonal => "H",
      Neighbourhood::VonNeumann => "V",
      _ => "",
    };
    r.life_like_masks().map_or_else(|| r.name().to_string(), |(b, s)| format!("B{}/S{}{suffix}", of(b), of(s)))
  };
  match rule.inversion() {
    Inversion::Never => None,
    Inversion::Always => {
      let by = name(rule);
      Some((
        format!("An empty plane fills under it and stays full: as in Golly, what is shown is the complement of its cells, which {by} steps."),
        vec![("its complement, by", by)],
      ))
    }
    Inversion::OddGenerations => {
      let (even, odd) = (name(rule), name(rule.for_generation(1)));
      let words =
        format!("An empty plane fills under it and empties again: as in Golly, its odd generations are shown as their complement, and two rules take turns, {even} and {odd}.");
      Some((words, vec![("even generations, by", even), ("odd ones, by", odd)]))
    }
  }
}

/// A rule's text, read from where it is.
pub fn text(at: &RuleAt) -> Result<Written, String> {
  match at {
    RuleAt::Named(name) => {
      if let Some((_, text)) = FAMILY.iter().find(|f| f.0.eq_ignore_ascii_case(name)) {
        return Ok(written(text, if text.lines().any(|l| l.starts_with("@RULE")) { "rule" } else { "table" }));
      }
      let rule = Rule::named(name).map_err(told)?;
      named_counts(&rule).map(|m| notation(&rule, m)).ok_or_else(|| format!("{name} is not written anywhere here"))
    }
    RuleAt::File(p) => {
      let text = files::read(p).and_then(patterns::text)?;
      Ok(written(&text, &p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()))
    }
  }
}

// ---- what a rule amounts to ------------------------------------------------------------------------------

/// The kinds of gate, each by its number in a [`NetInfo`], in the order they are said.
pub const KINDS: [(&str, u8); 4] = [("AND", 1), ("OR", 2), ("XOR", 3), ("NOT", 0)];

/// A rule as the engine makes it of its text.
pub struct Read {
  pub rule: Rule,
  /// the entries of its LUT, where it has one
  pub lut: Option<u64>,
  /// how the CPU and the GPU compute it, and why, where that was measured
  pub forms: [(String, Option<&'static str>); 2],
  /// its circuit, where it has one: the network, and its gates of each kind ([`KINDS`]); of a rule that alternates,
  /// the even generations'
  pub circuit: Option<(Arc<NetInfo>, [usize; 4])>,
  /// the gates of the odd generations' circuit, and its depth, where the rule alternates
  pub odd: Option<(usize, u32)>,
}

pub fn neighbourhood(n: Neighbourhood) -> &'static str {
  match n {
    Neighbourhood::VonNeumann => "von Neumann",
    Neighbourhood::Moore => "Moore",
    Neighbourhood::Hexagonal => "hexagonal",
    Neighbourhood::OneDimensional => "one-dimensional",
  }
}

fn bytes(n: u64) -> String {
  for (unit, k) in [("GiB", 30), ("MiB", 20), ("KiB", 10)] {
    if n >= 1 << k {
      return format!("{:.1} {unit}", n as f64 / (1u64 << k) as f64);
    }
  }
  format!("{} bytes", group(n))
}

/// The form a platform computes a rule in, in the readout's words.
fn form_words(f: ghl::rule::Form) -> String {
  match f {
    ghl::rule::Form::Network { gates } => format!("network, {} gates", group(gates as u64)),
    ghl::rule::Form::Lut => "LUT".into(),
    ghl::rule::Form::RuleTree => "rule tree".into(),
  }
}

/// The rule the engine makes of what is there.
fn load(at: &RuleAt) -> Result<Rule, String> {
  match at {
    RuleAt::Named(name) => Rule::named(name).map_err(told),
    // (what stopped it alone: the universe is not what is asked for here)
    RuleAt::File(p) => patterns::rule_file(p).map_err(|r| r.stopped()),
  }
}

/// A rule's circuit: the network the engine holds for it, or the tree of adders it builds of a Life-like rule's
/// two sets.
fn network(rule: &Rule) -> Option<Network> {
  rule.network().cloned().or_else(|| rule.life_like_masks().map(|(b, s)| Network::life_like(b, s, rule.neighbourhood())))
}

pub fn read(at: &RuleAt) -> Result<Read, String> {
  let rule = load(at)?;
  let circuit = network(&rule).map(|n| {
    let net = crate::app::visuals::net_info(&rule, &n);
    let by = KINDS.map(|(_, op)| net.gates.iter().filter(|g| g.0 == op).count());
    (Arc::new(net), by)
  });
  let f = rule.forms();
  let forms = [(form_words(f.cpu), f.cpu_reason), (form_words(f.gpu), f.gpu_reason)];
  let odd = rule.alternates().then(|| rule.for_generation(1)).and_then(|r| network(r).map(|n| (n.gates().len(), crate::app::visuals::net_info(r, &n).depth())));
  Ok(Read { lut: rule.table().map(|t| t.len() as u64), forms, circuit, odd, rule })
}

/// What a rule amounts to, a name and its value a row: what its text says at once, and what the engine makes of
/// it once that is read (`None` till then).
pub fn amounts(w: &Written, read: Option<&Read>) -> Vec<(&'static str, Option<String>)> {
  let states = read.map(|r| r.rule.states()).or(w.states);
  let nbhd = read.map(|r| r.rule.neighbourhood()).or(w.nbhd);
  let cells = nbhd.map(|n| n.fields().len() as u32);
  let mut v = vec![("states", states.map(|s| s.to_string())), ("neighbourhood", nbhd.zip(cells).map(|(n, c)| format!("{}, {c} cells", neighbourhood(n))))];
  if w.notation {
    let masks = read.and_then(|r| named_counts(&r.rule));
    let or_none = |v: Vec<String>, what: &str| if v.is_empty() { "none".to_string() } else { format!("{}{what}", v.join(", ")) };
    let born = |m: u16| {
      let v = counts(m);
      let what = format!(" {}", live(&v));
      or_none(v, &what)
    };
    v.extend([("born with", masks.map(|m| born(m.0))), ("survives with", masks.map(|m| or_none(counts(m.1), "")))]);
    v.extend(read.and_then(|r| filling(&r.rule)).into_iter().flat_map(|f| f.1).map(|(k, by)| (k, Some(by))));
  }
  if w.table {
    v.extend([
      ("symmetries", Some(w.symmetries.clone().unwrap_or_else(|| "none".into()))),
      ("transitions as written", Some(group(w.transitions))),
      ("variables", Some(group(w.variables))),
    ]);
  }
  if w.tree {
    v.push((if w.table { "nodes of its tree" } else { "nodes of the tree" }, Some(group(w.nodes))));
  }
  let entries = states.zip(cells).map(|(s, c)| (s as u64).checked_pow(c));
  v.push((
    "its LUT",
    read.map(|r| match (r.lut, entries) {
      (Some(n), _) => format!("{} entries, {}", group(n), bytes(n)),
      (None, Some(Some(n))) => format!("{} entries: more than ghl tabulates", group(n)),
      _ => "more entries than ghl tabulates".into(),
    }),
  ));
  match read.map(|r| &r.circuit) {
    None => v.push(("circuit", None)),
    Some(None) => v.push(("circuit", Some("none embedded".into()))),
    Some(Some((n, by))) => {
      v.push(("circuit", Some(format!("{} gates, depth {}", group(n.gates.len() as u64), n.depth()))));
      v.push(("by kind", Some(KINDS.iter().zip(by).map(|((k, _), n)| format!("{k} {}", group(*n as u64))).collect::<Vec<_>>().join(" · "))));
    }
  }
  if let Some((gates, depth)) = read.and_then(|r| r.odd) {
    v.push(("odd generations' circuit", Some(format!("{} gates, depth {depth}", group(gates as u64)))));
  }
  v
}

/// What stands at a rule's right: its circuit's gates where it has one, else the form it is written in.
pub fn form(at: &RuleAt) -> Form {
  let Ok(rule) = load(at) else { return Form::Unread };
  match network(&rule) {
    Some(n) => Form::Gates(n.gates().len() as u32),
    None => text(at).map_or(Form::Unread, |w| w.form()),
  }
}

/// A rule's circuit held to its LUT, on every neighbourhood there is: how many those are, and on how many the
/// two differ; of a rule that alternates, both its circuits. `None` where there is no circuit, or no LUT to hold it to.
pub fn proven(rule: &Rule) -> Option<(u64, u64)> {
  rule.table()?;
  let mut off = network(rule)?.verify(rule);
  if rule.alternates() {
    let odd = rule.for_generation(1);
    off += network(odd)?.verify(odd);
  }
  Some(((rule.states() as u64).pow(rule.neighbourhood().fields().len() as u32), off))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_line_is_told_by_what_it_is_and_the_counts_are_of_the_whole_text() {
    let w = written(
      "@RULE Two\nWhat it is,\n# and more\n\n@TABLE\nn_states:3   # three\nneighborhood:vonNeumann\nsymmetries: rotate4\nvar a={0,1,2}\n\n0,a,a,a,1,2  # grows\n1,0,0,0,0,0\n@TREE\nnum_states=3\n1 0 1 2\n@TREE\n1 0 1 2\n@COLORS\n1 255 0 0\n",
      "rule",
    );
    let kinds: Vec<Vec<Kind>> = w.lines.iter().map(|l| l.pieces.iter().map(|p| p.0).collect()).collect();
    use Kind::*;
    assert_eq!(kinds[..5], [vec![Section], vec![Text], vec![Note], vec![], vec![Section]]);
    assert_eq!(kinds[5..12], [vec![Key, Value, Note], vec![Key, Value], vec![Key, Value], vec![Variable], vec![], vec![Transition, Note], vec![Transition]]);
    // (the second tree is passed over, as Golly passes over it)
    assert_eq!(kinds[12..], [vec![Section], vec![Key, Value], vec![Transition], vec![Section], vec![Text], vec![Section], vec![Text]]);
    assert_eq!((w.transitions, w.variables, w.nodes, w.symmetries.as_deref()), (2, 1, 1, Some("rotate4")));
    assert_eq!((w.states, w.nbhd, w.form()), (Some(3), Some(Neighbourhood::VonNeumann), Form::Both));
    assert_eq!(w.about, "What it is, and more");
    // a line is the file's, whatever its pieces
    assert_eq!(w.lines[5].text(), "n_states:3   # three");
  }

  #[test]
  fn what_a_rule_is_is_said_by_its_first_paragraph_and_by_the_next_where_that_is_short() {
    let of = |t: &str| written(t, "rule").about;
    let long = "A rule of three states in which every cell that is left alone goes on as it was.";
    assert_eq!(of(&format!("@RULE X\n# {long}\n#\n#   0:   empty\n@TABLE\n")), long);
    assert_eq!(of("@RULE X\n\n A rule,\n  by   no one.\n\nIt has   three states.\n\n@TREE\n"), "A rule, by no one. It has three states.");
    assert_eq!(of("@RULE X\n@TABLE\n# a table's own words\n"), "", "words within a section are not of the rule");
  }

  #[test]
  fn a_bare_table_is_its_whole_and_a_rule_in_notation_is_put_in_words() {
    let w = written("# Of four states\n# and one symmetry\nn_states:4\nneighborhood:Moore\nsymmetries:none\n# the first\n0,1,1,1,1,1,1,1,1,1\n", "table");
    assert_eq!((w.transitions, w.about.as_str(), w.form()), (1, "Of four states and one symmetry", Form::Table));
    let life = RuleAt::Named(LIFE.into());
    let w = text(&life).unwrap();
    assert!(w.about.contains("born with 3 live neighbours and survives with 2 or 3"), "{}", w.about);
    let of = |v: &[(&str, Option<String>)], k: &str| v.iter().find(|a| a.0 == k).unwrap_or_else(|| panic!("{k}: {v:?}")).1.clone();
    // (before the engine has read it, what the text says stands and the rest waits)
    let early = amounts(&w, None);
    assert_eq!((of(&early, "states"), of(&early, "its LUT")), (Some("2".into()), None));
    let r = read(&life).unwrap();
    let all = amounts(&w, Some(&r));
    assert_eq!(of(&all, "its LUT").unwrap(), "512 entries, 512 bytes");
    assert_eq!((of(&all, "born with").unwrap().as_str(), of(&all, "survives with").unwrap().as_str()), ("3 live neighbours", "2, 3"));
    assert!(all.iter().all(|a| a.1.is_some()), "{all:?}");
  }

  /// The counts said are those of the name, whatever the engine steps in its place; of a rule under which cells are
  /// born of nothing it is said what that is.
  #[test]
  fn a_rule_in_notation_has_the_counts_of_its_name_and_says_what_steps_it_where_an_empty_plane_fills() {
    let of = |name: &str| {
      let at = RuleAt::Named(name.into());
      let (w, r) = (text(&at).unwrap(), read(&at).unwrap());
      let rows: std::collections::HashMap<&str, String> = amounts(&w, Some(&r)).into_iter().map(|(k, v)| (k, v.unwrap())).collect();
      (w.about, rows, r)
    };
    // two in turn: the counts of each are the complement's (Golly's emulation), and no cell of theirs is born of nothing
    let (about, rows, r) = of("B01367/S01");
    assert!(about.contains("a cell is born with 0, 1, 3, 6 or 7 live neighbours and survives with 0 or 1;"), "{about}");
    assert_eq!((rows["born with"].as_str(), rows["survives with"].as_str()), ("0, 1, 3, 6, 7 live neighbours", "0, 1"));
    assert_eq!((rows["even generations, by"].as_str(), rows["odd ones, by"].as_str()), ("B2458/S2345678", "B78/S12578"));
    assert!(about.ends_with("two rules take turns, B2458/S2345678 and B78/S12578."), "{about}");
    let odd = r.rule.for_generation(1).network().unwrap().gates().len();
    assert!(rows["odd generations' circuit"].starts_with(&format!("{odd} gates, depth ")), "{rows:?}");
    assert_eq!(proven(&r.rule), Some((512, 0)), "both circuits held to their LUTs");
    // the complement alone
    let (about, rows, _) = of("B0123478/S01234678");
    assert!(about.contains("born with 0, 1, 2, 3, 4, 7 or 8 live neighbours and survives with 0, 1, 2, 3, 4, 6, 7 or 8;"), "{about}");
    assert_eq!(rows["its complement, by"], "B3/S23", "Life with its states exchanged");
    assert!(!rows.contains_key("odd generations' circuit"));
    // and of the others nothing is said; sets of one count, and of none
    let (about, rows, _) = of("B1/S1V");
    assert!(about.contains("a cell is born with 1 live neighbour and survives with 1;"), "{about}");
    assert_eq!((rows["born with"].as_str(), rows["survives with"].as_str(), rows.len()), ("1 live neighbour", "1", 7));
    let (about, rows, _) = of("B2/S");
    assert!(about.contains("a cell is born with 2 live neighbours and none survives;") && rows["survives with"] == "none", "{about}, {rows:?}");
    let (about, rows, _) = of("B/S23");
    assert!(about.contains("no cell is born and a live one survives with 2 or 3;") && rows["born with"] == "none", "{about}, {rows:?}");
  }

  #[test]
  fn the_family_is_held_by_name_with_its_own_text_and_its_circuit_is_its_table() {
    for (name, table) in FAMILY {
      let at = RuleAt::Named(name.into());
      let (w, r) = (text(&at).unwrap(), read(&at).unwrap());
      let (n, by) = r.circuit.as_ref().expect("a circuit");
      assert_eq!((r.rule.name(), n.gates.len()), (name, by.iter().sum::<usize>()));
      let (not, and, or, xor) = r.rule.network().unwrap().counts();
      assert_eq!(*by, [and, or, xor, not], "{name}, by kind");
      assert_eq!(form(&at), Form::Gates(n.gates.len() as u32));
      // its text is a rule file ghl reads as the same rule
      let ext = if table.contains("@TABLE") { "rule" } else { "table" };
      let of_text = Rule::from_rule_text(table, name, ext).unwrap();
      assert!(of_text.table() == r.rule.table(), "{name}");
      assert!(w.transitions > 50 && w.table && w.states == Some(r.rule.states()), "{name}: {} transitions", w.transitions);
    }
    let life = Rule::named(LIFE).unwrap();
    assert_eq!(proven(&life), Some((512, 0)));
  }

  /// The whole library, each rule read: how long each takes, and what cannot be read (run by hand).
  #[test]
  #[ignore = "a look at the library's rules, by hand"]
  fn the_library_read_whole() {
    let mut all = 0.0;
    for f in library(&patterns::known_folders().1, &RuleAt::Named(LIFE.into())) {
      println!("{}: {}", f.title, f.rules.len());
      for r in &f.rules {
        let (w, tw) = crate::work::timed(|| text(&r.at));
        let (what, t) = crate::work::timed(|| form(&r.at));
        all += t;
        let lines = w.as_ref().map_or(0, |w| w.lines.len());
        println!("  {:<28} {:<20} {:>7} lines {:>7.1} ms, whole {:>8.1} ms {}", r.name, what.words(), lines, tw * 1e3, t * 1e3, w.err().unwrap_or_default());
      }
    }
    println!("{all:.1} s in all");
  }
}
