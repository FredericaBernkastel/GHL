//! What is kept of a person from one run to the next, as text (ui/spec.html, What is kept, and where): `settings.toml`, which they carry
//! with them, and `session.toml`, what this machine remembers of their last run.
//!
//! A file holds what is not as shipped, and nothing else. It is read or refused, never guessed at: a refusal names the setting and its line,
//! and leaves the file as it is. It is written where this run changed something, and only that is touched in it, as it is on the disk then:
//! what a hand wrote there, or another of the program's windows, stays.

use std::{
  ops::Range,
  path::{Path, PathBuf},
};

use serde::{de::DeserializeOwned, Serialize};
use toml_edit::{ser::ValueSerializer, Document, DocumentMut, InlineTable, Item, Table, TableLike, Value};

use crate::{
  files,
  settings::{Here, Settings},
};

/// The version of the files' text. 1 was one file of JSON (`settings.json`).
pub const VERSION: i64 = 2;

/// What a new file of settings says of itself.
const HEAD: &str = "\
# GHL's settings: what this person changed, and nothing of this machine. What is not here is as shipped.
# A path under ~ is in the person's own folder, one under %GHL% in the program's.
# What a hand writes here stays: the program touches only what is changed in it.

";
const HERE_HEAD: &str = "\
# What GHL remembers of its last run on this machine: the window's place, the universe that was open.

";

// ---- where ------------------------------------------------------------------------------------------

/// The folders the paths in a person's settings are written from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roots {
  /// the person's own (`~`)
  pub home: PathBuf,
  /// the program's, its library in it (`%GHL%`)
  pub ghl: PathBuf,
}

impl Roots {
  pub fn here() -> Roots {
    Roots { home: files::home(), ghl: files::repo() }
  }

  /// A path as the file has it: it means the same on another machine, where it lies in either folder.
  fn written(&self, path: &str) -> String {
    let under = |root: &Path, by: &str| {
      let (p, root) = (Path::new(path), root.to_string_lossy().to_lowercase());
      // (Windows' names, whatever their case)
      let at = p.ancestors().find(|a| a.to_string_lossy().to_lowercase() == root)?;
      let rest = p.strip_prefix(at).ok()?.to_string_lossy().into_owned();
      Some(if rest.is_empty() { by.to_string() } else { format!("{by}\\{rest}") })
    };
    // (the program's first: it may lie in the person's)
    under(&self.ghl, GHL).or_else(|| under(&self.home, HOME)).unwrap_or_else(|| path.to_string())
  }

  /// And as it is here.
  fn read(&self, text: &str) -> String {
    for (by, root) in [(GHL, &self.ghl), (HOME, &self.home)] {
      if let Some(rest) = text.strip_prefix(by).filter(|r| r.is_empty() || r.starts_with(['\\', '/'])) {
        return if rest.is_empty() { root.clone() } else { root.join(rest[1..].replace('/', "\\")) }.to_string_lossy().into_owned();
      }
    }
    text.to_string()
  }
}

const HOME: &str = "~";
const GHL: &str = "%GHL%";

/// The files of one person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places {
  pub settings: PathBuf,
  pub session: PathBuf,
  /// the one file of version 1, read where there is no `settings` yet, and left as it is
  pub before: Option<PathBuf>,
  pub roots: Roots,
}

impl Places {
  /// In the person's folder of programs' data.
  pub fn own() -> Places {
    Places::within(&files::data_folder())
  }
  pub fn within(folder: &Path) -> Places {
    Places { settings: folder.join("settings.toml"), session: folder.join("session.toml"), before: Some(folder.join("settings.json")), roots: Roots::here() }
  }
  /// `file` in place of the settings' own (`--settings FILE`): what this machine remembers is beside it, under a name made of the file's.
  pub fn at(file: &Path) -> Places {
    if file.file_name().is_some_and(|n| n.eq_ignore_ascii_case("settings.toml")) {
      return Places { before: None, ..Places::within(file.parent().unwrap_or(Path::new(""))) };
    }
    let name = format!("{}.session.toml", file.file_stem().unwrap_or_default().to_string_lossy());
    Places { settings: file.to_path_buf(), session: file.with_file_name(name), before: None, roots: Roots::here() }
  }
}

