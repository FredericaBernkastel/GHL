//! The refresh signal of a display, held on while a window draws there (ui/spec.html, Lessons).
//!
//! Windows switches a display's refresh interrupt off at the first refresh nobody waits for, and on again for the next to wait. In
//! Fifo the graphics driver waits for one refresh a frame, and now and then begins too late for the next: with the window over
//! the whole display, and so nobody else waiting, the interrupt went off and on a hundred times a second, and twice in five
//! thousand recorded times the card left it off where Windows had it on (GeForce RTX 5060 Ti, driver 591.59, 500 Hz, 2026-12-27;
//! research/logs/2026-12-27/slow-stretches). From then on nobody on the desktop hears of a refresh, for half a minute or for
//! minutes: every wait ends at its time limit, the window has 12 frames a second, and Windows' compositor stands still with it.
//!
//! So one thread for each display drawn on waits for its every refresh, and nothing is switched. It sleeps when nothing is drawn.

use std::{
  sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex, OnceLock, PoisonError,
  },
  thread::Thread,
  time::{Duration, Instant},
};

use windows_sys::{
  Wdk::Graphics::Direct3D::{
    D3DKMTCloseAdapter, D3DKMTOpenAdapterFromGdiDisplayName, D3DKMTWaitForVerticalBlankEvent, D3DKMT_CLOSEADAPTER, D3DKMT_OPENADAPTERFROMGDIDISPLAYNAME, D3DKMT_WAITFORVERTICALBLANKEVENT,
  },
  Win32::{
    Foundation::{STATUS_SUCCESS, STATUS_TIMEOUT},
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, HMONITOR, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST},
  },
};

/// How long after the last frame on a display its refreshes are still waited for: longer than a spinner's step (80 ms), so that a few
/// frames a second do not switch the signal either.
const HOLD: Duration = Duration::from_millis(250);

/// How long until a display is asked again that gave no refresh to wait for (it is off, or gone).
const AGAIN: Duration = Duration::from_millis(16);

/// A wait shorter than this was none: no display has ten thousand refreshes a second. (A first one may end at once.)
const NO_WAIT: Duration = Duration::from_micros(100);
const NO_WAITS: u32 = 4;

/// What a wait for a display's next refresh came to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Waited {
  /// it came, after this long
  Heard(Duration),
  /// none came in the time Windows gives a wait (some 80 ms): the signal is lost
  Unheard,
  /// there is none to wait for: the display is off, or gone
  Nothing,
}

/// The waits since the program started that heard a refresh, and those that heard none.
static HEARD: AtomicU64 = AtomicU64::new(0);
static UNHEARD: AtomicU64 = AtomicU64::new(0);

/// How many refreshes were waited for and heard so far, and how many waits heard none.
pub fn heard() -> (u64, u64) {
  (HEARD.load(Ordering::Relaxed), UNHEARD.load(Ordering::Relaxed))
}

/// The display a window is on, for the thread that draws the window to say when it does.
pub struct Refreshes {
  hwnd: isize,
  monitor: isize,
  on: Option<Arc<Waiter>>,
}

impl Refreshes {
  /// Of the window that Windows knows by this handle.
  pub fn of(hwnd: isize) -> Refreshes {
    Refreshes { hwnd, monitor: 0, on: None }
  }

  /// A frame of the window is about to be presented.
  pub fn drawn(&mut self) {
    // SAFETY: a window's handle; for one that is gone the call gives a display all the same
    let monitor = unsafe { MonitorFromWindow(self.hwnd as _, MONITOR_DEFAULTTONEAREST) };
    if self.on.is_none() || monitor as isize != self.monitor {
      self.monitor = monitor as isize;
      self.on = name_of(monitor).and_then(waiter);
    }
    if let Some(w) = &self.on {
      w.drawn();
    }
  }
}

/// A display's name as Windows has it (`\\.\DISPLAY1`), nul and all.
type Name = [u16; 32];

