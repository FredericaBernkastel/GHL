//! A trace of what holds a session's frames up: with `GHL_SLOW=<ms>` set (5 when it is not a
//! number), every event of the library's own threads that takes that long or longer is printed to
//! standard error, with when it ended, what it was, how long it took and how many page faults the
//! process took meanwhile; and every frame that comes more than 20 ms after the one before is
//! printed with the events of a millisecond or more that ran since that one and how much of it the
//! session's thread had a core for ([`late_frame`]). The events: a stride, a table or an array of
//! the memo grown at once (which, and its bytes), a reclaim's turn, a level's table made at its
//! size (`Level::reserve`), the hand-over of garbage to the freeing thread and the free itself, and
//! the cut of a frame. Off (the variable not set), an event costs a test of a flag.
//!
//! The same module keeps two things a front end reads without any variable set:
//!
//! * the parts of a stride that make it long ([`Part`]): a race's copy, a conversion between the
//!   engines' structures, the recursion's reclaim or a step it gave up, the GPU's grid made
//!   larger. Each is timed where it runs, on the universe's own thread or on one of its engines'
//!   threads, and added to its universe's account; a stride's report gives what the account gained
//!   while it ran ([`crate::StepReport::parts`]);
//! * the traced lines as records ([`TraceRecord`]): what `GHL_TRACE`, `GHL_GPU_TRACE` and
//!   `GHL_SLOW` print, kept in a ring of the process's last [`TRACE_RING`] records once a front end
//!   asked for them ([`start_records`], [`crate::live::Session::trace`]). The lines are printed
//!   only where their variable is set, as before.

use std::{
  cell::RefCell,
  collections::VecDeque,
  sync::{
    atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    Arc, Mutex, OnceLock,
  },
  time::{Duration, Instant},
};

// ---- the parts of a stride ------------------------------------------------------------------

/// Work that makes a stride long, by kind ([`crate::StepReport::parts`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
  /// a copy of the state for a race: the generation a challenger starts from, or the copy the
  /// recursion's flight makes of its landing for a trial
  Copy,
  /// the state taken from one engine's structures into another's: a challenger taking its copy,
  /// the recursion taking the state, a new king's hand-over, the GPU's grid brought to the host
  Conversion,
  /// the recursion's memo reclaimed: at once, a turn of a reclaim in parts, or in its flight
  Reclaim,
  /// a step of the recursion given up at its limit, to be taken again shorter: the time it ran
  StepChange,
  /// the GPU's grid made larger for the pattern
  GridGrowth,
}

impl Part {
  /// Every kind, in the order of `Parts`' counters.
  pub const ALL: [Part; 5] = [Part::Copy, Part::Conversion, Part::Reclaim, Part::StepChange, Part::GridGrowth];
  fn index(self) -> usize {
    self as usize
  }
}

/// A universe's account of its parts: nanoseconds by kind, ever. Shared with its engines'
/// threads, which add to it.
#[derive(Default)]
pub(crate) struct Parts {
  ns: [AtomicU64; 5],
}

impl Parts {
  fn add(&self, p: Part, d: Duration) {
    self.ns[p.index()].fetch_add(d.as_nanos().min(u64::MAX as u128) as u64, Relaxed);
  }
  /// The account as it stands, to take what it gains from ([`Parts::since`]).
  pub(crate) fn snapshot(&self) -> [u64; 5] {
    std::array::from_fn(|i| self.ns[i].load(Relaxed))
  }
  /// What the account gained since `before`, by kind, the longest first; kinds that gained
  /// nothing are left out.
  pub(crate) fn since(&self, before: &[u64; 5]) -> Vec<(Part, Duration)> {
    let now = self.snapshot();
    let mut out: Vec<(Part, Duration)> = Part::ALL.iter().map(|&p| (p, Duration::from_nanos(now[p.index()].saturating_sub(before[p.index()])))).filter(|x| !x.1.is_zero()).collect();
    out.sort_by_key(|x| std::cmp::Reverse(x.1));
    out
  }
}

