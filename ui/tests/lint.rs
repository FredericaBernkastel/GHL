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

/// The colours a person gave a rule's states are the ones wherever its cells are drawn: a rule's own are asked for in one place, which puts the given
/// ones over them.
/// spec: own.colours
#[test]
fn a_rules_own_colours_are_read_in_one_place() {
  let mut asked = 0;
  for (_, path, text) in everything().iter().filter(|s| !s.0) {
    let name = path.to_string_lossy().replace('\\', "/");
    for (n, c) in lines(text) {
      for (at, _) in c.match_indices(".palette()") {
        let of = c[..at].rsplit(|x: char| !(x.is_alphanumeric() || x == '_' || x == ')' || x == '(')).next().unwrap_or("");
        // (`a` is the app, whose palette is the one with the given colours; `b` the chrome being built, whose palette is that of the commands)
        if !["a", "b", "self"].contains(&of) {
          assert!(name.ends_with("app/colours.rs"), "{name}:{n}: a rule's own colours: `App::palette`, or `Palettes::of`");
          asked += 1;
        }
      }
    }
  }
  assert_eq!(asked, 1, "guard: the one place is found");
}

/// The visuals and the rulers draw their words with a face of their own, made of the signs they write: one that is not among them is a question
/// mark on screen.
/// spec: vis.terms
#[test]
fn the_visuals_write_no_sign_their_face_lacks() {
  // (a digit over the line is one of the line's, drawn smaller and higher)
  let has = |c: char| c.is_ascii() || ghl_ui::compose::chrome::VIS_CHARSET.contains(c) || "⁰¹²³⁴⁵⁶⁷⁸⁹⁻".contains(c);
  let mut signs = 0;
  for (_, path, text) in &everything() {
    let name = path.to_string_lossy().replace('\\', "/");
    if !["src/compose/vis/", "src/compose/vis.rs", "src/app/vis", "src/vis", "src/nodata.rs"].iter().any(|p| name.contains(p)) {
      continue;
    }
    for (n, c) in lines(text) {
      let written = c.split("\\u{").skip(1).filter_map(|e| char::from_u32(u32::from_str_radix(e.split_once('}')?.0, 16).ok()?));
      for s in c.chars().chain(written).filter(|s| !s.is_ascii()) {
        assert!(has(s), "{name}:{n}: {s:?} is not in VIS_CHARSET");
        signs += 1;
      }
    }
  }
  assert!(signs > 100, "guard: their signs are found: {signs}");
}

