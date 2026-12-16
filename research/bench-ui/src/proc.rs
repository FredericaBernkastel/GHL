//! The processes: bench_ui.py's commands, their lines, and their ends.

use std::{
  fs::OpenOptions,
  io::{BufRead, BufReader, Read, Write},
  path::{Path, PathBuf},
  process::{Child, Command, Stdio},
  sync::mpsc::Sender,
  thread,
  time::{Duration, Instant},
};

use serde::Deserialize;
use serde_json::Value;

/// One thing a batch needs, as `bench_ui.py check --json` says it.
#[derive(Clone, Deserialize)]
pub struct Check {
  pub name: String,
  pub ok: bool,
  pub required: bool,
  pub detail: String,
}

/// What reaches the interface's thread.
pub enum Msg {
  /// a line a job printed; `serial` tells this run of the job from an earlier one that was stopped
  Line { job: usize, serial: u64, text: String },
  /// one of a job's two streams ended
  Eof { job: usize, serial: u64 },
  /// the checks (`bench_ui.py check`)
  Checked(Result<Vec<Check>, String>),
  /// the batch (`bench_ui.py plan`)
  Planned(Result<Value, String>),
}

/// `python -u research/tools/bench_ui.py ARGS`, from the repository's root.
pub fn python(py: &str, root: &Path, args: &[String]) -> Command {
  let mut c = Command::new(py);
  c.arg("-u")
    .arg(root.join("research").join("tools").join("bench_ui.py"))
    .args(args)
    .current_dir(root)
    .env("PYTHONIOENCODING", "utf-8")
    .stdin(Stdio::null());
  c
}

/// The JSON of a result line (`@result {...}`), the line a program reads.
pub fn result_of(text: &str) -> Option<Value> {
  text.strip_prefix("@result ").and_then(|j| serde_json::from_str(j).ok())
}

/// A command run to its end: its result line, or what it said last where it gave none.
pub fn capture(mut cmd: Command) -> Result<Value, String> {
  let out = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).output().map_err(|e| format!("cannot run Python: {e}"))?;
  let stdout = String::from_utf8_lossy(&out.stdout);
  if let Some(v) = stdout.lines().rev().find_map(result_of) {
    return Ok(v);
  }
  let stderr = String::from_utf8_lossy(&out.stderr);
  let said: Vec<&str> = stderr.lines().chain(stdout.lines()).filter(|l| !l.trim().is_empty()).collect();
  let tail = said[said.len().saturating_sub(4)..].join(" / ");
  Err(format!("{} ({})", if tail.is_empty() { "no answer".into() } else { tail }, out.status))
}

/// A job's process, its two streams read line by line on threads of their own: each line goes to
/// its log and to the interface. Its standard input is its lifeline (`bench_ui.py job --lifeline`):
/// a pipe nobody writes to, held in the child's `stdin` for as long as the job is wanted. When it
/// closes, because `end` closes it or because this process ends however it ends (a closed terminal,
/// a crash, a kill), the job ends every program it started and then itself: on every system alike.
pub fn spawn(mut cmd: Command, job: usize, serial: u64, log: &Path, tx: &Sender<Msg>) -> std::io::Result<Child> {
  if let Some(d) = log.parent() {
    std::fs::create_dir_all(d)?;
  }
  let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
  let (out, err) = (child.stdout.take().expect("piped"), child.stderr.take().expect("piped"));
  pump(out, job, serial, log.to_path_buf(), tx.clone());
  pump(err, job, serial, log.to_path_buf(), tx.clone());
  Ok(child)
}

fn pump(stream: impl Read + Send + 'static, job: usize, serial: u64, log: PathBuf, tx: Sender<Msg>) {
  thread::spawn(move || {
    let mut file = OpenOptions::new().create(true).append(true).open(&log).ok();
    let mut r = BufReader::new(stream);
    let mut buf = Vec::new();
    loop {
      buf.clear();
      match r.read_until(b'\n', &mut buf) {
        Ok(0) | Err(_) => break,
        Ok(_) => {
          if let Some(f) = file.as_mut() {
            let _ = f.write_all(&buf);
          }
          let text = String::from_utf8_lossy(&buf).trim_end().to_string();
          if tx.send(Msg::Line { job, serial, text }).is_err() {
            return;
          }
        }
      }
    }
    let _ = tx.send(Msg::Eof { job, serial });
  });
}

/// Jobs ended now, with everything they started: their lifelines cut, which ends them within a
/// moment, and those still running after a few seconds killed outright (their own programs then
/// end with them only where the job reached its lifeline's watch).
pub fn end(children: Vec<&mut Child>) {
  let mut children = children;
  for c in children.iter_mut() {
    drop(c.stdin.take());
  }
  let until = Instant::now() + Duration::from_secs(5);
  for c in children {
    loop {
      match c.try_wait() {
        Ok(None) if Instant::now() < until => thread::sleep(Duration::from_millis(50)),
        Ok(None) => {
          let _ = c.kill();
          let _ = c.wait();
          break;
        }
        _ => break,
      }
    }
  }
}