// ---- reading ----------------------------------------------------------------------------------------

/// Why a file was not read, or not written over: it is as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
  pub file: PathBuf,
  /// the line it is about
  pub line: Option<usize>,
  pub why: String,
}

impl std::fmt::Display for Unread {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self.line {
      Some(n) => write!(f, "line {n}: {}", self.why),
      None => f.write_str(&self.why),
    }
  }
}

/// Why a text cannot be read, and in which of its lines.
type Wrong = (Option<usize>, String);

/// What a start finds.
#[derive(Clone, Debug)]
pub struct Found {
  /// the settings, with what this machine remembers: as shipped where there is no file, or where it cannot be read
  pub settings: Settings,
  /// the settings' file is there and cannot be read
  pub unread: Option<Unread>,
  /// what this machine remembers cannot be
  pub session_unread: Option<Unread>,
  /// lines of the settings' file that are no setting's, with the names they give: they are left as they are
  pub strangers: Vec<(usize, String)>,
  /// there is a file of these settings, of this version; and one of what this machine remembers that can be read
  there: bool,
  session_there: bool,
}

/// The settings of the person whose files are at `places`.
pub fn read(places: &Places) -> Found {
  let mut found = Found { settings: Settings::default(), unread: None, session_unread: None, strangers: Vec::new(), there: false, session_there: false };
  let fault = |file: &Path, (line, why): Wrong| Some(Unread { file: file.to_path_buf(), line, why });
  let mut here = None;
  if let Some(text) = text_of(&places.settings) {
    found.there = true;
    match text.and_then(|t| settings_of(&t, &places.roots)) {
      Ok((s, strangers)) => (found.settings, found.strangers) = (s, strangers),
      Err(w) => found.unread = fault(&places.settings, w),
    }
  } else if let Some((file, text)) = places.before.as_ref().and_then(|f| Some((f, text_of(f)?))) {
    match text.and_then(|t| of_version_1(t.trim_start_matches('\u{feff}'))) {
      Ok(s) => {
        here = Some(s.here.clone());
        found.settings = s;
      }
      Err(w) => found.unread = fault(file, w),
    }
  }
  if let Some(text) = text_of(&places.session) {
    match text.and_then(|t| here_of(&t)) {
      Ok(h) => (here, found.session_there) = (Some(h), true),
      Err(w) => found.session_unread = fault(&places.session, w),
    }
  }
  found.settings.here = here.unwrap_or_default();
  found
}

/// A file's text; `None` where there is no such file.
fn text_of(path: &Path) -> Option<Result<String, Wrong>> {
  if !files::exists(path) {
    return None;
  }
  let text = files::read(path).and_then(|b| String::from_utf8(b).map_err(|_| "it is not text in UTF-8".to_string()));
  Some(text.map_err(|why| (None, why)))
}

/// The settings a text of this version holds, and the lines of it that are no setting's.
pub fn settings_of(text: &str, roots: &Roots) -> Result<(Settings, Vec<(usize, String)>), Wrong> {
  let doc = document(text)?;
  let mut s: Settings = value_of(text, &doc)?;
  if let Some((at, why)) = s.wrong() {
    return Err((line_of(text, place_of(doc.as_table(), &at)), format!("{} {why}", name_of(&at))));
  }
  let mut strangers = Vec::new();
  not_in(doc.as_table(), &full(&s).map_err(|e| (None, e))?, &mut Vec::new(), &mut strangers);
  for at in s.unknown() {
    strangers.push((place_of(doc.as_table(), &at), name_of(&at)));
  }
  let strangers = strangers.into_iter().map(|(at, name)| (line_of(text, at).unwrap_or(1), name)).collect();
  s.paths(&|p| roots.read(p));
  Ok((s, strangers))
}

/// What this machine remembers, as its file's text has it.
pub fn here_of(text: &str) -> Result<Here, Wrong> {
  value_of(text, &document(text)?)
}

