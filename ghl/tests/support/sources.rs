//! Where the tests, examples and benches find patterns and rule files, named as
//! research/tools/sources.py names them: relative to `research/` where a name begins with one of its
//! submodules (`golly/Patterns/...`: Golly's git, the files of Golly 5.1; `hutton32-computer/...`;
//! `ruletablerepository/downloads/...`), else relative to `research/patterns`. Only plain files of
//! the submodules' checkouts are read here; a file of another commit (`golly@...`) or a zip's member
//! is for sources.py to take out.

#![allow(dead_code)]

use std::path::PathBuf;

/// The submodules below `research/`.
pub const SUBMODULES: [&str; 3] = ["golly", "ruletablerepository", "hutton32-computer"];

/// The repository's `research` folder.
pub fn research() -> PathBuf {
  PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research")
}

/// The checkout of submodule `name` (one of [`SUBMODULES`]). Panics with the command that fetches
/// it where it is missing or empty.
pub fn submodule(name: &str) -> PathBuf {
  let dir = research().join(name);
  let filled = std::fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_some());
  assert!(filled, "{} is missing; run: git submodule update --init research/{name}", dir.display());
  dir
}

/// Golly's git, `research/golly`.
pub fn golly() -> PathBuf {
  submodule("golly")
}

/// A file of a submodule by its name relative to `research/` (`ruletablerepository/downloads/Nobili32.table`).
pub fn file(name: &str) -> PathBuf {
  let first = name.split('/').next().unwrap_or("");
  assert!(SUBMODULES.contains(&first), "{name}: not a file of a submodule (one of {SUBMODULES:?})");
  assert!(!name.contains(".zip/"), "{name}: a zip's member; take it out with `python research/tools/sources.py`");
  submodule(first);
  research().join(name)
}

/// A pattern by its name: a submodule's file ([`file`]) where it begins with a submodule's folder,
/// else a file of `research/patterns`.
pub fn pattern(name: &str) -> PathBuf {
  let first = name.split('/').next().unwrap_or("");
  if first.contains('@') {
    panic!("{name}: a file of another commit; take it out with `python research/tools/sources.py`");
  }
  if SUBMODULES.contains(&first) {
    file(name)
  } else {
    research().join("patterns").join(name)
  }
}
