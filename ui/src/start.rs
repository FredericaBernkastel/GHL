//! The command line (ui/spec.html, Starting it; `own.start`): read whole, or refused in a sentence before anything of the program is there.
//! What is said on it is of one run: none of it is kept.

use std::{
  path::{Path, PathBuf},
  time::Duration,
};

use crate::{
  app::{saver::By, AppConfig, Asked, Refusal},
  files,
  keep::{self, Keeper, Places},
  patterns::{self, Kind},
  settings::{Entry, Fps, FrameCap, Settings},
};

/// The command line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Args {
  /// the pattern to open, in place of the last run's
  pub open: Option<PathBuf>,
  /// `--rule RULE`: the rule it runs under in place of the one its file names: a name, or a rule's file
  pub rule: Option<String>,
  /// `--speed 64/s`, `2^12/frame`, `max`; `--play`: it plays from the first frame
  pub speed: Option<Asked>,
  pub play: bool,
  pub fullscreen: bool,
  /// `--clean`: nothing but the universe
  pub clean: bool,
  /// `--hdr on|off`, in place of the setting's
  pub hdr: Option<bool>,
  /// `--settings FILE`: this file of settings in place of the person's own, with what the machine remembers beside it
  pub settings: Option<PathBuf>,
  /// `--help`: what there is to say on the command line, and leave
  pub help: bool,
  pub size: Option<(u32, u32)>,
  /// `--display NAME`: the display the window is put on, by its name as `--displays` lists it, by its place in that list from 1, or
  /// `primary`. A window of `--size` lies wholly on one display, this one or else the primary one
  pub display: Option<String>,
  /// `--displays`: list the displays, a line each, and leave
  pub list_displays: bool,
  /// `--opens FILE...`: whether each file opens as the window would open it, a line each, and
  /// leave (every argument after it is a file)
  pub opens: Vec<PathBuf>,
  pub measure: Option<f64>,
  /// the timing run's longest warm-up, in seconds, in place of the program's own
  /// (`--settle-at-most`): for a universe that does not reach generation 2^31 in a minute
  pub settle_at_most: Option<f64>,
  /// the timing run's zoom plan (`--zoom-plan 0:0,10:1,20:0`): at each step's seconds into the
  /// measured stretch, the scale of `2^k` cells a pixel (`k` below 0: `2^-k` pixels a cell); a
  /// run with a plan also writes a line a second
  pub zoom_plan: Vec<(f64, i32)>,
  /// `--bench SECONDS`: a timing run without a warm-up, its seconds counted from the moment of
  /// play, which is the first frame presented half a second after the window's first one
  /// (`BENCH_LEAD`), for research/tools/bench_ui.py: a line
  /// a second to standard error (the generation
  /// shown, the frames, their latest (`Shared::late`) and the longest still, who holds the
  /// universe, the scale, the background's line and the ms waited with nothing new to draw), one
  /// a second of the session's and the engines' figures, and one for every power of two the
  /// generations run reach. Its window shows the readout alone: every other panel closed, and the
  /// visuals with them
  pub bench: bool,
  pub log: Option<PathBuf>,
  /// destroy the device this many seconds in, as a driver reset would (`frame.lost`)
  pub lose_after: Option<f64>,
  /// the frame's thread panics (`panic`) or stops drawing for good (`stall`) this many seconds
  /// in, as the test of `frame.stopped` makes it: `--frames-fault KIND SECONDS`
  pub frames_fault: Option<(FramesFault, f64)>,
  /// the drawer undocked into a window of its own from the start
  pub undock: bool,
  /// `--rest SECONDS`: the window left alone, and how many frames it presents in that time (`frame.rest`), after what
  /// `--hand STEPS` does in it first: actions by their names, with a value after `=`, keys typed after a colon, and numbers,
  /// the seconds to wait between them (`--hand "run.play 2 run.play :f1 :^s"`: a key after `^` has Ctrl held). With the settings as shipped, and a person's left as they are
  pub rest: Option<f64>,
  pub hand: Vec<Step>,
  /// `--overlays LETTERS`: a timing run with these overlays on, by their second keys (b t e n g h
  /// d), so that a run measures what they cost
  pub overlays: String,
  /// `--panels NAMES`: a timing run with these panels open as well (frames, engines, probe, log,
  /// console), or `none`: every panel but the readout closed
  pub panels: String,
  /// the timing run at one cell a pixel
  pub one: bool,
  /// the timing run on a soup of Life: `N` cells a side, or `WxH`
  pub soup: Option<String>,
  /// the engines' memory limit, in MB, in place of the library's default
  pub memory: Option<u64>,
  /// the host's recursion alone, in place of the engine the library chooses
  pub recursion: bool,
  /// zoomed-out frames cut on the host as before, not reduced on the device
  /// (`--blocks-on-host`): the comparison for the timing runs of `scale.device`
  pub blocks_on_host: bool,
  /// a timing run with one processor left for drawing (`--leave-one`): the setting of that name,
  /// which a timing run otherwise has as shipped, off
  pub leave_one: bool,
  /// a timing run with at most so many frames a second (`--frames N`, `view.cap`), fewer than the display shows or more, in
  /// place of one a refresh
  pub frames: FrameCap,
  /// a timing run in which the settings' page of the frames measures what each rate costs, as a person asks it to: each cost a
  /// line on standard error, and the run over with them (`--rates`, `view.cap-cost`)
  pub rates: bool,
  /// the frames' thread at the highest priority alone (`--frames-highest`), not in the
  /// multimedia class scheduler's task "Games" as well: the comparison for its timing runs
  /// (`--frames-mmcss` asks for the default)
  pub frames_highest: bool,
  /// the frames' thread's priority within MMCSS's task, where not the task's own
  /// (`--frames-mmcss-priority low|normal|high|critical`, `AvSetMmThreadPriority`)
  pub frames_mmcss_priority: Option<&'static str>,
  /// the timing run at 2^k generations a frame, in place of as fast as the frames allow
  pub stride: Option<u32>,
  /// the screensaver from the start (`--saver`), or as Windows starts one (`/s`; [`Args::saver_by`])
  pub saver: bool,
  pub os_saver: bool,
  /// Windows asks for the screensaver's settings (`/c`, or the screensaver's file opened with nothing after it), over the window of its own
  /// settings where it names that (`/c:HWND`)
  pub configure: bool,
  pub over: Option<isize>,
  /// Windows asks for the screensaver in its settings' little window (`/p HWND`)
  pub preview: Option<isize>,
  /// a timing run without HDR output, or without the instruments' glow
  pub no_hdr: bool,
  pub no_glow: bool,
  /// a timing run without the chrome's halo, the kit's ground (black instead) or the lattice
  /// between cells (`--no-halo`, `--no-ground`, `--no-grid`): what each costs, against the run
  /// with it
  pub no_halo: bool,
  pub no_ground: bool,
  pub no_grid: bool,
  /// a timing run's playlist with every entry this many minutes, and where a picture of each
  /// entry is put
  pub minutes: Option<u32>,
  pub shots: Option<PathBuf>,
}