// the account the calling thread adds its parts to: its universe's, while it runs a stride of it
// or a job of its engines
thread_local!(static ACCOUNT: RefCell<Option<Arc<Parts>>> = const { RefCell::new(None) });

/// `took` of work of kind `p` ran on the calling thread: added to the account of the universe
/// the thread works for, if any.
pub(crate) fn part(p: Part, took: Duration) {
  ACCOUNT.with(|a| {
    if let Some(a) = a.borrow().as_ref() {
      a.add(p, took);
    }
  });
}

/// Work of kind `p` from now until the guard goes: [`part`] when it goes, whichever way the work
/// ends.
#[cfg(any(feature = "gpu", test))]
pub(crate) fn timed(p: Part) -> Timed {
  Timed(p, Instant::now())
}

/// Work in progress ([`timed`]).
#[cfg(any(feature = "gpu", test))]
#[must_use = "the work is timed until the guard goes"]
pub(crate) struct Timed(Part, Instant);

#[cfg(any(feature = "gpu", test))]
impl Drop for Timed {
  fn drop(&mut self) {
    part(self.0, self.1.elapsed());
  }
}

/// The calling thread works for the universe of `account` until the guard goes.
pub(crate) fn within(account: &Arc<Parts>) -> Within {
  Within(ACCOUNT.with(|a| a.replace(Some(account.clone()))))
}

/// The thread's account before [`within`], given back when the guard goes.
#[must_use = "the account holds while the guard lives"]
pub(crate) struct Within(Option<Arc<Parts>>);

impl Drop for Within {
  fn drop(&mut self) {
    let before = self.0.take();
    ACCOUNT.with(|a| *a.borrow_mut() = before);
  }
}

/// A job for another thread that works for the calling thread's universe there too.
pub(crate) fn carried(job: Box<dyn FnOnce() + Send>) -> Box<dyn FnOnce() + Send> {
  let account = ACCOUNT.with(|a| a.borrow().clone());
  Box::new(move || {
    let _w = account.as_ref().map(within);
    job()
  })
}

// ---- the records ----------------------------------------------------------------------------

/// What a traced record is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TraceKind {
  /// a stride of a run within a time budget (`run_for`)
  Stride,
  /// a race held among the engines in a call, or the engines brought home
  Race,
  /// a trial of a challenger against the king in the background
  Trial,
  /// the recursion's flight: its long steps, a step given up, its copy for a trial, home again
  Flight,
  /// a reclaim of the recursion's memo
  Reclaim,
  /// the GPU's engines (`GHL_GPU_TRACE`'s lines)
  Gpu,
  /// an event of the library's threads that took long (`GHL_SLOW`'s lines)
  Slow,
  /// a frame more than 20 ms after the one before, with what ran in between (`GHL_SLOW`)
  LateFrame,
  /// something that went wrong and was got over: printed whether or not a trace is on
  Warning,
}

/// A traced record ([`crate::live::Session::trace`]).
#[derive(Clone, Debug, PartialEq)]
pub struct TraceRecord {
  /// counts the process's records from 1: a gap is records the ring let go of before they were read
  pub seq: u64,
  /// when, on the clock of the traced lines' first column (from the first record of the process)
  pub at: Duration,
  pub kind: TraceKind,
  /// the thread it came from (`ghl-session`, `ghl-race`, ...)
  pub thread: String,
  /// how long what it reports took, where it says
  pub took: Option<Duration>,
  /// the generation it is at, where it says
  pub generation: Option<u64>,
  /// the line as it is printed, without its time
  pub text: String,
}

/// The records the ring keeps: the newest, a few seconds of a busy session's.
pub const TRACE_RING: usize = 4096;

static RECORDING: AtomicBool = AtomicBool::new(false);
static SEQ: AtomicU64 = AtomicU64::new(0);

fn ring() -> &'static Mutex<VecDeque<TraceRecord>> {
  static R: OnceLock<Mutex<VecDeque<TraceRecord>>> = OnceLock::new();
  R.get_or_init(|| Mutex::new(VecDeque::new()))
}