/// The text as a document of this version.
fn document(text: &str) -> Result<Document<&str>, Wrong> {
  let doc = Document::parse(text).map_err(|e| (line_of(text, e.span()), format!("not TOML: {}", e.message().trim_end().replace('`', "\""))))?;
  let at = |k: &str| line_of(text, doc.get(k).and_then(Item::span));
  match doc.get("version") {
    None => Err((None, format!("it does not say its version: version = {VERSION}, on a line of its own before the first [table]"))),
    Some(v) => match v.as_integer() {
      Some(VERSION) => Ok(doc),
      Some(n) if n > VERSION => Err((at("version"), format!("it is of version {n}, and this program reads up to {VERSION}"))),
      _ => Err((at("version"), format!("version is {}, and this program reads version {VERSION}", v.to_string().trim()))),
    },
  }
}

fn value_of<T: DeserializeOwned>(text: &str, doc: &Document<&str>) -> Result<T, Wrong> {
  T::deserialize(toml_edit::de::Deserializer::from(doc.clone())).map_err(|e| {
    let at = e.span().and_then(|s| setting_at(doc.as_table(), s.start));
    let why = plain(e.message());
    (line_of(text, e.span()), at.map_or(why.clone(), |at| format!("{} {why}", name_of(&at))))
  })
}

/// Which line a place in the text is on, from 1.
fn line_of(text: &str, at: Option<Range<usize>>) -> Option<usize> {
  at.map(|r| 1 + text.as_bytes()[..r.start.min(text.len())].iter().filter(|b| **b == b'\n').count())
}

/// A setting's name as its file has it: `light.paper`, `patterns."~\a.rle".tick`.
fn name_of(at: &[String]) -> String {
  let bare = |k: &String| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
  at.iter().map(|k| if bare(k) { k.clone() } else { format!("\"{k}\"") }).collect::<Vec<_>>().join(".")
}

/// What lies in a table or a list: its keys, or its places from 0, each with what is there.
fn parts(item: &Item) -> Vec<(String, Option<Range<usize>>, Item)> {
  if let Some(t) = item.as_table_like() {
    return t.iter().map(|(k, v)| (k.to_string(), t.key(k).and_then(|k| k.span()), v.clone())).collect();
  }
  if let Some(a) = item.as_array() {
    return a.iter().enumerate().map(|(i, v)| (i.to_string(), None, Item::Value(v.clone()))).collect();
  }
  if let Some(a) = item.as_array_of_tables() {
    return a.iter().enumerate().map(|(i, t)| (i.to_string(), None, Item::Table(t.clone()))).collect();
  }
  Vec::new()
}

/// The setting whose key or value the place `at` of the text is in.
fn setting_at(table: &Table, at: usize) -> Option<Vec<String>> {
  fn look(item: &Item, at: usize) -> Option<Vec<String>> {
    let within = |s: &Option<Range<usize>>| s.as_ref().is_some_and(|s| s.contains(&at) || s.start == at);
    parts(item).into_iter().find_map(|(k, key, v)| match look(&v, at) {
      Some(mut below) => {
        below.insert(0, k);
        Some(below)
      }
      None => (within(&key) || within(&v.span())).then(|| vec![k]),
    })
  }
  look(&Item::Table(table.clone()), at)
}

/// Where the setting of that name is in the text, or what it lies in where it is not there itself.
fn place_of(table: &Table, at: &[String]) -> Option<Range<usize>> {
  let (mut item, mut place) = (Item::Table(table.clone()), None);
  for k in at {
    let Some((_, key, v)) = parts(&item).into_iter().find(|p| p.0 == *k) else { break };
    place = v.span().or(key).or(place);
    item = v;
  }
  place
}

/// The keys of `table` that `tree`, the same settings written again, has not: no setting has them.
fn not_in(table: &dyn TableLike, tree: &InlineTable, at: &mut Vec<String>, out: &mut Vec<(Option<Range<usize>>, String)>) {
  for (k, item) in table.iter() {
    if at.is_empty() && k == "version" {
      continue;
    }
    at.push(k.to_string());
    match (tree.get(k), item.as_table_like()) {
      (None, _) => out.push((table.key(k).and_then(|k| k.span()).or(item.span()), name_of(at))),
      (Some(Value::InlineTable(t)), Some(below)) => not_in(below, t, at, out),
      (Some(Value::Array(a)), _) => {
        for ((i, _, v), w) in parts(item).into_iter().zip(a.iter()) {
          if let (Some(below), Value::InlineTable(w)) = (v.as_table_like(), w) {
            at.push(i);
            not_in(below, w, at, out);
            at.pop();
          }
        }
      }
      _ => {}
    }
    at.pop();
  }
}

