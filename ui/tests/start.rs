//! The program as it is started (ui/spec.html, frame.no-console): what it is to Windows, and where its words go. (None of these opens a
//! window: each asks for what the program answers or refuses before it has one.)

use std::{
  path::PathBuf,
  process::{Command, ExitStatus, Stdio},
  time::{Duration, Instant},
};

use crate::common::scratch;

fn program() -> Command {
  Command::new(env!("CARGO_BIN_EXE_ghl-ui"))
}

/// The program run to its end, which is not a minute away: a box that waits to be closed would keep it.
fn ended(cmd: &mut Command) -> ExitStatus {
  let mut child = cmd.spawn().expect("the program runs");
  let t = Instant::now();
  loop {
    if let Some(s) = child.try_wait().expect("it is watched") {
      return s;
    }
    if t.elapsed() > Duration::from_secs(60) {
      let _ = child.kill();
      panic!("it waits for somebody: a box that nobody was to see");
    }
    std::thread::sleep(Duration::from_millis(20));
  }
}

/// spec: frame.no-console
#[test]
fn the_program_is_a_window_to_windows_which_opens_no_console_for_it() {
  let b = std::fs::read(env!("CARGO_BIN_EXE_ghl-ui")).expect("the program");
  let number = |at: usize, bytes: usize| b[at..at + bytes].iter().rev().fold(0usize, |n, x| (n << 8) | *x as usize);
  let head = number(0x3c, 4);
  assert_eq!(&b[head..head + 4], b"PE\0\0", "guard: a program of Windows'");
  // (the subsystem in its head: 2 is a window's, 3 that of a program for which Explorer opens a console)
  assert_eq!(number(head + 24 + 68, 2), 2);
}

/// spec: frame.no-console
#[test]
fn a_script_has_the_programs_words_in_the_pipe_or_the_file_it_gave_for_them() {
  let (there, gone) = (ghl_ui::patterns::counter(), PathBuf::from("no such pattern.rle"));
  let out = program().arg("--opens").arg(&there).arg(&gone).output().expect("the program runs");
  let said = String::from_utf8(out.stdout).expect("words");
  let lines: Vec<Vec<&str>> = said.lines().map(|l| l.split('\t').collect()).collect();
  assert_eq!((lines.len(), lines[0][0], lines[0][2]), (2, "opens", "ok"), "{said}");
  assert!(lines[1][1] == "no such pattern.rle" && lines[1][2] != "ok" && out.status.success(), "{said}");
  // what ends it is in the file, with the exit code it had, and no box waits for anybody
  let path = scratch("words.txt", b"");
  let words = std::fs::File::create(&path).expect("a file for its words");
  let code = ended(program().args(["--display", "nowhere"]).stdout(Stdio::null()).stderr(words)).code();
  let said = std::fs::read_to_string(&path).expect("its words");
  assert_eq!((code, said.trim_end()), (Some(2), "ghl-ui: no display \"nowhere\": `ghl-ui --displays` lists them"));
}

/// Thrown away by whoever started the program, its words are had: nothing comes up over a screen for them.
/// spec: frame.no-console
#[test]
fn words_thrown_away_come_up_in_no_box() {
  let code = ended(program().args(["--display", "nowhere"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())).code();
  assert_eq!(code, Some(2));
}