/// How long a start waits for its pattern to be read before the window opens over an empty universe, and says how far the reading is.
const READS_FOR: Duration = Duration::from_secs(1);

/// The frames a second of the screensaver in the little window of Windows' settings: no more than any display shows, for it is a picture among a
/// page's fields.
const PREVIEW_FRAMES: u32 = 60;

/// The names of the priorities in MMCSS's task ([`Args::frames_mmcss_priority`]).
pub const MMCSS: [&str; 4] = ["low", "normal", "high", "critical"];

/// How the frame's thread fails when a test asks it to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FramesFault {
  /// it panics
  Panic,
  /// it stops drawing and never returns
  Stall,
}

/// What a person's hand does in the window (`--hand`).
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
  Wait(f64),
  Do(String, Option<String>),
  Keys(String),
}

impl Step {
  fn of(s: &str) -> Step {
    if let Some(k) = s.strip_prefix(':') {
      return Step::Keys(k.into());
    }
    match (s.parse(), s.split_once('=')) {
      (Ok(t), _) => Step::Wait(t),
      (_, Some((a, v))) => Step::Do(a.into(), Some(v.into())),
      _ => Step::Do(s.into(), None),
    }
  }
}

/// A zoom plan from its text, `SECONDS:K` steps with commas between, in the order of their seconds.
fn zoom_plan(text: &str) -> Option<Vec<(f64, i32)>> {
  let mut plan = Vec::new();
  for step in text.split(',').map(str::trim).filter(|s| !s.is_empty()) {
    let (t, k) = step.split_once(':')?;
    let t: f64 = t.trim().parse().ok().filter(|t: &f64| *t >= 0.0)?;
    let k: i32 = k.trim().parse().ok().filter(|k: &i32| (-6..=62).contains(k))?;
    plan.push((t, k));
  }
  plan.sort_by(|a, b| a.0.total_cmp(&b.0));
  (!plan.is_empty()).then_some(plan)
}