/// The records are kept from now on (they are made whether or not a variable asks for the lines).
pub fn start_records() {
  RECORDING.store(true, Relaxed);
}

/// No more records are kept (those kept so far stay for [`take_records`]): what a front end calls
/// when nothing shows them any more.
pub fn stop_records() {
  RECORDING.store(false, Relaxed);
}

/// The records kept since the last call, the oldest first.
pub fn take_records() -> Vec<TraceRecord> {
  ring().lock().unwrap().drain(..).collect()
}

/// Records are kept ([`start_records`]).
pub(crate) fn recording() -> bool {
  RECORDING.load(Relaxed)
}

fn keep(kind: TraceKind, took: Option<Duration>, generation: Option<u64>, text: String) {
  let r = TraceRecord {
    seq: SEQ.fetch_add(1, Relaxed) + 1,
    at: Duration::from_secs_f64(crate::universe::trace_ms() / 1e3),
    kind,
    thread: thread_name(),
    took,
    generation,
    text,
  };
  let mut q = ring().lock().unwrap();
  if q.len() >= TRACE_RING {
    q.pop_front();
  }
  q.push_back(r);
}

/// `GHL_TRACE` is set.
pub(crate) fn printing() -> bool {
  static ON: OnceLock<bool> = OnceLock::new();
  *ON.get_or_init(|| std::env::var_os("GHL_TRACE").is_some())
}

/// `GHL_GPU_TRACE` is set: its lines are printed, and the GPU's engines wait for the device where
/// a line times what the device did.
pub(crate) fn gpu_printing() -> bool {
  static ON: OnceLock<bool> = OnceLock::new();
  *ON.get_or_init(|| std::env::var_os("GHL_GPU_TRACE").is_some())
}

/// Lines of `GHL_TRACE`'s kinds are wanted: printed or recorded.
pub(crate) fn on() -> bool {
  printing() || recording()
}

/// Lines of the GPU's engines are wanted: printed or recorded.
pub(crate) fn gpu_on() -> bool {
  gpu_printing() || recording()
}

/// A line of `GHL_TRACE`: printed where the variable is set, with its time, and recorded where
/// records are kept.
pub(crate) fn line(kind: TraceKind, text: String) {
  line_with(kind, None, None, text)
}

/// [`line`] with what it took and the generation it is at.
pub(crate) fn line_with(kind: TraceKind, took: Option<Duration>, generation: Option<u64>, text: String) {
  if printing() {
    eprintln!("{:10.3} {text}", crate::universe::trace_ms());
  }
  if recording() {
    keep(kind, took, generation, text);
  }
}

/// A line of `GHL_GPU_TRACE`: printed as it was (without a time), recorded where records are kept.
pub(crate) fn gpu_line(text: String) {
  if gpu_printing() {
    eprintln!("{text}");
  }
  if recording() {
    keep(TraceKind::Gpu, None, None, text);
  }
}

/// Something went wrong and was got over: printed always, and recorded where records are kept.
pub(crate) fn warn(text: String) {
  eprintln!("{text}");
  if recording() {
    keep(TraceKind::Warning, None, None, text);
  }
}

// ---- events that take long (GHL_SLOW) -------------------------------------------------------

/// The threshold of `GHL_SLOW`, if it is set.
fn slow_env() -> Option<Duration> {
  static T: OnceLock<Option<Duration>> = OnceLock::new();
  *T.get_or_init(|| {
    let v = std::env::var("GHL_SLOW").ok()?;
    let ms = v.trim().parse::<f64>().ok().filter(|ms| *ms > 0.0).unwrap_or(5.0);
    Some(Duration::from_secs_f64(ms / 1e3))
  })
}

/// The threshold, if events are traced: `GHL_SLOW`'s, or 5 ms where only records are kept.
fn threshold() -> Option<Duration> {
  slow_env().or_else(|| recording().then_some(Duration::from_millis(5)))
}

