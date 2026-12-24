//! The code's shape (ui/spec.html, How it is built and held): what each module never names, held
//! over the modules' sources.

use std::path::{Path, PathBuf};

/// (module, a name it never uses, why)
const NEVER: &[(&str, &str, &str)] = &[
  ("app", "winit", "app names no window"),
  ("app", "wgpu", "app names no GPU"),
  ("app", "std::fs", "app names no file"),
  ("app", "Instant", "app asks no clock"),
  ("app", "SystemTime", "app asks no clock"),
  ("app", "std::thread", "app starts no thread"),
  ("app", "windows_sys", "app names no Windows"),
  ("layout", "std::", "layout reads nothing but its arguments"),
  ("layout", "crate::app", "layout reads nothing but its arguments"),
  ("keys", "std::fs", "keys hold no file"),
  ("keys", "winit", "the keymap is data, not the window's"),
  ("compose", "ghl::Universe", "compose never calls the engine"),
  ("compose", "Session", "compose never calls the engine"),
  ("compose", "Instant", "compose asks no clock"),
  ("compose", "std::fs", "compose names no file"),
  ("compose", "winit", "compose names no window"),
  ("settings", "std::fs", "settings are written by the files module"),
  ("patterns", "std::fs", "patterns read through the files module"),
  ("work", "std::fs", "work names no file"),
  // where a dense grid on the GPU holds the state, the box is a count that drains the GPU's queue:
  // asked at every frame on the session's thread it took a third of the run's generations
  ("app/visuals", "bounding_box(", "the visuals' fetches frame the cells by the app's box of the live cells (`Params::bbox`), the one the rest of the window uses, not one of their own"),
];

fn src() -> PathBuf {
  Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn sources(m: &str) -> Vec<(PathBuf, String)> {
  let mut v = Vec::new();
  let file = src().join(format!("{m}.rs"));
  if file.exists() {
    v.push((file.clone(), std::fs::read_to_string(&file).expect("a source")));
  }
  // the module's folder, and the folders in it
  let mut dirs = vec![src().join(m)];
  while let Some(dir) = dirs.pop() {
    if !dir.is_dir() {
      continue;
    }
    for e in std::fs::read_dir(dir).expect("a module's folder").flatten() {
      if e.path().is_dir() {
        dirs.push(e.path());
      } else {
        v.push((e.path(), std::fs::read_to_string(e.path()).expect("a source")));
      }
    }
  }
  v
}

/// The code of a line, without its comment.
fn code(line: &str) -> &str {
  line.split("//").next().unwrap_or("")
}

#[test]
fn every_module_keeps_to_what_it_never_does() {
  for (m, name, why) in NEVER {
    for (path, text) in sources(m) {
      for (i, line) in text.lines().enumerate() {
        assert!(!code(line).contains(name), "{}:{}: {why} ({name})", path.display(), i + 1);
      }
    }
  }
}

#[test]
fn only_the_platform_names_the_window_and_only_files_name_the_disk() {
  let mut stack = vec![src()];
  while let Some(d) = stack.pop() {
    for e in std::fs::read_dir(&d).expect("a folder").flatten() {
      let p = e.path();
      if p.is_dir() {
        stack.push(p);
        continue;
      }
      let name = p.file_name().expect("a name").to_string_lossy().into_owned();
      let text = std::fs::read_to_string(&p).expect("a source");
      for (i, line) in text.lines().enumerate() {
        let c = code(line);
        if name != "platform.rs" && name != "main.rs" {
          assert!(!c.contains("winit::") && !c.contains("windows_sys") && !c.contains("rfd::"), "{}:{}: only the platform names the window", p.display(), i + 1);
        }
        if name != "files.rs" {
          assert!(!c.contains("std::fs"), "{}:{}: only the files module names the disk", p.display(), i + 1);
        }
        if name != "platform.rs" && name != "work.rs" {
          assert!(!c.contains("std::thread::spawn") && !c.contains("thread::Builder"), "{}:{}: only the platform and work start threads", p.display(), i + 1);
        }
      }
    }
  }
}

/// `Cargo.toml` turns cargo's own search for test programs off: a file here runs only where a program's root names it.
#[test]
fn every_file_of_tests_is_a_module_of_one_of_the_two_programs() {
  let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
  let roots = ["all", "alone"].map(|r| std::fs::read_to_string(tests.join(format!("{r}.rs"))).expect("a program's root"));
  let named: Vec<&str> = roots.iter().flat_map(|r| r.lines()).filter_map(|l| l.strip_prefix("mod ")?.strip_suffix(';')).collect();
  for e in std::fs::read_dir(&tests).expect("the tests").flatten() {
    let file = e.file_name().to_string_lossy().into_owned();
    if let Some(m) = file.strip_suffix(".rs").filter(|m| !["all", "alone"].contains(m)) {
      assert_eq!(named.iter().filter(|n| **n == m).count(), 1, "tests/{file} is named once, in tests/all.rs or in tests/alone.rs");
    }
  }
}