/// The value after a flag, as `read` has it; or what the flag takes, and what it was given.
fn value<T>(flag: &str, takes: &str, word: Option<&String>, read: impl Fn(&str) -> Option<T>) -> Result<T, String> {
  let Some(t) = word else { return Err(format!("{flag} takes {takes}, and was given nothing")) };
  read(t).ok_or_else(|| format!("{flag} takes {takes}, and was given \"{t}\""))
}

/// A path as the whole of it: the next run may be started from another folder.
fn whole(t: &str) -> PathBuf {
  std::path::absolute(t).unwrap_or_else(|_| PathBuf::from(t))
}

/// A refusal, for a program that does not start.
pub fn unstarted(r: &Refusal) -> String {
  format!("{}: {}", r.asked(), r.stopped())
}

/// What there is to say on the command line, a line each.
pub const HELP: &str = "\
ghl-ui [PATTERN]       opens the pattern (.rle, .mc, gzipped or not) in place of the last one
  --rule RULE          runs it under this rule in place of its own: a name, B3/S23, or a rule's file
  --speed SPEED        64/s, 2^12/frame or max
  --play               plays from the first frame
  --fullscreen         fullscreen
  --clean              nothing but the universe
  --display N          the window on this display: its number or name in --displays, or primary
  --hdr on|off         HDR output, in place of the setting's
  --saver              the screensaver
  --settings FILE      reads and keeps the settings in this file
  --displays           lists the displays
  --help               this
Windows starts it as a screensaver with /s, /p HWND or /c. What is said here is of this run alone; the universe left open, its rule and
its speed come back at the next start.";