/// What the reader says of a value, as the rest of a sentence that begins with the setting's name.
fn plain(said: &str) -> String {
  let said = said.trim_end();
  let got = |g: &str| match g {
    "map" => "a table".to_string(),
    "sequence" => "a list".to_string(),
    g => match (g.find('`'), g.rfind('`')) {
      (Some(a), Some(b)) if a < b => g[a + 1..b].to_string(),
      _ => g.strip_prefix("string ").unwrap_or(g).to_string(),
    },
  };
  let kind = |k: &str| match k {
    "f32" | "f64" => "a number".to_string(),
    "u8" => "a whole number from 0 to 255".to_string(),
    "u16" | "u32" | "u64" | "usize" => "a whole number, not below 0".to_string(),
    "i8" | "i16" | "i32" | "i64" => "a whole number".to_string(),
    "a boolean" => "true or false".to_string(),
    "a string" | "string" => "words between quotes".to_string(),
    "path string" => "a path between quotes".to_string(),
    "a sequence" => "a list".to_string(),
    "a map" => "a table".to_string(),
    k if k.starts_with("struct ") => "a table".to_string(),
    k => k.to_string(),
  };
  if said.starts_with("is ") {
    return said.to_string();
  }
  if let Some((g, k)) = said.strip_prefix("invalid type: ").or_else(|| said.strip_prefix("invalid value: ")).and_then(|r| r.split_once(", expected ")) {
    return format!("is {}, and has to be {}", got(g), kind(k));
  }
  if let Some((g, known)) = said.strip_prefix("unknown variant `").and_then(|r| r.split_once('`')) {
    let known: Vec<&str> = known.split('`').skip(1).step_by(2).collect();
    return match known.len() {
      1..=8 => format!("is \"{g}\", and has to be one of {}", known.join(", ")),
      _ => format!("is \"{g}\", which this program does not know"),
    };
  }
  if let Some(k) = said.strip_prefix("missing field `").and_then(|r| r.strip_suffix('`')) {
    return format!("has no {k}");
  }
  if said.starts_with("invalid digit") || said.starts_with("number too large") {
    return "is under a key that has to be a number".to_string();
  }
  format!("cannot be read: {said}")
}

/// The settings a file of version 1 holds, with what this machine remembered: one file of JSON, every setting in it.
fn of_version_1(text: &str) -> Result<Settings, Wrong> {
  use serde_json::{json, Map, Value as J};
  let no = |e: serde_json::Error| ((e.line() > 0).then_some(e.line()), format!("cannot be read: {e}"));
  let mut v: J = serde_json::from_str(text).map_err(no)?;
  if v["version"] != json!(1) {
    return Err((None, format!("it is of version {}, and a file of this name is of version 1", v["version"])));
  }
  let here: Here = serde_json::from_value(v.clone()).map_err(no)?;
  let Some(all) = v.as_object_mut() else { return Err((None, "it holds no settings".into())) };
  let mut taken = |table: &str, key: &str| all.get_mut(table).and_then(J::as_object_mut).and_then(|t| t.remove(key));
  // (the light of the instruments is the look's since; the crosses had the lattice's switch; the folders were in two places)
  let mut theme = Map::new();
  for k in ["glow", "halo", "ground"] {
    theme.extend(taken("light", k).map(|x| (k.to_string(), x)));
  }
  let patterns = taken("drawer", "folders");
  let grid = all.get("scale").and_then(|s| s.get("grid")).cloned();
  let rules = all.remove("rule_folders");
  let some = |of: [(&str, Option<J>); 2]| J::Object(of.into_iter().filter_map(|(k, v)| Some((k.to_string(), v?))).collect());
  all.insert("theme".into(), J::Object(theme));
  all.insert("dressing".into(), some([("floor", grid), ("", None)]));
  all.insert("folders".into(), some([("patterns", patterns), ("rules", rules)]));
  // (what is kept under a digit was a list with holes)
  let by_digit = |v: Option<&mut J>| {
    if let Some(v) = v {
      if let J::Array(a) = v {
        *v = J::Object(std::mem::take(a).into_iter().enumerate().filter(|(_, x)| !x.is_null()).map(|(i, x)| ((i + 1).to_string(), x)).collect());
      }
    }
  };
  by_digit(all.get_mut("overlays").and_then(|o| o.get_mut("sets")));
  by_digit(all.get_mut("vis").and_then(|o| o.get_mut("boards")));
  if let Some(f) = all.get_mut("frames") {
    *f = if let Some(n) = f.get("At") { n.clone() } else { json!("display") };
  }
  let mut s: Settings = serde_json::from_value(v).map_err(no)?;
  s.here = here;
  match s.wrong() {
    Some((at, why)) => Err((None, format!("{} {why}", name_of(&at)))),
    None => Ok(s),
  }
}

