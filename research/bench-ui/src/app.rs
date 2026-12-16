//! The batch as jobs: what is done, what runs, what comes next, and when.
//!
//! The truth of what is done is on the disk, in the files bench_ui.py writes whole or not at all;
//! `bench_ui.py plan` reads it at every start, so a batch interrupted anyhow continues where its
//! files say. The runner keeps beside them only what makes its estimates (runner.json: how long each
//! kind of job took, and the time spent) and what it could not do.

use std::{
  collections::{BTreeMap, VecDeque},
  fs,
  io::{Read, Seek, SeekFrom},
  path::{Path, PathBuf},
  process::{Child, ExitStatus},
  sync::mpsc::{self, Receiver, Sender},
  thread,
  time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
  figure::Mark,
  proc::{self, Check, Msg},
  Args,
};

/// A job's tries before it is left failed for this session (the next start tries it again).
const TRIES: u32 = 3;
/// Notes kept for the footer, results for the list of what is done.
const NOTES: usize = 40;
const RECENT: usize = 400;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
  /// bgolly with one algorithm: runs side by side with others of its kind
  Golly,
  /// a rule's GPU kernels compiled before its first measured case
  Warm,
  /// the window, measured
  Ui,
  /// the report, the figure and the ZIP
  Finish,
}

impl Kind {
  pub fn name(self) -> &'static str {
    match self {
      Kind::Golly => "golly",
      Kind::Warm => "warm",
      Kind::Ui => "ui",
      Kind::Finish => "finish",
    }
  }

  /// A job that has the machine to itself: every kind but bgolly's (a run of the window measured
  /// beside another program would measure both).
  pub fn alone(self) -> bool {
    self != Kind::Golly
  }

  /// Seconds a job of this kind takes, before any has been timed.
  fn prior(self, seconds: u32) -> f64 {
    match self {
      Kind::Golly => f64::from(seconds) + 3.0,
      Kind::Ui => f64::from(seconds) + 10.0,
      Kind::Warm => 25.0,
      Kind::Finish => 20.0,
    }
  }
}

pub struct Case {
  pub id: String,
  pub rule: String,
  pub name: String,
  /// its mark in the figure, once both programs ran it
  pub mark: Option<Mark>,
  pub ui_done: bool,
  /// why the window does not open its pattern (`bench_ui.py plan`, from `ghl-ui --opens`): the
  /// case is then not scheduled, nor counted among the patterns to measure
  pub refused: Option<String>,
}

impl Case {
  /// The pattern's file name.
  pub fn file(&self) -> &str {
    self.name.rsplit('/').next().unwrap_or(&self.name)
  }
}

pub struct Run {
  child: Child,
  serial: u64,
  pub started: Instant,
  /// the last line it printed
  pub last: String,
  /// what the window's log says of the run in progress
  pub live: String,
  result: Option<Value>,
  eofs: u8,
  exit: Option<ExitStatus>,
}

pub enum State {
  Pending,
  Running(Box<Run>),
  Done,
  /// left after its tries, for this session (why: `Saved::failed`)
  Failed,
}

pub struct Job {
  pub kind: Kind,
  pub case: usize,
  pub algo: Option<String>,
  /// the jobs to be settled before this one starts
  deps: Vec<usize>,
  pub state: State,
  pub attempts: u32,
}

impl Job {
  pub fn settled(&self) -> bool {
    matches!(self.state, State::Done | State::Failed)
  }

  pub fn name(&self, cases: &[Case]) -> String {
    let id = cases.get(self.case).map_or("", |c| c.id.as_str());
    match self.kind {
      Kind::Golly => format!("golly-{id}-{}", self.algo.as_deref().unwrap_or("")),
      Kind::Finish => "finish".into(),
      k => format!("{}-{id}", k.name()),
    }
  }
}

/// What the runner keeps of a batch beside bench_ui.py's files (runner.json).
#[derive(Default, Serialize, Deserialize)]
pub struct Saved {
  /// per kind of job: how many were timed, and their seconds in all
  pub durations: BTreeMap<String, (u32, f64)>,
  /// seconds during which something of the batch ran, over every session
  pub elapsed_s: f64,
  /// jobs left failed, with why
  pub failed: BTreeMap<String, String>,
  pub sessions: u32,
}

