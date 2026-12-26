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
          assert!(!c.contains("winit::") && !c.contains("rfd::"), "{}:{}: only the platform names the window", p.display(), i + 1);
          assert!(name == "terminal.rs" || name == "refresh.rs" || !c.contains("windows_sys"), "{}:{}: only the platform, the terminal and the refreshes name Windows", p.display(), i + 1);
        }
        if name != "files.rs" {
          assert!(!c.contains("std::fs"), "{}:{}: only the files module names the disk", p.display(), i + 1);
        }
        if name != "platform.rs" && name != "work.rs" && name != "refresh.rs" {
          assert!(!c.contains("std::thread::spawn") && !c.contains("thread::Builder"), "{}:{}: only the platform, the refreshes and work start threads", p.display(), i + 1);
        }
      }
    }
  }
}

/// The program is a window: a line written past `terminal` reaches no terminal it was started from.
/// spec: frame.no-console
#[test]
fn every_word_of_the_program_goes_through_its_terminal() {
  for (_, path, text) in everything() {
    // (a module's own tests, at its foot, print to who runs them)
    let own = text.find("\n#[cfg(test)]\nmod tests").unwrap_or(text.len());
    for (i, line) in text[..own].lines().enumerate() {
      let c = code(line);
      assert!(!["println!", "print!", "dbg!"].iter().any(|w| c.contains(w)), "{}:{}: `say!` or `answer!` it", path.display(), i + 1);
    }
  }
}

/// What egui draws by itself, in looks that are not the kit's.
const EGUIS_OWN: &[&str] = &[
  "Button::image", "egui::Button", "egui::Label", "egui::Checkbox", "egui::RadioButton", "egui::Slider", "egui::DragValue", "egui::TextEdit", "egui::ComboBox",
  "egui::CollapsingHeader", "egui::ProgressBar", "egui::Spinner", "egui::Separator", "egui::Hyperlink", "egui::Link", "egui::SelectableLabel", "egui::Window", "egui::Modal",
  "egui::SidePanel", "egui::TopBottomPanel", "egui::Grid", "egui::MenuBar", "egui::Frame::new", "egui::Frame::popup", "egui::Frame::window", "egui::Frame::menu", "Frame::group",
  "ui.button(", "ui.small_button(", "ui.label(", "ui.heading(", "ui.monospace(", "ui.separator(", "ui.checkbox(", "ui.radio(", "ui.selectable_label(", "ui.selectable_value(",
  "ui.menu_button(", "ui.collapsing(", "ui.group(", "ui.hyperlink", "ui.link(", "ui.text_edit", "ui.color_edit", "ui.spinner(", "ui.toggle_value(",
  ".on_hover_text", ".on_disabled_hover_text", ".on_hover_ui",
];

/// Every source of the program, and of the crate of its controls: whether it is the crate's, its path, its text.
fn everything() -> Vec<(bool, PathBuf, String)> {
  let crate_ = Path::new(env!("CARGO_MANIFEST_DIR")).join("controls/src");
  let mut v = Vec::new();
  for (own, root) in [(false, src()), (true, crate_)] {
    let mut dirs = vec![root];
    while let Some(d) = dirs.pop() {
      for e in std::fs::read_dir(d).expect("a folder").flatten() {
        if e.path().is_dir() {
          dirs.push(e.path());
        } else if e.path().extension().is_some_and(|x| x == "rs") {
          v.push((own, e.path(), std::fs::read_to_string(e.path()).expect("a source")));
        }
      }
    }
  }
  v
}

/// A line of a source that is code, by its number.
fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
  text.lines().enumerate().map(|(i, l)| (i + 1, code(l)))
}

/// Every control on screen is one of the crate's (`ui/controls`), in the kit's looks: the program draws none of egui's own, and nor does the
/// crate, which has egui scroll and nothing else.
/// spec: own.window
#[test]
fn no_control_is_eguis_own() {
  let all = everything();
  assert!(all.len() > 100, "guard: {} sources", all.len());
  for (own, path, text) in &all {
    for (n, c) in lines(text) {
      for name in EGUIS_OWN {
        assert!(!c.contains(name), "{}:{n}: {name} is egui's own, and the kit has its own", path.display());
      }
      assert!(!c.contains("ScrollArea") || path.ends_with("scroll.rs"), "{}:{n}: what scrolls is controls::Scroll", path.display());
      // and the crate knows nothing of the program that uses it
      for name in ["ghl::", "ghl_ui", "winit", "wgpu", "std::fs", "std::thread", "Instant", "SystemTime"] {
        assert!(!own || !c.contains(name), "{}:{n}: the controls know egui, and nothing of the program ({name})", path.display());
      }
    }
  }
}

/// Whatever a person can press or drag is a control of the crate, or one of the instruments it names ([`controls::Instrument`]): the program asks egui for
/// the pointer over a place, and never for a press on one. Every instrument is one the specification draws, of an item that is built.
/// spec: own.window
#[test]
fn whatever_is_pressed_is_a_control_of_the_kit_or_one_of_its_instruments() {
  let mut hovers = 0;
  for (_, path, text) in everything().iter().filter(|s| !s.0) {
    for (n, c) in lines(text) {
      let mut rest = c;
      while let Some(at) = rest.find("Sense::") {
        rest = &rest[at + "Sense::".len()..];
        assert!(rest.starts_with("hover()"), "{}:{n}: a press is a control's of the crate, or an Instrument's: {c}", path.display());
        hovers += 1;
      }
      for name in ["Sense {", "Sense(", ".sense(", "on_click", "interact_with_hovered"] {
        assert!(!c.contains(name), "{}:{n}: {name}: a press is a control's of the crate, or an Instrument's", path.display());
      }
    }
  }
  assert!(hovers > 10, "guard: {hovers} places the pointer is asked over");
  let spec = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("spec.html")).expect("the specification");
  for i in controls::Instrument::ALL {
    let item = spec.lines().find(|l| l.starts_with(&format!("{{\"id\": \"{}\"", i.drawn()))).unwrap_or_else(|| panic!("{i:?}: no item {}", i.drawn()));
    assert!(item.contains("\"state\": \"built\""), "{i:?}: {} is not built", i.drawn());
  }
}

/// The chrome lays every mark down in one colour, mixed once with what it lies on, as the drawings mix it (`controls::Pen::mix`), or where the universe is to
/// show through it, in the colour that comes to the same ([`controls::Pen::veil`]): egui would blend a half-transparent one in linear light, and it comes
/// out brighter than it is drawn.
/// spec: own.window
#[test]
fn the_chrome_paints_nothing_half_transparent_by_itself() {
  let mut seen = 0;
  for (_, path, text) in everything().iter().filter(|s| !s.0) {
    let name = path.to_string_lossy().replace('\\', "/");
    if !name.contains("compose/chrome") && !name.ends_with("compose/kit.rs") {
      continue;
    }
    seen += 1;
    for (n, c) in lines(text) {
      for by in ["theme::at(", "gamma_multiply", "linear_multiply", "Color32::from_rgba", "from_white_alpha", "from_black_alpha", "with_blur_width"] {
        assert!(!c.contains(by), "{name}:{n}: {by}: Pen::mix, or Pen::veil over the universe");
      }
    }
  }
  assert!(seen >= 10, "guard: {seen} sources of the chrome");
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