/// Events of a millisecond or more since the last frame, per thread: (kind, ms, page faults, detail).
type Noted = Vec<(&'static str, f64, u64, String)>;
thread_local!(static SINCE_FRAME: RefCell<Noted> = const { RefCell::new(Vec::new()) });

/// An event in progress ([`begin`]); nothing when the trace is off.
#[must_use = "an event is traced when it ends"]
pub(crate) struct Span(Option<(&'static str, Instant, u64)>);

/// An event of kind `kind` begins on the calling thread.
pub(crate) fn begin(kind: &'static str) -> Span {
  match threshold() {
    // (the page faults are counted for the printed lines alone: the count is a system call)
    Some(_) => Span(Some((kind, Instant::now(), if slow_env().is_some() { page_faults() } else { 0 }))),
    None => Span(None),
  }
}

impl Span {
  /// The event ends: printed when it took the threshold or longer, noted for the frame when it
  /// took a millisecond or longer. `detail` is asked for only then.
  pub(crate) fn end(self, detail: impl FnOnce() -> String) {
    let (Some((kind, t0, faults0)), Some(slow)) = (self.0, threshold()) else { return };
    let took = t0.elapsed();
    if took < Duration::from_millis(1) {
      return;
    }
    let faults = if slow_env().is_some() { page_faults().saturating_sub(faults0) } else { 0 };
    let detail = detail();
    let ms = took.as_secs_f64() * 1e3;
    if took >= slow {
      if slow_env().is_some() {
        eprintln!("{:10.3} slow: {kind} {ms:.2} ms, {faults} page faults ({detail}) [{}]", crate::universe::trace_ms(), thread_name());
      }
      if recording() {
        keep(TraceKind::Slow, Some(took), None, format!("slow: {kind} {ms:.2} ms ({detail})"));
      }
    }
    SINCE_FRAME.with(|n| n.borrow_mut().push((kind, ms, faults, detail)));
  }
}

// the calling thread's processor time at its last frame, in cycles (0: none yet)
thread_local!(static CYCLES_AT_FRAME: std::cell::Cell<u64> = const { std::cell::Cell::new(0) });

/// A frame is shown, `gap` after the one before: a gap over 20 ms is printed with what ran in it on
/// the calling thread (a session's), and how much of it the thread had a core for (its cycles
/// since the frame before, in milliseconds at the time stamp counter's rate: little of the gap
/// means it waited, for a core or for something else). The events noted for the next frame start
/// again.
pub(crate) fn late_frame(gap: Duration, generation: u64) {
  if threshold().is_none() {
    return;
  }
  let noted = SINCE_FRAME.with(|n| std::mem::take(&mut *n.borrow_mut()));
  let cycles = thread_cycles();
  let before = CYCLES_AT_FRAME.replace(cycles);
  // (asked at every frame: the counter's rate is known a second after the first)
  let rate = cycles_per_ms();
  if gap > Duration::from_millis(20) {
    let ran: Vec<String> = noted.iter().map(|(kind, ms, faults, detail)| format!("{kind} {ms:.2} ms, {faults} faults ({detail})")).collect();
    let on_core = match rate {
      Some(rate) if before > 0 && cycles >= before => format!("; the thread ran {:.2} ms of it", (cycles - before) as f64 / rate),
      _ => String::new(),
    };
    let text = format!(
      "slow: late frame {:.2} ms after the one before, generation {generation}; ran in it: {}{on_core}",
      gap.as_secs_f64() * 1e3,
      if ran.is_empty() { "nothing of a millisecond or more".to_string() } else { ran.join("; ") }
    );
    if slow_env().is_some() {
      eprintln!("{:10.3} {text}", crate::universe::trace_ms());
    }
    if recording() {
      keep(TraceKind::LateFrame, Some(gap), Some(generation), text);
    }
  }
}

/// The processor cycles the calling thread ran so far, user and kernel (Windows; elsewhere 0).
fn thread_cycles() -> u64 {
  #[cfg(windows)]
  {
    let mut c = 0u64;
    // SAFETY: the calling thread's pseudo-handle, and a u64 the call writes alone
    let ok = unsafe { os::QueryThreadCycleTime(os::GetCurrentThread(), &mut c) };
    if ok != 0 {
      c
    } else {
      0
    }
  }
  #[cfg(not(windows))]
  {
    0
  }
}

/// The time stamp counter's cycles a millisecond, which the threads' cycles are counted in: from
/// the counter and the clock since the first ask, once a second has passed (x86-64 only).
fn cycles_per_ms() -> Option<f64> {
  #[cfg(target_arch = "x86_64")]
  {
    static START: OnceLock<(u64, Instant)> = OnceLock::new();
    // SAFETY: RDTSC reads a counter; every x86-64 has it
    let now = || unsafe { std::arch::x86_64::_rdtsc() };
    let (c0, t0) = *START.get_or_init(|| (now(), Instant::now()));
    let ms = t0.elapsed().as_secs_f64() * 1e3;
    (ms >= 1e3).then(|| now().wrapping_sub(c0) as f64 / ms)
  }
  #[cfg(not(target_arch = "x86_64"))]
  {
    None
  }
}

fn thread_name() -> String {
  std::thread::current().name().unwrap_or("unnamed").to_string()
}

/// The page faults the process took so far (Windows; elsewhere 0).
pub(crate) fn page_faults() -> u64 {
  #[cfg(windows)]
  {
    let mut c = os::Counters { cb: std::mem::size_of::<os::Counters>() as u32, ..Default::default() };
    // SAFETY: `c` is a PROCESS_MEMORY_COUNTERS of the size given in `cb`, written by the call alone
    let ok = unsafe { os::K32GetProcessMemoryInfo(os::GetCurrentProcess(), &mut c, c.cb) };
    if ok != 0 {
      c.page_faults as u64
    } else {
      0
    }
  }
  #[cfg(not(windows))]
  {
    0
  }
}

#[cfg(windows)]
mod os {
  /// PROCESS_MEMORY_COUNTERS
  #[repr(C)]
  #[derive(Default)]
  pub struct Counters {
    pub cb: u32,
    pub page_faults: u32,
    pub peak_working_set: usize,
    pub working_set: usize,
    pub quota_peak_paged_pool: usize,
    pub quota_paged_pool: usize,
    pub quota_peak_non_paged_pool: usize,
    pub quota_non_paged_pool: usize,
    pub pagefile: usize,
    pub peak_pagefile: usize,
  }
  // SAFETY: the signatures are kernel32's (`HANDLE` is pointer-sized, `DWORD` and `BOOL` 32 bits)
  unsafe extern "system" {
    pub safe fn GetCurrentProcess() -> isize;
    pub safe fn GetCurrentThread() -> isize;
    pub fn K32GetProcessMemoryInfo(process: isize, counters: *mut Counters, cb: u32) -> i32;
    pub fn QueryThreadCycleTime(thread: isize, cycles: *mut u64) -> i32;
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// A thread adds to the account it works for, a job carried to another thread too, and what an
  /// account gained comes back by kind, the longest first.
  #[test]
  fn parts_go_to_the_account_the_thread_works_for() {
    let account = Arc::new(Parts::default());
    let before = account.snapshot();
    part(Part::Reclaim, Duration::from_millis(9));
    assert!(account.since(&before).is_empty(), "no account yet: nothing is added");
    {
      let _w = within(&account);
      part(Part::Copy, Duration::from_millis(2));
      part(Part::Reclaim, Duration::from_millis(5));
      let job = carried(Box::new(|| part(Part::GridGrowth, Duration::from_millis(3))));
      std::thread::spawn(job).join().unwrap();
      {
        let _t = timed(Part::Conversion);
      }
    }
    part(Part::StepChange, Duration::from_millis(7));
    let got = account.since(&before);
    let kinds: Vec<Part> = got.iter().map(|x| x.0).collect();
    assert_eq!(&kinds[..3], &[Part::Reclaim, Part::GridGrowth, Part::Copy], "{got:?}");
    assert!(!kinds.contains(&Part::StepChange), "added after the guard went: {got:?}");
    assert_eq!(got[0].1, Duration::from_millis(5));
  }
}