// ---- writing ----------------------------------------------------------------------------------------

/// What `of` holds, as its file has it: a table, every one within it in line.
fn full<T: Serialize>(of: &T) -> Result<InlineTable, String> {
  let mut v = of.serialize(ValueSerializer::new()).map_err(|e| format!("cannot be written: {e}"))?;
  short(&mut v);
  match v {
    Value::InlineTable(t) => Ok(t),
    v => Err(format!("cannot be written: {} is no table", v.type_name())),
  }
}

/// Its numbers as short as they are read back the same: 0.1, which is kept in 32 bits, and not 0.10000000149011612.
fn short(v: &mut Value) {
  match v {
    Value::Float(f) => {
      let x = *f.value();
      if x.is_finite() && (x as f32) as f64 == x {
        *v = Value::from((x as f32).to_string().parse::<f64>().unwrap_or(x));
      }
    }
    Value::Array(a) => a.iter_mut().for_each(short),
    Value::InlineTable(t) => t.iter_mut().for_each(|(_, v)| short(v)),
    _ => {}
  }
}

/// Whether two values made here are one: they are written alike.
fn same(a: &Value, b: &Value) -> bool {
  a.to_string() == b.to_string()
}

/// What a file holds of `now`: what is not as `shipped`. A board is one thing, and is all there where a panel of it was moved: what it leaves
/// out would else follow the next release's.
fn changed(now: &InlineTable, shipped: &InlineTable) -> InlineTable {
  let mut out = InlineTable::new();
  for (k, v) in now.iter() {
    match (v, shipped.get(k)) {
      (v, Some(w)) if same(v, w) => {}
      (Value::InlineTable(t), Some(Value::InlineTable(w))) if k != "board" => {
        let below = changed(t, w);
        if !below.is_empty() {
          out.insert(k, Value::InlineTable(below));
        }
      }
      _ => {
        out.insert(k, v.clone());
      }
    }
  }
  out
}

/// The settings as their file holds them.
fn tree(s: &Settings, roots: &Roots) -> Result<InlineTable, String> {
  let mut s = s.clone();
  s.paths(&|p| roots.written(p));
  let mut shipped = Settings::default();
  shipped.paths(&|p| roots.written(p));
  Ok(changed(&full(&s)?, &full(&shipped)?))
}

/// What this machine remembers, as its file holds it.
fn here_tree(h: &Here) -> Result<InlineTable, String> {
  let mut h = h.clone();
  h.paths(&|p| p.to_string());
  Ok(changed(&full(&h)?, &full(&Here::default())?))
}

/// A value under the key of a table `depth` deep in the file: a table of its own under its head where it is one of the first two, or holds
/// others; else in line. A list of rows is a row a line.
fn laid_out(v: &Value, depth: usize) -> Item {
  match v {
    Value::InlineTable(t) if depth < 2 || t.iter().any(|(_, v)| v.is_inline_table()) => {
      let mut out = Table::new();
      // (its head is written where it has a value of its own)
      out.set_implicit(true);
      Item::Table(out)
    }
    Value::InlineTable(_) => Item::Value(Value::InlineTable(InlineTable::new())),
    Value::Array(a) => {
      let mut a = a.clone();
      if a.len() > 1 && a.iter().any(|r| r.is_array() || r.is_inline_table()) || a.to_string().len() > 120 {
        for r in a.iter_mut() {
          r.decor_mut().set_prefix("\n  ");
        }
        a.set_trailing_comma(true);
        a.set_trailing("\n");
      }
      Item::Value(Value::Array(a))
    }
    v => Item::Value(v.clone()),
  }
}