fn name_of(monitor: HMONITOR) -> Option<Name> {
  let mut info = MONITORINFOEXW::default();
  info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
  // SAFETY: the structure is the longer one its size says, which the call may take for the shorter
  let known = unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast()) } != 0;
  known.then_some(info.szDevice)
}

/// The waiter of the display of this name, its thread started where it is the first to be drawn on. None: no thread can be had.
fn waiter(name: Name) -> Option<Arc<Waiter>> {
  static ALL: Mutex<Vec<(Name, Arc<Waiter>)>> = Mutex::new(Vec::new());
  let mut all = ALL.lock().unwrap_or_else(PoisonError::into_inner);
  if let Some((_, w)) = all.iter().find(|(n, _)| *n == name) {
    return Some(w.clone());
  }
  let w = Arc::new(Waiter::default());
  let own = w.clone();
  let thread = std::thread::Builder::new().name("refreshes".into()).spawn(move || {
    first_of_all();
    let mut display = None;
    own.keep(|| {
      // (closed after a wait that came to nothing, and opened anew for the next: the display may be on another card by then)
      let Some(d) = display.take().or_else(|| Display::open(&name)) else { return Waited::Nothing };
      let waited = d.wait();
      if waited != Waited::Nothing {
        display = Some(d);
      }
      waited
    });
  });
  match thread {
    Ok(t) => {
      let _ = w.thread.set(t.thread().clone());
      all.push((name, w.clone()));
      Some(w)
    }
    Err(e) => {
      say!("ghl-ui: no thread to hold the display's refresh signal: {e}");
      None
    }
  }
}

/// This thread before all others of the program and of every other of normal rights: it has a few microseconds of work a refresh, and
/// a refresh it comes late for may switch the signal off.
fn first_of_all() {
  use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
  // SAFETY: the calling thread's pseudo-handle and a priority; a failure leaves it as it was
  unsafe {
    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
  }
}

/// What the windows on a display and the thread that waits for it share.
#[derive(Default)]
struct Waiter {
  /// when a window was last drawn there, in microseconds of [`now`]
  last: AtomicU64,
  asleep: AtomicBool,
  thread: OnceLock<Thread>,
}

impl Waiter {
  fn drawn(&self) {
    self.last.store(now(), Ordering::SeqCst);
    if self.asleep.load(Ordering::SeqCst) {
      if let Some(t) = self.thread.get() {
        t.unpark();
      }
    }
  }

  fn wanted(&self) -> bool {
    now().saturating_sub(self.last.load(Ordering::SeqCst)) < HOLD.as_micros() as u64
  }

  /// The thread's work, for ever: `wait` returns at the display's next refresh.
  fn keep(&self, mut wait: impl FnMut() -> Waited) -> ! {
    let mut short = 0;
    loop {
      while self.wanted() {
        let waited = wait();
        match waited {
          Waited::Heard(_) => _ = HEARD.fetch_add(1, Ordering::Relaxed),
          Waited::Unheard => _ = UNHEARD.fetch_add(1, Ordering::Relaxed),
          Waited::Nothing => {}
        }
        short = if matches!(waited, Waited::Heard(t) if t < NO_WAIT) { short + 1 } else { 0 };
        if waited == Waited::Nothing || short >= NO_WAITS {
          std::thread::sleep(AGAIN);
        }
      }
      // (looked at once more after it is said: a frame drawn before that has found it awake)
      self.asleep.store(true, Ordering::SeqCst);
      while !self.wanted() {
        std::thread::park();
      }
      self.asleep.store(false, Ordering::SeqCst);
    }
  }
}

/// Microseconds since this was first asked.
fn now() -> u64 {
  static FROM: OnceLock<Instant> = OnceLock::new();
  // (a second ahead of the clock's begin: a display never drawn on is not wanted)
  FROM.get_or_init(Instant::now).elapsed().as_micros() as u64 + 1_000_000
}

/// A display as the graphics kernel has it: the card it is on, opened, and which of its outputs.
struct Display(D3DKMT_WAITFORVERTICALBLANKEVENT);

