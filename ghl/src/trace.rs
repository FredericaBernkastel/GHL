//! A trace of what holds a session's frames up: with `GHL_SLOW=<ms>` set (5 when it is not a
//! number), every event of the library's own threads that takes that long or longer is printed to
//! standard error, with when it ended, what it was, how long it took and how many page faults the
//! process took meanwhile; and every frame that comes more than 20 ms after the one before is
//! printed with the events of a millisecond or more that ran since that one and how much of it the
//! session's thread had a core for ([`late_frame`]). The events: a stride, a turn of the memo's
//! growth ahead of need and the size of its slice, a table or an array of the memo grown at once
//! (which, and its bytes), a reclaim's turn, a level's table made at its size (`Level::reserve`),
//! the hand-over of garbage to the freeing thread and the free itself, and the cut of a frame. Off
//! (the variable not set), an event costs a test of a flag.

use std::{
  cell::RefCell,
  sync::OnceLock,
  time::{Duration, Instant},
};

/// The threshold, if the trace is on.
fn threshold() -> Option<Duration> {
  static T: OnceLock<Option<Duration>> = OnceLock::new();
  *T.get_or_init(|| {
    let v = std::env::var("GHL_SLOW").ok()?;
    let ms = v.trim().parse::<f64>().ok().filter(|ms| *ms > 0.0).unwrap_or(5.0);
    Some(Duration::from_secs_f64(ms / 1e3))
  })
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
    Some(_) => Span(Some((kind, Instant::now(), page_faults()))),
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
    let faults = page_faults().saturating_sub(faults0);
    let detail = detail();
    let ms = took.as_secs_f64() * 1e3;
    if took >= slow {
      eprintln!("{:10.3} slow: {kind} {ms:.2} ms, {faults} page faults ({detail}) [{}]", crate::universe::trace_ms(), thread_name());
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
    eprintln!(
      "{:10.3} slow: late frame {:.2} ms after the one before, generation {generation}; ran in it: {}{on_core}",
      crate::universe::trace_ms(),
      gap.as_secs_f64() * 1e3,
      if ran.is_empty() { "nothing of a millisecond or more".to_string() } else { ran.join("; ") }
    );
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