/// In `table` of a file, `depth` deep, what `was` turned into what is `now`: nothing is touched that is the same in both.
fn turned(table: &mut dyn TableLike, was: &InlineTable, now: &InlineTable, depth: usize) {
  let none = InlineTable::new();
  for (k, v) in now.iter() {
    let w = was.get(k);
    if w.is_some_and(|w| same(w, v)) {
      continue;
    }
    if let Value::InlineTable(v_in) = v {
      if !table.get(k).is_some_and(Item::is_table_like) {
        table.insert(k, laid_out(v, depth));
      }
      if let Some(t) = table.get_mut(k).and_then(Item::as_table_like_mut) {
        turned(t, w.and_then(Value::as_inline_table).unwrap_or(&none), v_in, depth + 1);
      }
      continue;
    }
    let Item::Value(mut new) = laid_out(v, depth) else { continue };
    // (what a hand wrote after it stays)
    match table.get_mut(k).and_then(Item::as_value_mut) {
      Some(old) => {
        *new.decor_mut() = old.decor().clone();
        *old = new;
      }
      None => drop(table.insert(k, Item::Value(new))),
    }
  }
  for (k, w) in was.iter().filter(|(k, _)| now.get(k).is_none()) {
    if let (Value::InlineTable(w), Some(t)) = (w, table.get_mut(k).and_then(Item::as_table_like_mut)) {
      turned(t, w, &none, depth + 1);
      if !t.is_empty() {
        continue;
      }
    }
    table.remove(k);
  }
}

/// The text of a file that held `was` and holds `now`; of a new one, where there is no `text`: it holds `now` but for `was`.
fn written(text: Option<&str>, head: &str, was: &InlineTable, now: &InlineTable) -> Result<String, String> {
  let Some(text) = text else {
    let mut doc = DocumentMut::new();
    doc.insert("version", toml_edit::value(VERSION));
    turned(doc.as_table_mut(), was, now, 0);
    return Ok(format!("{head}{doc}"));
  };
  let mut doc = text.parse::<DocumentMut>().map_err(|e| e.to_string())?;
  turned(doc.as_table_mut(), was, now, 0);
  // (its lines end as they did, and an editor's mark of the encoding before them stays)
  let mark = if text.starts_with('\u{feff}') { "\u{feff}" } else { "" };
  let new = format!("{mark}{doc}");
  Ok(if text.contains("\r\n") { new.replace("\r\n", "\n").replace('\n', "\r\n") } else { new })
}

/// The text of a new file of settings.
pub fn settings_text(s: &Settings, roots: &Roots) -> Result<String, String> {
  written(None, HEAD, &InlineTable::new(), &tree(s, roots)?)
}

/// And of what this machine remembers.
pub fn here_text(h: &Here) -> Result<String, String> {
  written(None, HERE_HEAD, &InlineTable::new(), &here_tree(h)?)
}

// ---- keeping ----------------------------------------------------------------------------------------

/// What keeps a person's settings while the program runs.
#[derive(Clone, Debug)]
pub struct Keeper {
  pub places: Places,
  /// what the files held of this run's, as they were read or last written
  settings: InlineTable,
  session: InlineTable,
  /// what the command line made otherwise: it is of this run alone, and in no file
  run: InlineTable,
  /// the settings' file cannot be read: it is not written over
  pub unread: Option<Unread>,
  /// what this machine remembers could not be read as the run began: its file is begun anew
  pub forgot: Option<Unread>,
  /// the lines of it that are no setting's, with the names they give, as it was read
  pub strangers: Vec<(usize, String)>,
}

