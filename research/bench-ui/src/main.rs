//! bench-ui's runner: the batch of `research/tools/bench_ui.py` (every pattern GHL supports, played
//! in GHL-UI and in Golly's bgolly for the same time) as jobs, under a terminal interface that
//! pauses and resumes them, continues a batch after an interruption, says the time left and draws
//! the figure as it fills. README.md says how to use it and how it works.

mod app;
mod figure;
mod proc;
mod view;

use std::{
  path::{Path, PathBuf},
  process::ExitCode,
  time::Duration,
};

use ratatui::crossterm::event::{self, Event, KeyEventKind};

const USAGE: &str = "\
bench-ui: GHL-UI against bgolly, every pattern GHL supports, as one batch (research/bench-ui/README.md)

usage, from the repository's root:  cargo bench-ui [LABEL] [options]

  LABEL           the batch's name (default: run). Where a batch of that name exists, on any day,
                  it continues where it was left; otherwise a new one begins.
  --seconds S     each run's time                     (default 60)        a new batch's settings;
  --memory MB     each program's memory budget        (default 8192)      a batch keeps those it
  --size WxH      the window's size                   (default 1920x1080) was made with
  --display D     the display every window runs on, wholly: primary (the default), a number
                  as --check lists the displays, or a name such as \\\\.\\DISPLAY2. A batch keeps
                  the one it was made with, by name
  --only RE       only the cases whose id, rule or pattern matches RE (a new batch's too)
  --jobs N        runs of bgolly at a time            (default 2)
  --check         check what a batch needs, print it, and exit (1 where something required is missing)
  --python EXE    the Python that runs bench_ui.py    (default: $PYTHON, else python, or python3
                  outside Windows)

keys: p pause or resume   s stop now (what runs is made again later)   f the figure alone   q quit
";

pub struct Args {
  pub label: String,
  pub seconds: Option<u32>,
  pub memory: Option<u32>,
  pub size: Option<String>,
  pub display: Option<String>,
  pub only: Option<String>,
  pub jobs: usize,
  pub check: bool,
  pub python: String,
}

fn value(it: &mut impl Iterator<Item = String>, name: &str) -> Result<String, String> {
  it.next().ok_or_else(|| format!("{name} needs a value"))
}

fn number<T: std::str::FromStr>(it: &mut impl Iterator<Item = String>, name: &str) -> Result<T, String> {
  let v = value(it, name)?;
  v.parse().map_err(|_| format!("{name} takes a whole number, not {v:?}"))
}

/// The command line; `None` for `--help`.
fn parse() -> Result<Option<Args>, String> {
  let mut a = Args {
    label: "run".into(),
    seconds: None,
    memory: None,
    size: None,
    display: None,
    only: None,
    jobs: 2,
    check: false,
    python: std::env::var("PYTHON").unwrap_or_else(|_| if cfg!(windows) { "python" } else { "python3" }.into()),
  };
  let mut label = None;
  let mut it = std::env::args().skip(1);
  while let Some(s) = it.next() {
    match s.as_str() {
      "-h" | "--help" => return Ok(None),
      "--seconds" => a.seconds = Some(number(&mut it, "--seconds")?),
      "--memory" => a.memory = Some(number(&mut it, "--memory")?),
      "--jobs" => a.jobs = number::<usize>(&mut it, "--jobs")?.max(1),
      "--size" => {
        let v = value(&mut it, "--size")?;
        let ok = v.split_once('x').is_some_and(|(w, h)| w.parse::<u32>().is_ok() && h.parse::<u32>().is_ok());
        if !ok {
          return Err(format!("--size takes WIDTHxHEIGHT, as 1920x1080, not {v:?}"));
        }
        a.size = Some(v);
      }
      "--only" => a.only = Some(value(&mut it, "--only")?),
      "--display" => a.display = Some(value(&mut it, "--display")?),
      "--python" => a.python = value(&mut it, "--python")?,
      "--check" => a.check = true,
      _ if s.starts_with('-') => return Err(format!("no option {s}")),
      _ if label.is_none() => label = Some(s),
      _ => return Err(format!("one label only, not also {s:?}")),
    }
  }
  if let Some(l) = label {
    // a folder's name under research/logs/DAY/bench-ui
    if l.is_empty() || !l.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
      return Err(format!("a label is letters, digits, '.', '_' and '-': not {l:?}"));
    }
    a.label = l;
  }
  Ok(Some(a))
}

/// The repository's root: this crate is research/bench-ui in it.
fn root() -> Result<PathBuf, String> {
  let r = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).map(Path::to_path_buf).unwrap_or_default();
  if r.join("research").join("tools").join("bench_ui.py").exists() {
    Ok(r)
  } else {
    Err(format!("no research/tools/bench_ui.py under {}: the runner is built from the repository it runs", r.display()))
  }
}

fn main() -> ExitCode {
  let args = match parse() {
    Ok(Some(a)) => a,
    Ok(None) => {
      print!("{USAGE}");
      return ExitCode::SUCCESS;
    }
    Err(e) => {
      eprintln!("bench-ui: {e}\n\n{USAGE}");
      return ExitCode::from(2);
    }
  };
  let root = match root() {
    Ok(r) => r,
    Err(e) => {
      eprintln!("bench-ui: {e}");
      return ExitCode::from(2);
    }
  };
  if args.check {
    // the checks as bench_ui.py prints them, its exit code this one's
    let mut cmd = proc::python(&args.python, &root, &app::check_args(&args, false));
    return match cmd.status() {
      Ok(s) if s.success() => ExitCode::SUCCESS,
      Ok(_) => ExitCode::from(1),
      Err(e) => {
        eprintln!("bench-ui: cannot run {}: {e}", args.python);
        ExitCode::from(2)
      }
    };
  }
  let mut app = app::App::new(args, root);
  let mut terminal = ratatui::init();
  let outcome = run(&mut terminal, &mut app);
  ratatui::restore();
  if let Err(e) = outcome {
    app.stop_all();
    eprintln!("bench-ui: the terminal failed: {e}");
    return ExitCode::from(1);
  }
  // what is left on the screen after the interface
  match (&app.batch, &app.zip) {
    (Some(b), Some(z)) => println!("bench-ui '{}': complete; {} ({})", b.label, z, b.dir.display()),
    (Some(b), None) => println!(
      "bench-ui '{}': {} of {} runs done; `cargo bench-ui {}` continues it ({})",
      b.label,
      app.settled(),
      app.jobs.len(),
      b.label,
      b.dir.display()
    ),
    (None, _) => println!("bench-ui: {}", app.phase_text()),
  }
  if app.failed_setup() {
    ExitCode::from(1)
  } else {
    ExitCode::SUCCESS
  }
}

/// The interface's loop: draw, take a key, take what the jobs said, reap them, start the next.
fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut app::App) -> std::io::Result<()> {
  while !app.quit {
    terminal.draw(|f| view::draw(f, app))?;
    if event::poll(Duration::from_millis(250))? {
      if let Event::Key(k) = event::read()? {
        if k.kind == KeyEventKind::Press {
          app.key(k);
        }
      }
    }
    app.tick();
  }
  Ok(())
}