impl Args {
  /// The words after the program's own name, which is that of its file; or what is wrong with them, a sentence without its full stop.
  pub fn parse(program: &Path, words: &[String]) -> Result<Args, String> {
    let mut a = Args {
      // (what Windows does with a screensaver somebody opens: it has nothing to say to it)
      configure: words.is_empty() && program.extension().is_some_and(|e| e.eq_ignore_ascii_case("scr")),
      ..Args::default()
    };
    let secs = |t: &str| t.parse().ok().filter(|t: &f64| *t >= 0.0 && t.is_finite());
    let some = |t: &str| Some(t.to_string());
    let mut it = words.iter();
    while let Some(w) = it.next() {
      let f = w.as_str();
      match f {
        "--rule" => a.rule = Some(value(f, "a rule's name or its file", it.next(), some)?),
        "--speed" => {
          let t = value(f, "64/s, 2^12/frame or max", it.next(), some)?;
          let read = Asked::exactly(&t).map_err(|why| format!("--speed takes 64/s, 2^12/frame or max, and was given \"{t}\": {why}"))?;
          a.speed = Some(value(f, "64/s, 2^12/frame or max", Some(&t), |_| read)?);
        }
        "--play" => a.play = true,
        "--fullscreen" => a.fullscreen = true,
        "--clean" => a.clean = true,
        "--hdr" => a.hdr = Some(value(f, "on or off", it.next(), |t| [("on", true), ("off", false)].iter().find(|o| o.0.eq_ignore_ascii_case(t)).map(|o| o.1))?),
        "--settings" => {
          let file = value(f, "a file", it.next(), |t| Some(whole(t)))?;
          match file.parent() {
            _ if files::is_dir(&file) => return Err(format!("--settings takes a file, and {} is a folder", file.display())),
            Some(d) if !files::is_dir(d) => return Err(format!("--settings takes a file, and there is no folder {}", d.display())),
            _ => a.settings = Some(file),
          }
        }
        "--help" | "-h" | "/?" => a.help = true,
        "--display" => a.display = Some(value(f, "a display's number or name, or primary", it.next(), some)?),
        "--displays" => a.list_displays = true,
        "--opens" => a.opens = it.by_ref().map(PathBuf::from).collect(),
        "--size" => a.size = Some(value(f, "a width and a height in pixels, 1920x1080", it.next(), |t| t.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))?),
        "--measure" => a.measure = Some(value(f, "seconds", it.next(), secs)?),
        "--zoom-plan" => {
          let takes = "steps of SECONDS:K with commas between, K the log2 of the cells a pixel (below 0, of the pixels a cell), 0:0,10:1,20:0";
          a.zoom_plan = value(f, takes, it.next(), zoom_plan)?;
        }
        "--bench" => (a.measure, a.settle_at_most, a.bench) = (Some(value(f, "seconds", it.next(), secs)?), Some(0.0), true),
        "--settle-at-most" => a.settle_at_most = Some(value(f, "seconds", it.next(), secs)?),
        "--log" => a.log = Some(value(f, "a file", it.next(), |t| Some(PathBuf::from(t)))?),
        "--undock" => a.undock = true,
        "--rest" => a.rest = Some(value(f, "seconds", it.next(), secs)?),
        "--hand" => a.hand = value(f, "steps", it.next(), |t| Some(t.split_whitespace().map(Step::of).collect()))?,
        "--overlays" => a.overlays = value(f, "the overlays' letters", it.next(), some)?,
        "--panels" => a.panels = value(f, "the panels' names, or none", it.next(), some)?,
        "--one" => a.one = true,
        "--soup" => a.soup = Some(value(f, "a side in cells, or WxH", it.next(), some)?),
        "--memory" => a.memory = Some(value(f, "a number of MB", it.next(), |t| t.parse().ok())?),
        "--recursion" => a.recursion = true,
        "--leave-one" => a.leave_one = true,
        "--frames" => {
          let takes = format!("how many frames a second a run is drawn with at most, {} to {}", Fps::LEAST.get(), Fps::MOST.get());
          let within = |n: &u32| (Fps::LEAST.get()..=Fps::MOST.get()).contains(n);
          a.frames = FrameCap::At(Fps::new(value(f, &takes, it.next(), |t| t.parse().ok().filter(within))?));
        }
        "--blocks-on-host" => a.blocks_on_host = true,
        "--rates" => a.rates = true,
        "--frames-highest" => a.frames_highest = true,
        "--frames-mmcss" => a.frames_highest = false,
        "--frames-mmcss-priority" => {
          a.frames_mmcss_priority = Some(value(f, "low, normal, high or critical", it.next(), |t| MMCSS.into_iter().find(|n| *n == t))?);
        }
        "--stride" => a.stride = Some(value(f, "the log2 of the generations a frame, 0 to 62", it.next(), |t| t.parse().ok().filter(|k| *k <= 62))?),
        "--lose-after" => a.lose_after = Some(value(f, "seconds", it.next(), secs)?),
        "--frames-fault" => {
          let kind = value(f, "panic or stall, and seconds", it.next(), |t| [("panic", FramesFault::Panic), ("stall", FramesFault::Stall)].iter().find(|o| o.0 == t).map(|o| o.1))?;
          a.frames_fault = Some((kind, value(f, "panic or stall, and seconds", it.next(), secs)?));
        }
        "--saver" => a.saver = true,
        "--no-hdr" => a.no_hdr = true,
        "--no-glow" => a.no_glow = true,
        "--no-halo" => a.no_halo = true,
        "--no-ground" => a.no_ground = true,
        "--no-grid" => a.no_grid = true,
        "--minutes" => a.minutes = Some(value(f, "minutes, 1 to 240", it.next(), |t| t.parse().ok().filter(|n| (1..=240).contains(n)))?),
        "--shots" => a.shots = Some(value(f, "a folder", it.next(), |t| Some(PathBuf::from(t)))?),
        _ if f.eq_ignore_ascii_case("/s") => (a.saver, a.os_saver) = (true, true),
        // (`/c`, `/c:1234`; `/p 1234`, `/p:1234`: a window by its number)
        _ if of_windows(f, 'c') => {
          a.configure = true;
          a.over = f.get(3..).filter(|t| !t.is_empty()).map(|t| value("/c:", "a window's number", Some(&t.to_string()), |t| t.trim().parse().ok())).transpose()?;
        }
        _ if of_windows(f, 'p') => {
          let inline = f.get(3..).filter(|t| !t.is_empty()).map(str::to_string);
          a.preview = Some(value("/p", "a window's number", inline.as_ref().or_else(|| it.next()), |t| t.trim().parse().ok())?);
        }
        _ if f.starts_with('-') => return Err(format!("there is no {f}: --help says what there is")),
        _ => {
          let path = whole(f);
          if let Some(first) = a.open.replace(path) {
            return Err(format!("one pattern is opened, and two were named: {} and {f}", first.display()));
          }
        }
      }
    }
    a.openable()?;
    Ok(a)
  }

  /// Whether the pattern named is a file of a pattern's. (A timing run of one that is none says so in its lines, and runs the preset.)
  fn openable(&self) -> Result<(), String> {
    let Some(p) = self.open.as_deref().filter(|_| !self.timed()) else { return Ok(()) };
    let file = patterns::file_name(p);
    match patterns::kind(p).0 {
      Kind::Rule => Err(format!("{file} is a rule, and no pattern: --rule {file} runs a pattern under it")),
      Kind::Other => Err(unstarted(&Refusal::NotAPattern { file })),
      _ if !files::exists(p) => Err(unstarted(&Refusal::Unreadable { file, why: format!("there is no file {}", p.display()) })),
      _ => Ok(()),
    }
  }

  /// A run that is timed, or whose rest is counted: it has the settings as shipped, and leaves a person's alone.
  pub fn timed(&self) -> bool {
    self.measure.is_some() || self.rest.is_some()
  }

  /// Who starts the screensaver, where this run is one.
  pub fn saver_by(&self) -> Option<By> {
    match (self.preview, self.os_saver, self.saver) {
      (Some(_), ..) => Some(By::Preview),
      (_, true, _) => Some(By::Windows),
      (.., saver) => saver.then_some(By::Hand),
    }
  }

  /// The settings of this run, and what keeps them: the person's own, whose files are at `own`, where the command line names no other; as
  /// shipped in a run that is timed. A screensaver that Windows started changes nothing, and nothing is kept of it.
  pub fn begun(&self, own: Places) -> (Settings, Option<Keeper>) {
    if self.timed() {
      return (self.as_timed(), None);
    }
    let places = self.settings.as_deref().map_or(own, Places::at);
    let found = keep::read(&places);
    let mut now = found.settings.clone();
    now.light.hdr = self.hdr.unwrap_or(now.light.hdr);
    // (its own patterns are all it shows, and it ends the program: none is opened before them)
    let by = self.saver_by();
    let windows = matches!(by, Some(By::Windows | By::Preview));
    if windows {
      now.here.last = None;
    }
    if by == Some(By::Preview) {
      now.frames = FrameCap::At(Fps::new(PREVIEW_FRAMES));
    }
    let keeper = (!windows).then(|| Keeper::begun(places, &found, &now));
    (now, keeper)
  }

  /// Whether the rule named is one, and why not.
  pub fn rule_known(&self, s: &Settings) -> Result<(), String> {
    let Some(rule) = self.rule.as_deref().filter(|_| !self.timed()) else { return Ok(()) };
    let beside = self.open.as_deref().and_then(Path::parent);
    patterns::rule_by(rule, beside, &s.folders.rules).map(|_| ()).map_err(|r| format!("--rule: {}", r.stopped()))
  }

  /// The app as the command line has it, with those settings ([`Args::begun`]).
  pub fn app(&self, (settings, keep): (Settings, Option<Keeper>)) -> AppConfig {
    AppConfig {
      open: self.open.clone(),
      rule: self.rule.clone(),
      speed: self.speed,
      play: self.play,
      // (one that Windows starts has its display whole as its window is made)
      fullscreen: self.fullscreen || self.saver_by() == Some(By::Windows),
      clean: self.clean,
      dialog: self.configure,
      // (a timing run is of its pattern, however long that takes to read)
      waits: (!self.timed()).then_some(READS_FOR),
      keep,
      settings,
      ..AppConfig::default()
    }
  }

  /// The settings a timed run has: as shipped, but for what it is timed with.
  fn as_timed(&self) -> Settings {
    let mut s = Settings::default();
    s.light.hdr = !self.no_hdr;
    if self.no_glow {
      s.theme.glow = 0.0;
    }
    s.theme.halo &= !self.no_halo;
    s.theme.ground &= !self.no_ground;
    s.scale.grid &= !self.no_grid;
    s.dressing.floor &= !self.no_grid;
    s.engines.leave_one = self.leave_one;
    s.frames = self.frames;
    if let Some(m) = self.minutes {
      s.screen.playlist = s.screen.entries().into_iter().map(|e| Entry { minutes: m, ..e }).collect();
    }
    s
  }
}