pub enum Phase {
  Checking,
  Planning,
  /// the batch cannot begin: why
  Blocked(String),
  Running,
  Done,
}

pub struct Batch {
  pub dir: PathBuf,
  pub label: String,
  pub seconds: u32,
  pub memory: u32,
  pub size: String,
  /// the display every window of the batch runs on, by its name (none in a batch made before
  /// batches had one: the primary display)
  pub display: Option<String>,
  pub only: Option<String>,
  pub created: String,
}

pub struct Note {
  pub warn: bool,
  pub text: String,
}

pub struct Entry {
  pub ok: bool,
  pub text: String,
}

pub struct App {
  pub args: Args,
  root: PathBuf,
  pub phase: Phase,
  pub checks: Vec<Check>,
  pub batch: Option<Batch>,
  pub cases: Vec<Case>,
  pub jobs: Vec<Job>,
  pub saved: Saved,
  pub paused: bool,
  pub quit: bool,
  quit_armed: bool,
  pub figure_only: bool,
  pub notes: VecDeque<Note>,
  pub recent: VecDeque<Entry>,
  pub zip: Option<String>,
  serial: u64,
  tx: Sender<Msg>,
  rx: Receiver<Msg>,
  /// since when something ran, uncounted in `saved.elapsed_s` yet
  busy_since: Option<Instant>,
  last_look: Instant,
}

/// `bench_ui.py check`'s arguments for these settings.
pub fn check_args(a: &Args, json: bool) -> Vec<String> {
  let mut v: Vec<String> = vec!["check".into(), "--label".into(), a.label.clone(), "--jobs".into(), a.jobs.to_string()];
  if let Some(m) = a.memory {
    v.extend(["--memory".into(), m.to_string()]);
  }
  for (k, x) in [("--size", &a.size), ("--display", &a.display)] {
    if let Some(x) = x {
      v.extend([k.to_string(), x.clone()]);
    }
  }
  if json {
    v.push("--json".into());
  }
  v
}

fn plan_args(a: &Args) -> Vec<String> {
  let mut v: Vec<String> = vec!["plan".into(), "--label".into(), a.label.clone(), "--jobs".into(), a.jobs.to_string()];
  for (k, x) in [("--seconds", a.seconds.map(|s| s.to_string())), ("--memory", a.memory.map(|m| m.to_string())), ("--size", a.size.clone()), ("--display", a.display.clone()), ("--only", a.only.clone())] {
    if let Some(x) = x {
      v.extend([k.to_string(), x]);
    }
  }
  v
}