/// A test starts the program as nobody (`common::starts`, and `unseen`): started plainly it finds the settings of whoever runs the tests, and as it
/// ends it keeps what it has.
/// spec: own.settings
#[test]
fn no_test_starts_the_program_with_a_persons_settings() {
  let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
  let (mut dirs, mut starts) = (vec![tests], 0);
  while let Some(d) = dirs.pop() {
    for e in std::fs::read_dir(&d).expect("the tests").flatten() {
      let name = e.path().to_string_lossy().replace('\\', "/");
      if e.path().is_dir() {
        dirs.push(e.path());
      } else if name.ends_with(".rs") && !name.ends_with("common/mod.rs") && !name.ends_with("lint.rs") {
        for (n, c) in lines(&std::fs::read_to_string(e.path()).expect("a test's source")) {
          assert!(!c.contains("CARGO_BIN_EXE"), "{name}:{n}: the program is `common::GHL_UI`");
          // (python, and Golly's own program)
          let other = |of: &str| of.starts_with("\"python\"") || of.starts_with("PROGRAM)");
          assert!(c.split("Command::new(").skip(1).all(other), "{name}:{n}: the program is started by `common::starts`");
          assert!(!c.contains("CreateProcessW(") || name.ends_with("unseen.rs"), "{name}:{n}: the program is started by `common::starts`");
          starts += usize::from(c.contains("starts(GHL_UI)") || c.contains("starts(exe())"));
        }
      }
    }
  }
  assert!(starts >= 4, "guard: the starts are found: {starts}");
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

/// The words between quotes in a source, each with its line: what stands in comments and single characters left out.
fn literals(text: &str) -> Vec<(usize, String)> {
  let c: Vec<char> = text.chars().collect();
  let (mut v, mut i, mut line) = (Vec::new(), 0, 1);
  let is = |i: usize, w: char| c.get(i) == Some(&w);
  while i < c.len() {
    match c[i] {
      '\n' => line += 1,
      '/' if is(i + 1, '/') => {
        while i + 1 < c.len() && !is(i + 1, '\n') {
          i += 1;
        }
      }
      // (a character; else it is a lifetime)
      '\'' if is(i + 1, '\\') => {
        i += 3;
        while i < c.len() && !is(i, '\'') {
          i += 1;
        }
      }
      '\'' if is(i + 2, '\'') => i += 2,
      '"' => {
        // (one begun with `r#` ends with as many `#`)
        let raw = c[..i].iter().rev().take_while(|h| **h == '#').count();
        let raw = (i > raw && c[i - raw - 1] == 'r').then_some(raw);
        let (from, mut words) = (line, String::new());
        i += 1;
        while i < c.len() && !(is(i, '"') && (0..raw.unwrap_or(0)).all(|k| is(i + 1 + k, '#'))) {
          if raw.is_none() && is(i, '\\') {
            i += 1;
          }
          line += usize::from(is(i, '\n'));
          words.extend(c.get(i));
          i += 1;
        }
        v.push((from, words));
      }
      _ => {}
    }
    i += 1;
  }
  v
}

/// Whether a sentence has a key in it: a chord, one after a group's letter, or one in brackets after what it does.
fn names_a_key(words: &str, keys: &[String]) -> bool {
  let c: Vec<char> = words.chars().collect();
  let chord = ["Ctrl+", "Alt+", "Shift+"].iter().any(|m| words.split(m).skip(1).any(|rest| !rest.is_empty()));
  let group = c.windows(3).enumerate().any(|(i, w)| {
    let ends = |k: Option<&char>| k.is_none_or(|c| !c.is_alphanumeric());
    "OFLP".contains(w[0]) && w[1] == ' ' && (w[2].is_ascii_uppercase() || "\u{2190}\u{2191}\u{2192}\u{2193}".contains(w[2])) && ends(i.checked_sub(1).map(|k| &c[k])) && ends(c.get(i + 3))
  });
  chord || group || keys.iter().any(|k| words.contains(&format!("({k})")))
}

/// A key is a person's to change: no sentence of the program has one written in it. Each names the command, and has the key that is on as it is said
/// ([`keys::Printed::said`]). What nobody changes may be written: a field's own keys, Esc and Enter, and the digits after a group's letter.
/// spec: own.keys
#[test]
fn no_key_is_written_among_the_programs_words() {
  let table = ghl_ui::keys::Keymap::from_json(ghl_ui::keys::TABLE).expect("the table");
  // (a digit in brackets is a number, as of a part of the paper's figures)
  let written = |k: &String| ["Esc", "Enter"].contains(&k.as_str()) || k.chars().all(|c| c.is_ascii_digit());
  let keys: Vec<String> = table.rows.iter().filter_map(|r| r.key.clone()).filter(|k| !written(k)).collect();
  assert!(keys.len() > 60 && names_a_key("Leave it first (Home)", &keys) && names_a_key("F H lets them go on", &keys) && names_a_key("Ctrl+O opens one", &keys), "guard");
  assert!(!names_a_key("F 1 to F 6", &keys) && !names_a_key("Shift+", &keys) && !names_a_key("Leave it first (Esc)", &keys) && !names_a_key("UP TO", &keys), "guard");
  // (the table itself; the command line's help, which is of the program as it is shipped)
  let whole = ["src/keys.rs", "src/start.rs"];
  // a field's own
  let fields = [("compose/chrome/rules.rs", "Ctrl+Enter"), ("compose/chrome/settings.rs", "Shift+Enter")];
  let mut seen = 0;
  for (_, path, text) in everything() {
    let name = path.to_string_lossy().replace('\\', "/");
    if whole.iter().any(|w| name.ends_with(w)) {
      continue;
    }
    let own = text.find("\n#[cfg(test)]\nmod tests").unwrap_or(text.len());
    for (n, words) in literals(&text[..own]) {
      // (a program of the graphics card's)
      if words.contains('\n') && words.contains("fn ") && words.contains(';') {
        continue;
      }
      seen += 1;
      let field = fields.iter().any(|(f, k)| name.ends_with(f) && words == *k);
      assert!(field || !names_a_key(&words, &keys), "{name}:{n}: name the command, `[action]`, and it is said with its key: {words}");
    }
  }
  assert!(seen > 2000, "guard: {seen} words between quotes");
}