impl Keeper {
  /// Of a run that found `found` and begins with `now`: what the command line made otherwise is this run's alone, and is not kept. Nothing is
  /// written yet: a start may still be refused, for a wrong word or for want of a display, and then has done nothing. What was read from the file of
  /// the version before goes into this one's with the first that is kept, at the latest as the program ends.
  pub fn begun(places: Places, found: &Found, now: &Settings) -> Keeper {
    let of = |s: &Settings| tree(s, &places.roots).unwrap_or_default();
    let (was, now) = (of(&found.settings), of(now));
    let run = changed(&now, &was);
    let mut k = Keeper { settings: InlineTable::new(), session: InlineTable::new(), run: InlineTable::new(), unread: found.unread.clone(), forgot: found.session_unread.clone(), strangers: found.strangers.clone(), places };
    if found.session_there {
      k.session = here_tree(&found.settings.here).unwrap_or_default();
    }
    k.settings = if found.there { now } else { run.clone() };
    k.run = run;
    k
  }

  /// `now` kept where it is not yet: whether a file was written, or what stands in the way.
  pub fn keep(&mut self, now: &Settings) -> Result<bool, Unread> {
    let session = self.keep_session(&now.here);
    let settings = self.keep_settings(now);
    Ok(settings? | session?)
  }

  fn keep_settings(&mut self, now: &Settings) -> Result<bool, Unread> {
    if let Some(u) = &self.unread {
      return Err(u.clone());
    }
    let file = self.places.settings.clone();
    let no = |why: String| Unread { file: file.clone(), line: None, why };
    let now = tree(now, &self.places.roots).map_err(no)?;
    if now.to_string() == self.settings.to_string() {
      return Ok(false);
    }
    let text = text_of(&file).transpose().and_then(|t| {
      // (a hand may have been at it since)
      if let Some(t) = &t {
        settings_of(t, &self.places.roots)?;
      }
      Ok(t)
    });
    let text = match text {
      Ok(t) => t,
      Err((line, why)) => {
        let u = Unread { file, line, why };
        self.unread = Some(u.clone());
        return Err(u);
      }
    };
    // (a file that is not there, or went, is begun with all there is, but for what the command line made so)
    let new = written(text.as_deref(), HEAD, if text.is_some() { &self.settings } else { &self.run }, &now).map_err(no)?;
    if text.as_deref() != Some(&new) {
      files::write(&file, new.as_bytes()).map_err(no)?;
    }
    self.settings = now;
    Ok(true)
  }

  fn keep_session(&mut self, now: &Here) -> Result<bool, Unread> {
    let file = self.places.session.clone();
    let no = |why: String| Unread { file: file.clone(), line: None, why };
    let now = here_tree(now).map_err(no)?;
    if now.to_string() == self.session.to_string() {
      return Ok(false);
    }
    // (nothing in it was written by a person: one that cannot be read is put aside, and begun anew)
    let text = text_of(&file).and_then(Result::ok).filter(|t| here_of(t).is_ok());
    let mut was = &self.session;
    let none = InlineTable::new();
    if text.is_none() {
      was = &none;
      if files::exists(&file) {
        files::set_aside(&file).map_err(no)?;
      }
    }
    let new = written(text.as_deref(), HERE_HEAD, was, &now).map_err(no)?;
    files::write(&file, new.as_bytes()).map_err(no)?;
    self.session = now;
    Ok(true)
  }

  /// A file that cannot be read put aside, and a new one begun with `now`: where the old one is.
  pub fn anew(&mut self, now: &Settings) -> Result<PathBuf, Unread> {
    let of = self.unread.as_ref().map_or_else(|| self.places.settings.clone(), |u| u.file.clone());
    let aside = files::set_aside(&of).map_err(|why| Unread { file: of, line: None, why })?;
    (self.unread, self.strangers) = (None, Vec::new());
    self.settings = InlineTable::new();
    self.keep(now)?;
    Ok(aside)
  }

  /// The settings' file read again, for a person who changed it by hand or put another in its place.
  pub fn again(&mut self) -> Result<(Settings, Vec<(usize, String)>), Unread> {
    let found = read(&Places { before: None, ..self.places.clone() });
    self.unread = found.unread.clone();
    if let Some(u) = found.unread {
      return Err(u);
    }
    // (it is a person's word now, over what the command line said)
    (self.run, self.strangers) = (InlineTable::new(), found.strangers.clone());
    self.settings = tree(&found.settings, &self.places.roots).unwrap_or_default();
    Ok((found.settings, found.strangers))
  }
}