fn str_of(v: &Value, k: &str) -> String {
  v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

fn now_unix() -> u64 {
  SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `n` as 2^x, the way the harness says generations.
pub fn pow2(n: u64) -> String {
  if n == 0 {
    "0".into()
  } else {
    format!("2^{:.1}", (n as f64).log2())
  }
}

impl App {
  /// The runner: the checks, then the batch where they hold, asked of bench_ui.py off the
  /// interface's thread.
  pub fn new(args: Args, root: PathBuf) -> App {
    let app = App::idle(args, root);
    let (py, r, check, plan, t) = (app.args.python.clone(), app.root.clone(), check_args(&app.args, true), plan_args(&app.args), app.tx.clone());
    thread::spawn(move || {
      let checks = proc::capture(proc::python(&py, &r, &check))
        .and_then(|v| serde_json::from_value::<Vec<Check>>(v).map_err(|e| format!("check said something else: {e}")));
      let go = matches!(&checks, Ok(cs) if cs.iter().all(|c| c.ok || !c.required));
      let _ = t.send(Msg::Checked(checks));
      if go {
        let _ = t.send(Msg::Planned(proc::capture(proc::python(&py, &r, &plan))));
      }
    });
    app
  }

  /// A runner that has asked nothing yet (`new`'s start, and the tests').
  pub fn idle(args: Args, root: PathBuf) -> App {
    let (tx, rx) = mpsc::channel();
    App {
      args,
      root,
      phase: Phase::Checking,
      checks: Vec::new(),
      batch: None,
      cases: Vec::new(),
      jobs: Vec::new(),
      saved: Saved::default(),
      paused: false,
      quit: false,
      quit_armed: false,
      figure_only: false,
      notes: VecDeque::new(),
      recent: VecDeque::new(),
      zip: None,
      serial: 0,
      tx,
      rx,
      busy_since: None,
      last_look: Instant::now(),
    }
  }

  pub fn note(&mut self, warn: bool, text: impl Into<String>) {
    self.notes.push_front(Note { warn, text: text.into() });
    self.notes.truncate(NOTES);
  }

  pub fn failed_setup(&self) -> bool {
    matches!(self.phase, Phase::Blocked(_))
  }

  pub fn phase_text(&self) -> String {
    match &self.phase {
      Phase::Checking => "checking what the batch needs".into(),
      Phase::Planning => "opening the batch".into(),
      Phase::Blocked(why) => why.clone(),
      Phase::Running => "running".into(),
      Phase::Done => "complete".into(),
    }
  }

  // ---- the batch -----------------------------------------------------------------------------

  pub(crate) fn load_plan(&mut self, v: Value) {
    let s = &v["settings"];
    let b = Batch {
      dir: PathBuf::from(str_of(&v, "batch")),
      label: str_of(&v, "label"),
      seconds: s["seconds"].as_u64().unwrap_or(60) as u32,
      memory: s["memory"].as_u64().unwrap_or(0) as u32,
      size: str_of(s, "size"),
      display: s["display"].as_str().map(str::to_string),
      only: s["only"].as_str().map(str::to_string),
      created: str_of(&v, "created"),
    };
    self.saved = fs::read(b.dir.join("runner.json")).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
    self.saved.sessions += 1;
    let warm_done: Vec<&str> = v["warm_done"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let mut warm_of: BTreeMap<String, usize> = BTreeMap::new();
    for c in v["cases"].as_array().into_iter().flatten() {
      let i = self.cases.len();
      self.cases.push(Case {
        id: str_of(c, "id"),
        rule: str_of(c, "rule"),
        name: str_of(c, "name"),
        mark: serde_json::from_value(c["point"].clone()).ok(),
        ui_done: c["ui_done"].as_bool().unwrap_or(false),
        refused: c["refused"].as_str().map(str::to_string),
      });
      if let Some(why) = &self.cases[i].refused {
        let text = format!("{} not scheduled: the window does not open it: {why}  {}", self.cases[i].id, self.cases[i].file());
        self.recent.push_front(Entry { ok: false, text });
        continue;
      }
      // bgolly's runs not made yet, the rule's kernels before its first case, then the window
      let done: Vec<&str> = c["golly_done"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
      let mut deps = Vec::new();
      for algo in c["algos"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        if !done.contains(&algo) {
          deps.push(self.jobs.len());
          self.jobs.push(Job { kind: Kind::Golly, case: i, algo: Some(algo.into()), deps: Vec::new(), state: State::Pending, attempts: 0 });
        }
      }
      if self.cases[i].ui_done {
        continue;
      }
      let rule = self.cases[i].rule.clone();
      if !warm_done.contains(&rule.as_str()) && !warm_of.contains_key(&rule) {
        warm_of.insert(rule.clone(), self.jobs.len());
        self.jobs.push(Job { kind: Kind::Warm, case: i, algo: None, deps: deps.clone(), state: State::Pending, attempts: 0 });
      }
      deps.extend(warm_of.get(&rule));
      self.jobs.push(Job { kind: Kind::Ui, case: i, algo: None, deps, state: State::Pending, attempts: 0 });
    }
    // failures of jobs that are done after all (their files say so) are not failures any more
    let names: Vec<String> = self.jobs.iter().map(|j| j.name(&self.cases)).collect();
    self.saved.failed.retain(|name, _| names.contains(name));
    let zip = v["zip"].as_str().map(str::to_string);
    if self.jobs.is_empty() && zip.is_some() {
      self.zip = zip;
      self.phase = Phase::Done;
      self.note(false, format!("the batch is complete: {}", self.zip.as_deref().unwrap_or("")));
    } else {
      // the batch's end: after every other job has settled
      self.jobs.push(Job { kind: Kind::Finish, case: usize::MAX, algo: None, deps: Vec::new(), state: State::Pending, attempts: 0 });
      self.phase = Phase::Running;
      let (n, left) = (self.measurable(), self.cases.iter().filter(|c| !c.ui_done && c.refused.is_none()).count());
      let refused = self.cases.len() - n;
      let out = if refused > 0 { format!("; {refused} the window does not open, not scheduled") } else { String::new() };
      self.note(
        false,
        if self.saved.sessions > 1 {
          format!("the batch continues: {left} of {n} patterns left (session {}){out}", self.saved.sessions)
        } else {
          format!("a new batch: {n} patterns, {} runs{out}", self.jobs.len())
        },
      );
    }
    self.batch = Some(b);
    self.save();
  }

  fn save(&mut self) {
    let Some(b) = &self.batch else { return };
    if let Some(t) = self.busy_since.replace(Instant::now()) {
      self.saved.elapsed_s += t.elapsed().as_secs_f64();
    }
    if !self.jobs.iter().any(|j| matches!(j.state, State::Running(_))) {
      self.busy_since = None;
    }
    let path = b.dir.join("runner.json");
    let part = b.dir.join("runner.json.part");
    if let Ok(text) = serde_json::to_vec_pretty(&self.saved) {
      if fs::write(&part, text).is_ok() {
        let _ = fs::rename(&part, &path);
      }
    }
  }

  // ---- what the interface shows --------------------------------------------------------------

  /// The patterns to measure: those the window opens.
  pub fn measurable(&self) -> usize {
    self.cases.iter().filter(|c| c.refused.is_none()).count()
  }

  pub fn settled(&self) -> usize {
    self.jobs.iter().filter(|j| j.settled()).count()
  }

  pub fn running(&self) -> impl Iterator<Item = &Job> {
    self.jobs.iter().filter(|j| matches!(j.state, State::Running(_)))
  }

  /// Seconds a job of this kind takes: the mean of those timed, else the prior.
  pub fn expect(&self, k: Kind) -> f64 {
    match self.saved.durations.get(k.name()) {
      Some(&(n, total)) if n > 0 => total / f64::from(n),
      _ => k.prior(self.batch.as_ref().map_or(60, |b| b.seconds)),
    }
  }

  /// Seconds until the batch ends: bgolly's runs shared among their slots, then every run that
  /// has the machine to itself, one after another.
  pub fn left(&self) -> f64 {
    let (mut side, mut alone) = (0.0, 0.0);
    for j in &self.jobs {
      let e = self.expect(j.kind);
      let rest = match &j.state {
        State::Pending => e,
        State::Running(r) => (e - r.started.elapsed().as_secs_f64()).max(1.0),
        _ => 0.0,
      };
      if j.kind.alone() {
        alone += rest;
      } else {
        side += rest;
      }
    }
    side / self.args.jobs as f64 + alone
  }

  /// Seconds the batch has run, over every session.
  pub fn elapsed(&self) -> f64 {
    self.saved.elapsed_s + self.busy_since.map_or(0.0, |t| t.elapsed().as_secs_f64())
  }

  /// The jobs that will start next, in the order `schedule` will start them (as though each ended
  /// as it started: bgolly's runs side by side come in the same order).
  pub fn next(&self, n: usize) -> Vec<&Job> {
    let len = self.jobs.len();
    let mut gone: Vec<bool> = self.jobs.iter().map(|j| !matches!(j.state, State::Pending)).collect();
    let mut out = Vec::new();
    while out.len() < n {
      let ready = |i: usize, gone: &[bool]| {
        let j = &self.jobs[i];
        !gone[i] && if j.kind == Kind::Finish { (0..len).all(|k| k == i || gone[k]) } else { j.deps.iter().all(|&d| gone[d]) }
      };
      let pick = (0..len).find(|&i| self.jobs[i].kind.alone() && ready(i, &gone)).or_else(|| (0..len).find(|&i| ready(i, &gone)));
      let Some(i) = pick else { break };
      gone[i] = true;
      out.push(&self.jobs[i]);
    }
    out
  }

  /// The batch's folder from the repository's root.
  pub fn batch_path(&self) -> String {
    self.batch.as_ref().map_or(String::new(), |b| b.dir.strip_prefix(&self.root).unwrap_or(&b.dir).display().to_string())
  }

  // ---- the loop -----------------------------------------------------------------------------

  pub fn key(&mut self, k: KeyEvent) {
    let quit = matches!(k.code, KeyCode::Char('q') | KeyCode::Esc) || (k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL));
    if !quit {
      self.quit_armed = false;
    }
    match k.code {
      _ if quit => {
        if self.running().next().is_some() && !self.quit_armed {
          self.quit_armed = true;
          self.note(true, "runs are in progress: q again stops them and quits; they are made again at the next start");
        } else {
          self.stop_all();
          self.quit = true;
        }
      }
      KeyCode::Char('p') | KeyCode::Char(' ') if matches!(self.phase, Phase::Running) => {
        self.paused = !self.paused;
        let n = self.running().count();
        let text = match (self.paused, n) {
          (true, 0) => "paused".to_string(),
          (true, n) => format!("pausing: {n} run(s) in progress end first (s stops them now)"),
          (false, _) => "resumed".to_string(),
        };
        self.note(false, text);
      }
      KeyCode::Char('s') if matches!(self.phase, Phase::Running) => {
        let n = self.stop_runs();
        self.paused = true;
        self.note(false, format!("stopped {n} run(s), to be made again; paused (p resumes)"));
      }
      KeyCode::Char('f') => self.figure_only = !self.figure_only,
      _ => {}
    }
  }

  /// Stops the runs in progress, which are made again later; how many.
  fn stop_runs(&mut self) -> usize {
    let children: Vec<&mut Child> = self
      .jobs
      .iter_mut()
      .filter_map(|j| match &mut j.state {
        State::Running(r) => Some(&mut r.child),
        _ => None,
      })
      .collect();
    let n = children.len();
    proc::end(children);
    for j in &mut self.jobs {
      if matches!(j.state, State::Running(_)) {
        j.state = State::Pending;
      }
    }
    self.save();
    n
  }

  /// Ends every process the runner started, keeping what is done.
  pub fn stop_all(&mut self) {
    self.stop_runs();
  }

  pub fn tick(&mut self) {
    while let Ok(m) = self.rx.try_recv() {
      self.take(m);
    }
    self.reap();
    self.look();
    self.schedule();
  }

  fn take(&mut self, m: Msg) {
    match m {
      Msg::Checked(Ok(cs)) => {
        let missing: Vec<String> = cs.iter().filter(|c| c.required && !c.ok).map(|c| c.name.clone()).collect();
        for c in cs.iter().filter(|c| !c.ok && !c.required) {
          self.note(true, format!("{}: {}", c.name, c.detail));
        }
        self.checks = cs;
        self.phase = if missing.is_empty() {
          Phase::Planning
        } else {
          Phase::Blocked(format!("the batch cannot begin without: {}", missing.join(", ")))
        };
      }
      Msg::Checked(Err(e)) => self.phase = Phase::Blocked(format!("the checks did not run: {e}")),
      Msg::Planned(Ok(v)) => self.load_plan(v),
      Msg::Planned(Err(e)) => self.phase = Phase::Blocked(format!("the batch could not be opened: {e}")),
      Msg::Line { job, serial, text } => {
        let waits = text.contains("THE BATCH WAITS");
        if let Some(State::Running(r)) = self.jobs.get_mut(job).map(|j| &mut j.state) {
          if r.serial == serial {
            match proc::result_of(&text) {
              Some(v) => r.result = Some(v),
              None if !text.trim().is_empty() => r.last = text.clone(),
              None => {}
            }
          }
        }
        if waits {
          self.note(true, text);
        }
      }
      Msg::Eof { job, serial } => {
        if let Some(State::Running(r)) = self.jobs.get_mut(job).map(|j| &mut j.state) {
          if r.serial == serial {
            r.eofs += 1;
          }
        }
      }
    }
  }

  /// Settles the jobs that ended (their process gone and both its streams read to their end).
  fn reap(&mut self) {
    for i in 0..self.jobs.len() {
      let ended = match &mut self.jobs[i].state {
        State::Running(r) => {
          if r.exit.is_none() {
            r.exit = r.child.try_wait().ok().flatten();
          }
          r.exit.is_some() && r.eofs >= 2
        }
        _ => false,
      };
      if ended {
        self.settle(i);
      }
    }
  }

  fn settle(&mut self, i: usize) {
    let State::Running(run) = std::mem::replace(&mut self.jobs[i].state, State::Pending) else { return };
    let secs = run.started.elapsed().as_secs_f64();
    let (kind, name) = (self.jobs[i].kind, self.jobs[i].name(&self.cases));
    let status = run.exit.expect("ended");
    match run.result {
      Some(res) if status.success() => {
        self.jobs[i].state = State::Done;
        let d = self.saved.durations.entry(kind.name().into()).or_default();
        d.0 += 1;
        d.1 += secs;
        self.saved.failed.remove(&name);
        self.done(i, &res);
      }
      _ => {
        let job = &mut self.jobs[i];
        job.attempts += 1;
        let why = format!("{status}: {}", if run.last.is_empty() { "it said nothing" } else { &run.last });
        if job.attempts >= TRIES {
          job.state = State::Failed;
          self.saved.failed.insert(name.clone(), why.clone());
          self.recent.push_front(Entry { ok: false, text: format!("{name} failed {TRIES} times: {why}") });
          self.note(true, format!("{name} failed {TRIES} times and is left for this session (jobs/{name}.log): {why}"));
          if kind == Kind::Finish {
            self.paused = true;
          }
        } else {
          let n = job.attempts;
          self.note(true, format!("{name} failed (try {n} of {TRIES}), to be made again: {why}"));
        }
      }
    }
    self.save();
  }

  /// A job that ended well: its result into the case, the list and the figure.
  fn done(&mut self, i: usize, res: &Value) {
    let (kind, case, algo) = (self.jobs[i].kind, self.jobs[i].case, self.jobs[i].algo.clone().unwrap_or_default());
    let status = str_of(res, "status");
    let ok = status == "ok";
    let entry = match kind {
      Kind::Golly => {
        let c = &self.cases[case];
        let g = res["generations"].as_u64().unwrap_or(0);
        format!("bgolly {} {algo}: {status}, {} in {:.1} s  {}", c.id, pow2(g), res["seconds"].as_f64().unwrap_or(0.0), c.file())
      }
      Kind::Warm => {
        let c = &self.cases[case];
        format!("kernels of {}: {}", c.rule, str_of(res, "state"))
      }
      Kind::Ui => {
        let c = &mut self.cases[case];
        c.ui_done = true;
        c.mark = serde_json::from_value(res["point"].clone()).ok();
        let g = res["generations"].as_u64().unwrap_or(0);
        let ratio = str_of(res, "ratio");
        let ratio = if ratio.is_empty() { "-".to_string() } else { format!("x{ratio}") };
        format!("{} {status}: {} in {:.1} s, {} fps, against bgolly {ratio}  {}", c.id, pow2(g), res["seconds"].as_f64().unwrap_or(0.0), str_of(res, "fps"), c.file())
      }
      Kind::Finish => {
        self.zip = res["zip"].as_str().map(str::to_string);
        self.phase = Phase::Done;
        let mb = res["bytes"].as_f64().unwrap_or(0.0) / 1048576.0;
        let zip = self.zip.clone().unwrap_or_default();
        self.note(false, format!("complete: {zip} ({mb:.1} MB)"));
        if res["figure"].is_null() {
          self.note(true, "the batch's figure could not be laid out: figure.err in the batch says why (the ZIP holds it)");
        }
        format!("packed {zip}")
      }
    };
    let good = ok || kind == Kind::Warm || kind == Kind::Finish;
    self.recent.push_front(Entry { ok: good, text: entry });
    self.recent.truncate(RECENT);
  }

  /// Whether job `i` may start: pending, and what it waits for settled (the batch's end: everything).
  fn ready(&self, i: usize) -> bool {
    let j = &self.jobs[i];
    matches!(j.state, State::Pending)
      && if j.kind == Kind::Finish {
        self.jobs.iter().enumerate().all(|(k, o)| k == i || o.settled())
      } else {
        j.deps.iter().all(|&d| self.jobs[d].settled())
      }
  }

  /// Starts what may start: a run that has the machine to itself once nothing else runs (and
  /// nothing else starts while it waits for that); otherwise bgolly's runs, up to `--jobs`.
  fn schedule(&mut self) {
    if !matches!(self.phase, Phase::Running) || self.paused {
      return;
    }
    let running: Vec<usize> = (0..self.jobs.len()).filter(|&i| matches!(self.jobs[i].state, State::Running(_))).collect();
    if running.iter().any(|&i| self.jobs[i].kind.alone()) {
      return;
    }
    if let Some(i) = (0..self.jobs.len()).find(|&i| self.jobs[i].kind.alone() && self.ready(i)) {
      if running.is_empty() {
        self.start(i);
      }
      return;
    }
    let mut free = self.args.jobs.saturating_sub(running.len());
    for i in 0..self.jobs.len() {
      if free == 0 {
        break;
      }
      if self.jobs[i].kind == Kind::Golly && self.ready(i) {
        self.start(i);
        free -= 1;
      }
    }
  }

  fn start(&mut self, i: usize) {
    let Some(b) = &self.batch else { return };
    let dir = b.dir.to_string_lossy().to_string();
    let job = &self.jobs[i];
    let name = job.name(&self.cases);
    let mut args: Vec<String> = match job.kind {
      Kind::Finish => vec!["finish".into()],
      k => vec!["job".into(), k.name().into(), "--lifeline".into()],
    };
    args.extend(["--batch".into(), dir]);
    if job.kind != Kind::Finish {
      args.extend(["--case".into(), self.cases[job.case].id.clone()]);
    }
    if let Some(a) = &job.algo {
      args.extend(["--algo".into(), a.clone()]);
    }
    let log = b.dir.join("jobs").join(format!("{name}.log"));
    let _ = fs::create_dir_all(b.dir.join("jobs"));
    let head = format!("=== {name}, try {} of {TRIES}, unix time {}\n", job.attempts + 1, now_unix());
    let _ = fs::OpenOptions::new().create(true).append(true).open(&log).and_then(|mut f| std::io::Write::write_all(&mut f, head.as_bytes()));
    self.serial += 1;
    match proc::spawn(proc::python(&self.args.python, &self.root, &args), i, self.serial, &log, &self.tx) {
      Ok(child) => {
        self.busy_since.get_or_insert_with(Instant::now);
        self.jobs[i].state = State::Running(Box::new(Run {
          child,
          serial: self.serial,
          started: Instant::now(),
          last: String::new(),
          live: String::new(),
          result: None,
          eofs: 0,
          exit: None,
        }));
      }
      Err(e) => {
        self.jobs[i].state = State::Failed;
        self.saved.failed.insert(name.clone(), format!("cannot start {}: {e}", self.args.python));
        self.note(true, format!("{name} cannot start {}: {e}", self.args.python));
      }
    }
  }

  /// Once a second, what the window's log says of the run in progress: its seconds and generation.
  fn look(&mut self) {
    if self.last_look.elapsed() < Duration::from_secs(1) {
      return;
    }
    self.last_look = Instant::now();
    let Some(b) = &self.batch else { return };
    for j in &mut self.jobs {
      if let (State::Running(r), Kind::Ui) = (&mut j.state, j.kind) {
        r.live = live(&b.dir.join("cases").join(format!("{}.err", self.cases[j.case].id))).unwrap_or_default();
      }
    }
  }
}

/// The window's latest second (its `bench-second` line): "34 s, 2^41.2".
fn live(err: &Path) -> Option<String> {
  let mut f = fs::File::open(err).ok()?;
  let len = f.metadata().ok()?.len();
  f.seek(SeekFrom::Start(len.saturating_sub(16384))).ok()?;
  let mut buf = Vec::new();
  f.read_to_end(&mut buf).ok()?;
  let text = String::from_utf8_lossy(&buf);
  let mut started = false;
  for line in text.lines().rev() {
    let f: Vec<&str> = line.split('\t').collect();
    match f[0] {
      "ghl-ui: bench-second" if f.len() > 2 => {
        let t: f64 = f[1].parse().ok()?;
        let g: u64 = f[2].parse().ok()?;
        return Some(format!("{t:.0} s, {}", pow2(g)));
      }
      "ghl-ui: bench-start" => started = true,
      _ => {}
    }
  }
  Some(if started { "playing".into() } else { "opening the window".into() })
}