impl Display {
  fn open(name: &Name) -> Option<Display> {
    let mut o = D3DKMT_OPENADAPTERFROMGDIDISPLAYNAME { DeviceName: *name, ..Default::default() };
    // SAFETY: the structure the call reads the name from and writes the rest into; it returns 0 where it did
    let opened = unsafe { D3DKMTOpenAdapterFromGdiDisplayName(&mut o) } == 0;
    opened.then_some(Display(D3DKMT_WAITFORVERTICALBLANKEVENT { hAdapter: o.hAdapter, hDevice: 0, VidPnSourceId: o.VidPnSourceId }))
  }

  /// To its next refresh.
  fn wait(&self) -> Waited {
    let from = Instant::now();
    // SAFETY: a card opened by `open`, and closed only as this is dropped
    match unsafe { D3DKMTWaitForVerticalBlankEvent(&self.0) } {
      STATUS_SUCCESS => Waited::Heard(from.elapsed()),
      STATUS_TIMEOUT => Waited::Unheard,
      _ => Waited::Nothing,
    }
  }
}

impl Drop for Display {
  fn drop(&mut self) {
    // SAFETY: the card `open` opened, closed once
    unsafe {
      D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: self.0.hAdapter });
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// A display that is waited for by `wait` in place of the graphics kernel, and how often it was.
  fn display(wait: impl Fn() -> Waited + Send + 'static) -> (Arc<Waiter>, Arc<AtomicU64>) {
    now(); // (the clock starts)
    let (w, n) = (Arc::new(Waiter::default()), Arc::new(AtomicU64::new(0)));
    let (own, count) = (w.clone(), n.clone());
    let t = std::thread::spawn(move || {
      own.keep(|| {
        count.fetch_add(1, Ordering::SeqCst);
        wait()
      })
    });
    w.thread.set(t.thread().clone()).expect("set once");
    (w, n)
  }

  fn a_refresh() -> Waited {
    let from = Instant::now();
    std::thread::sleep(Duration::from_millis(2));
    Waited::Heard(from.elapsed())
  }

  /// How many waits there are in `ms`.
  fn waits_in(n: &AtomicU64, ms: u64) -> u64 {
    let from = n.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(ms));
    n.load(Ordering::SeqCst) - from
  }

  #[test]
  fn a_display_is_waited_for_while_it_is_drawn_on_and_a_little_longer_and_then_again() {
    let (w, n) = display(a_refresh);
    assert_eq!(waits_in(&n, 60), 0, "nothing drawn yet, and it is waited for");
    for round in 0..2 {
      w.drawn();
      assert!(waits_in(&n, 100) >= 3, "round {round}: drawn on, and not waited for");
      std::thread::sleep(HOLD + Duration::from_millis(150));
      assert_eq!(waits_in(&n, 60), 0, "round {round}: nothing drawn any more, and the thread is still awake");
    }
  }

  #[test]
  fn a_display_that_gives_no_refresh_to_wait_for_keeps_no_processor_busy() {
    for wait in [|| Waited::Nothing, || Waited::Heard(Duration::ZERO)] {
      let (w, n) = display(wait);
      w.drawn();
      let tried = waits_in(&n, 200);
      assert!((1..=30).contains(&tried), "{tried} waits in 200 ms");
    }
  }

  /// The primary display's refreshes are heard, each about as long after the one before as the display says.
  #[test]
  fn the_displays_own_refreshes_are_heard() {
    // SAFETY: no window: the primary display
    let name = name_of(unsafe { MonitorFromWindow(std::ptr::null_mut(), windows_sys::Win32::Graphics::Gdi::MONITOR_DEFAULTTOPRIMARY) });
    let Some(d) = name.as_ref().and_then(Display::open) else { return println!("no display here") };
    if d.wait() == Waited::Nothing {
      return println!("the display is off");
    }
    let from = Instant::now();
    assert!((0..20).all(|_| matches!(d.wait(), Waited::Heard(_))), "a refresh was not heard");
    let each = from.elapsed() / 20;
    assert!((NO_WAIT..Duration::from_millis(45)).contains(&each), "a refresh every {each:?}");
  }
}