/// Whether a word is one of Windows' to a screensaver: `/p`, `/P`, `/p:1234`.
fn of_windows(word: &str, letter: char) -> bool {
  let mut c = word.chars();
  c.next() == Some('/') && c.next().is_some_and(|l| l.eq_ignore_ascii_case(&letter)) && matches!(c.next(), None | Some(':'))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn read(line: &str) -> Result<Args, String> {
    Args::parse(Path::new("ghl-ui.exe"), &line.split(' ').filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>())
  }

  #[test]
  fn each_word_says_what_it_says_and_nothing_is_said_without_one() {
    assert_eq!(read(""), Ok(Args::default()));
    let preset = patterns::preset();
    let a = read(&format!("{} --rule B3/S23 --speed 2^12/frame --play --fullscreen --clean --hdr OFF --display 2", preset.display())).unwrap();
    let want = Args {
      open: Some(preset),
      rule: Some("B3/S23".into()),
      speed: Some(Asked::Stride(12)),
      play: true,
      fullscreen: true,
      clean: true,
      hdr: Some(false),
      display: Some("2".into()),
      ..Args::default()
    };
    assert_eq!(a, want);
    for (t, speed) in [("64/s", Asked::PerSecond(6)), ("1/4/s", Asked::PerSecond(-2)), ("max", Asked::Max), ("MAX", Asked::Max), ("4,096", Asked::PerSecond(12)), ("2^10/frame", Asked::Stride(10))] {
      assert_eq!(read(&format!("--speed {t}")).unwrap().speed, Some(speed), "{t}");
    }
  }

  #[test]
  fn what_is_wrong_is_said_with_what_is_right() {
    for (line, says) in [
      ("--speed", "--speed takes 64/s, 2^12/frame or max, and was given nothing"),
      ("--speed fast", "--speed takes 64/s, 2^12/frame or max, and was given \"fast\": fast is not a whole number"),
      ("--speed 3/frame", "3 is not a power of two"),
      ("--speed 100/s", "and was given \"100/s\": a speed is a power of two: 64 a second or 128 a second"),
      ("--hdr maybe", "--hdr takes on or off, and was given \"maybe\""),
      ("--size 100", "1920x1080, and was given \"100\""),
      ("--measure soon", "--measure takes seconds, and was given \"soon\""),
      ("--measure -1", "--measure takes seconds"),
      ("--frames 7", "30 to 2000, and was given \"7\""),
      ("--minutes 0", "1 to 240"),
      ("--loud", "there is no --loud: --help says what there is"),
      ("-x", "there is no -x"),
      ("no-such-file.rle", "Not opened: no-such-file.rle: there is no file "),
      ("notes.txt", "Not opened: notes.txt: it is neither a pattern"),
      ("my.rule", "my.rule is a rule, and no pattern: --rule my.rule runs a pattern under it"),
      ("--settings no-such-folder/settings.toml", "--settings takes a file, and there is no folder "),
      ("--settings .", "is a folder"),
      ("/p", "/p takes a window's number, and was given nothing"),
      ("/p here", "/p takes a window's number, and was given \"here\""),
    ] {
      let said = read(line).expect_err(line);
      assert!(said.contains(says), "{line}: {said}");
      assert!(!said.ends_with('.'), "{said}");
    }
    let p = patterns::preset();
    let two = read(&format!("{} {}", p.display(), patterns::counter().display())).expect_err("two");
    assert!(two.starts_with("one pattern is opened, and two were named: "), "{two}");
    // (a timing run says it in its lines)
    assert!(read("no-such-file.rle --measure 1").is_ok());
  }

  #[test]
  fn a_zoom_plan_is_read_in_the_order_of_its_seconds() {
    assert_eq!(zoom_plan("0:0, 20:0,10:1"), Some(vec![(0.0, 0), (10.0, 1), (20.0, 0)]));
    assert_eq!(zoom_plan("5:-2"), Some(vec![(5.0, -2)]), "four pixels a cell");
    for bad in ["", "10", "a:1", "1:x", "-1:0", "0:63", "0:-7"] {
      assert_eq!(zoom_plan(bad), None, "{bad:?} is no plan");
    }
  }

  #[test]
  fn windows_words_to_a_screensaver_are_read_as_it_writes_them() {
    for (line, saver, preview, configure, over) in [
      ("/s", true, None, false, None),
      ("/S", true, None, false, None),
      ("/p 1234", false, Some(1234), false, None),
      ("/P:1234", false, Some(1234), false, None),
      ("/c", false, None, true, None),
      ("/C:77", false, None, true, Some(77)),
    ] {
      let a = read(line).unwrap();
      assert_eq!((a.os_saver, a.preview, a.configure, a.over), (saver, preview, configure, over), "{line}");
      let by = if saver { Some(By::Windows) } else { preview.map(|_| By::Preview) };
      assert_eq!((a.saver_by(), a.app(a.begun(Places::within(Path::new("no-such-folder")))).fullscreen), (by, saver), "{line}");
    }
    assert_eq!((read("--saver").unwrap().saver_by(), read("").unwrap().saver_by()), (Some(By::Hand), None));
    let opened = |name: &str| Args::parse(Path::new(name), &[]).unwrap().configure;
    assert!(opened("C:\\Windows\\System32\\GHL.SCR") && opened("GHL.scr") && !opened("ghl-ui.exe"));
  }
}
