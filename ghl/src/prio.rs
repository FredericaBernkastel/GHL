//! Threads' priorities. A session's thread runs above the others' ([`crate::live::Priority`]; by
//! default above normal and in the multimedia class scheduler, below), so that where every core is
//! busy (a build beside the display, another program) its frames wait for no other thread of the
//! machine at normal priority: with four busy threads of normal
//! priority on four cores the session's thread waited a scheduler's quantum, some 30 ms, for every
//! frame (research/logs/2026-12-08/contention). The threads a stride waits for (plain cells' and
//! the recursion's workers, the brute force's, the sides of a duel, the watch that ends a stride at
//! its deadline) are given the priority of the thread they work for ([`Inherit`], [`scope`]); the challengers of
//! a chase run below normal ([`crate::chase`]), so that they wait, not the frames.
//!
//! On Windows these are the thread priorities of the process's class (`SetThreadPriority`); on
//! Linux a thread's niceness, which an unprivileged thread can only raise: there a raise does
//! nothing, and a thread made by another starts with its niceness already.
//!
//! On Windows a thread can also join the multimedia class scheduler's task "Games" ([`Mmcss`]),
//! which runs it in the realtime range for most of each of the scheduler's periods; the threads
//! it makes in a [`scope`], and the watch of its deadlines, join it too, each on its own thread.
//!
//! A session may cap its threads that run raised at once, its own included
//! ([`crate::live::RaisedCap`], off unless asked for): its pools are then sized to the places left
//! ([`pool`]), and a thread made past them runs at normal priority ([`Places`]).

use std::cell::Cell;

/// A thread priority, on Windows' scale: -1 below normal, 0 normal, 1 above normal, 15 time
/// critical.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Level(i32);

pub(crate) const BELOW_NORMAL: Level = Level(-1);
pub(crate) const NORMAL: Level = Level(0);
pub(crate) const ABOVE_NORMAL: Level = Level(1);
pub(crate) const TIME_CRITICAL: Level = Level(15);

// the priority the calling thread had when it joined the multimedia class scheduler, while it is
// in it: what its threads are given by their handles before they join it themselves
thread_local!(static MMCSS_BASE: Cell<Option<i32>> = const { Cell::new(None) });

/// Set the calling thread's priority (where the system allows it; see the module's notes).
pub(crate) fn set_current(level: Level) {
  #[cfg(windows)]
  {
    os::SetThreadPriority(os::GetCurrentThread(), level.0);
  }
  #[cfg(all(unix, not(target_os = "macos")))]
  {
    // (a thread's own niceness, which only grows: below normal once per thread)
    thread_local!(static NICE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    if level.0 < 0 && !NICE.with(|n| n.replace(true)) {
      os::nice(5);
    }
  }
  #[cfg(not(any(windows, all(unix, not(target_os = "macos")))))]
  let _ = level;
}

/// The calling thread's priority (normal where the system tells none; in the multimedia class
/// scheduler, the one it had when it joined).
pub(crate) fn current() -> Level {
  #[cfg(windows)]
  {
    if let Some(p) = MMCSS_BASE.get() {
      return Level(p);
    }
    // (THREAD_PRIORITY_ERROR_RETURN: none told)
    let p = os::GetThreadPriority(os::GetCurrentThread());
    Level(if p == 0x7FFF_FFFF { 0 } else { p })
  }
  #[cfg(not(windows))]
  {
    Level(0)
  }
}

/// Set the priority of a thread just made, by its handle, from the thread that made it: before it
/// first runs where every core is busy ([`Inherit`]).
pub(crate) fn set_thread<T>(thread: &std::thread::JoinHandle<T>, level: Level) {
  #[cfg(windows)]
  {
    use std::os::windows::io::AsRawHandle;
    os::SetThreadPriority(thread.as_raw_handle() as isize, level.0);
  }
  #[cfg(not(windows))]
  let _ = (thread, level);
}

/// Set the priority of a thread by its handle (Windows; elsewhere nothing).
#[cfg(windows)]
pub(crate) fn set_handle(handle: isize, level: Level) {
  os::SetThreadPriority(handle, level.0);
}

/// The priority of a thread by its handle (which has to be a live one of this process).
#[cfg(all(test, windows))]
pub(crate) fn of_handle(handle: isize) -> Level {
  Level(os::GetThreadPriority(handle))
}

/// The calling thread's priority, to give to the threads that work for it: taken where they are
/// made and given to each by its handle by the thread that made it, at once ([`Inherit::give`]).
/// A thread on Windows begins at normal priority whoever made it, and where every core is busy at
/// normal priority it waits a quantum or more before it first runs: a raise of its own as the
/// first thing it does came that late (a copy of 10 to 50 MB on three helpers held frames for 26
/// to 415 ms, research/logs/2026-12-08/reclaim-keep). On Linux a thread begins with its maker's
/// niceness, and this does nothing.
/// A thread of one in the multimedia class scheduler joins it as well, on its own thread when it
/// first runs ([`Inherit::take_up`]); until then it has the priority its maker had before joining.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Inherit {
  level: Option<i32>,
  mmcss: bool,
}

impl Inherit {
  /// The calling thread's priority.
  pub(crate) fn here() -> Inherit {
    #[cfg(windows)]
    {
      if let Some(p) = MMCSS_BASE.get() {
        return Inherit { level: (p != 0).then_some(p), mmcss: true };
      }
      // (THREAD_PRIORITY_ERROR_RETURN: none to give)
      let p = os::GetThreadPriority(os::GetCurrentThread());
      Inherit { level: (p != 0x7FFF_FFFF && p != 0).then_some(p), mmcss: false }
    }
    #[cfg(not(windows))]
    {
      Inherit { level: None, mmcss: false }
    }
  }

  /// Give the priority taken to a thread just made, by its handle, from the thread that made it:
  /// before the new thread first runs, where every core is busy.
  pub(crate) fn give<T>(self, thread: &std::thread::JoinHandle<T>) {
    #[cfg(windows)]
    if let Some(p) = self.level {
      use std::os::windows::io::AsRawHandle;
      os::SetThreadPriority(thread.as_raw_handle() as isize, p);
    }
    #[cfg(not(windows))]
    let _ = thread;
  }

  /// On the thread made: join the multimedia class scheduler if its maker is in it, for as long as
  /// what is returned lives.
  pub(crate) fn take_up(self) -> Option<Mmcss> {
    if self.mmcss {
      Mmcss::join()
    } else {
      None
    }
  }

  /// Above normal priority, or in the multimedia class scheduler: a thread made with it takes a
  /// place among its session's raised threads, where the session caps them ([`Places`]).
  fn raised(self) -> bool {
    self.mmcss || self.level.is_some_and(|p| p > 0)
  }

  /// Normal priority, outside the scheduler: what a thread past the cap is made with.
  const NORMAL: Inherit = Inherit { level: None, mmcss: false };
}

/// The calling thread in the multimedia class scheduler's task "Games" while this lives
/// (`AvSetMmThreadCharacteristicsW`, Windows; no rights needed): the scheduler runs it in the
/// realtime range, above every thread of normal programs, for most of each of its periods
/// (`SystemResponsiveness` in the registry leaves the rest, a fifth by default, to the others), and
/// below them for the rest of a period once it used its share. A thread made by it in a [`scope`]
/// joins as well ([`Inherit`]). It leaves when this is dropped, on the same thread.
pub(crate) struct Mmcss {
  #[cfg(windows)]
  handle: isize,
  /// what the thread's note of its base was before it joined
  was: Option<i32>,
  // (left on the thread that joined)
  thread: std::marker::PhantomData<*const ()>,
}

impl Mmcss {
  /// Join, at the priority the thread has now as its base; `None` where the scheduler refuses (its
  /// reason is printed once to standard error) or there is none.
  pub(crate) fn join() -> Option<Mmcss> {
    #[cfg(windows)]
    {
      let base = current().0;
      let task: Vec<u16> = "Games\0".encode_utf16().collect();
      let mut index = 0u32;
      // SAFETY: a NUL-terminated UTF-16 task name and a u32 the call writes the task's index to
      let handle = unsafe { os::AvSetMmThreadCharacteristicsW(task.as_ptr(), &mut index) };
      if handle == 0 {
        static TOLD: std::sync::Once = std::sync::Once::new();
        let error = std::io::Error::last_os_error();
        TOLD.call_once(|| eprintln!("ghl: a thread could not join the multimedia class scheduler's task \"Games\" ({error}); it keeps its priority"));
        return None;
      }
      let was = MMCSS_BASE.replace(Some(base));
      Some(Mmcss { handle, was, thread: std::marker::PhantomData })
    }
    #[cfg(not(windows))]
    {
      None
    }
  }
}

impl Drop for Mmcss {
  fn drop(&mut self) {
    #[cfg(windows)]
    {
      // SAFETY: the handle AvSetMmThreadCharacteristicsW gave this thread, given back once
      unsafe { os::AvRevertMmThreadCharacteristics(self.handle) };
    }
    MMCSS_BASE.set(self.was);
  }
}

/// One fewer than the machine's logical processors, one at the least: the places of
/// [`crate::live::RaisedCap::LeaveOne`].
pub(crate) fn leave_one() -> usize {
  std::thread::available_parallelism().map_or(1, |n| n.get()).saturating_sub(1).max(1)
}

/// `GHL_RAISED_CAP`, where it is set, in the place of every session's cap, for runs that compare
/// them: `none` (or `off`), `leave-one`, or a number of places. `None` where it is not set (or
/// names none of these).
pub(crate) fn cap_override() -> Option<crate::live::RaisedCap> {
  use crate::live::RaisedCap;
  static CAP: std::sync::OnceLock<Option<RaisedCap>> = std::sync::OnceLock::new();
  *CAP.get_or_init(|| match std::env::var("GHL_RAISED_CAP").ok()?.trim() {
    "none" | "off" => Some(RaisedCap::Off),
    "leave-one" => Some(RaisedCap::LeaveOne),
    n => n.parse().ok().map(RaisedCap::Places),
  })
}

/// The places among a session's threads that run raised (above normal priority, or in the
/// multimedia class scheduler), its own among them, where the session caps them
/// ([`crate::live::RaisedCap`]): how many it has, and how many are taken. A pool made by a thread
/// that holds a place is as large as the places left ([`pool`]); a thread that finds none left
/// runs at normal priority, outside the scheduler ([`Scope::spawn`]). Counted per session, so that
/// sessions side by side (a test's) do not take each other's; threads raised outside a session, or
/// by a session without a cap, are not counted. The watch of a stride's deadline and the freeing
/// thread take no place: they sleep but for moments.
pub(crate) struct Places {
  taken: std::sync::atomic::AtomicUsize,
  cap: usize,
}

// the places of the session whose raised thread the calling thread is, while it holds one
thread_local!(static PLACES: std::cell::RefCell<Option<std::sync::Arc<Places>>> = const { std::cell::RefCell::new(None) });

/// The places of the session the calling thread holds one of, if it does.
fn places() -> Option<std::sync::Arc<Places>> {
  PLACES.with(|p| p.borrow().clone())
}

/// A place among a session's raised threads ([`Places`]), held by the calling thread while this
/// lives.
pub(crate) struct Raised {
  places: std::sync::Arc<Places>,
  was: Option<std::sync::Arc<Places>>,
  thread: std::marker::PhantomData<*const ()>,
}

impl Raised {
  /// A session's thread holds the first of its `cap` places (one at the least).
  pub(crate) fn hold(cap: usize) -> Raised {
    Raised::enter(std::sync::Arc::new(Places { taken: std::sync::atomic::AtomicUsize::new(1), cap: cap.max(1) }))
  }
  /// The calling thread holds a place taken for it.
  fn enter(places: std::sync::Arc<Places>) -> Raised {
    let was = PLACES.with(|p| p.replace(Some(places.clone())));
    Raised { places, was, thread: std::marker::PhantomData }
  }
}

impl Drop for Raised {
  fn drop(&mut self) {
    self.places.taken.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    let was = self.was.take();
    PLACES.with(|p| *p.borrow_mut() = was);
  }
}

/// A place taken for a thread not running yet, which holds it ([`Ticket::enter`]) on its own
/// thread; given back if it never does.
pub(crate) struct Ticket(Option<std::sync::Arc<Places>>);

impl Ticket {
  /// A place of `places`, if one is left: taken by the thread that makes a raised thread, for it.
  fn take(places: &std::sync::Arc<Places>) -> Option<Ticket> {
    use std::sync::atomic::Ordering::SeqCst;
    places.taken.try_update(SeqCst, SeqCst, |n| (n < places.cap).then_some(n + 1)).ok().map(|_| Ticket(Some(places.clone())))
  }
  fn enter(mut self) -> Raised {
    Raised::enter(self.0.take().expect("a ticket's place"))
  }
}

impl Drop for Ticket {
  fn drop(&mut self) {
    if let Some(p) = self.0.take() {
      p.taken.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
  }
}

/// How many threads, the calling one among them, a pool made by the calling thread should have
/// when it would like `wanted`: as many where the calling thread holds no place among a session's
/// raised threads, else one more than the places left. The pools whose threads wait for one
/// another (a spinning barrier between generations) would else have one at normal priority, which
/// every other waits for where all cores are busy.
pub(crate) fn pool(wanted: usize) -> usize {
  match places() {
    None => wanted,
    Some(p) => wanted.min(1 + p.cap.saturating_sub(p.taken.load(std::sync::atomic::Ordering::SeqCst))).max(1),
  }
}

/// Like [`std::thread::scope`], but each thread spawned is given its maker's priority by its handle
/// as soon as it is made ([`Inherit::give`]), before it first runs, which the scoped threads of the
/// standard library cannot be (their handles are not to be had). The threads are made with
/// [`std::thread::Builder::spawn`] and joined before the scope ends, whether its body returns or
/// panics, so that what they borrow outlives them; a thread's panic is its handle's `join`, or the
/// scope's own panic where nobody joined it.
pub(crate) fn scope<'env, F, T>(f: F) -> T
where
  F: for<'scope> FnOnce(&'scope Scope<'scope, 'env>) -> T,
{
  let scope = Scope { inherit: Inherit::here(), places: places(), jobs: std::sync::Mutex::new(Vec::new()), scope: std::marker::PhantomData, env: std::marker::PhantomData };
  let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&scope)));
  // every thread joined, before anything they borrow goes (the body's panic included)
  let unjoined_panic = scope.join_all();
  match out {
    Err(e) => std::panic::resume_unwind(e),
    Ok(_) if unjoined_panic => panic!("a thread of a scope panicked"),
    Ok(v) => v,
  }
}

/// What a thread of a [`Scope`] did: running, done, panicked, or its outcome taken by `join`.
const RUNNING: u8 = 0;
const DONE: u8 = 1;
const PANICKED: u8 = 2;
const TAKEN: u8 = 3;

type Job = (std::sync::Arc<std::sync::Mutex<Option<std::thread::JoinHandle<()>>>>, std::sync::Arc<std::sync::atomic::AtomicU8>);

/// The scope of [`scope`].
pub(crate) struct Scope<'scope, 'env: 'scope> {
  inherit: Inherit,
  /// the places of the session whose raised thread made the scope, if it holds one
  places: Option<std::sync::Arc<Places>>,
  jobs: std::sync::Mutex<Vec<Job>>,
  scope: std::marker::PhantomData<&'scope mut &'scope ()>,
  env: std::marker::PhantomData<&'env mut &'env ()>,
}

impl<'scope> Scope<'scope, '_> {
  /// Run `f` on a thread of its own, at the priority of the thread that made the scope: raised if
  /// a place among its session's raised threads is left for it ([`Places`]), else at normal priority
  /// (a maker raised outside a session, or by one without a cap, gives its priority as it is).
  pub(crate) fn spawn<F, T>(&'scope self, f: F) -> Spawned<'scope, T>
  where
    F: FnOnce() -> T + Send + 'scope,
    T: Send + 'scope,
  {
    use std::sync::{atomic::Ordering::SeqCst, Arc, Mutex};
    let result: Arc<Mutex<Option<T>>> = Arc::new(Mutex::new(None));
    let state = Arc::new(std::sync::atomic::AtomicU8::new(RUNNING));
    let counted = self.places.as_ref().filter(|_| self.inherit.raised());
    let ticket = counted.and_then(Ticket::take);
    let inherit = if counted.is_some() && ticket.is_none() { Inherit::NORMAL } else { self.inherit };
    let (r, s) = (result.clone(), state.clone());
    let run: Box<dyn FnOnce() + Send + 'scope> = Box::new(move || {
      let _place = ticket.map(Ticket::enter);
      let _mmcss = inherit.take_up();
      match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(v) => {
          *r.lock().unwrap_or_else(|e| e.into_inner()) = Some(v);
          s.store(DONE, SeqCst);
        }
        Err(_) => s.store(PANICKED, SeqCst),
      }
    });
    // SAFETY: the thread is joined before `'scope` ends: by its handle's `join`, else by `scope`
    // when its body returns or panics (`Scope::join_all`), so that nothing it borrows goes first
    let run: Box<dyn FnOnce() + Send + 'static> = unsafe { std::mem::transmute::<Box<dyn FnOnce() + Send + 'scope>, Box<dyn FnOnce() + Send + 'static>>(run) };
    let handle = std::thread::Builder::new().spawn(run).expect("a thread of a scope");
    inherit.give(&handle);
    let handle = Arc::new(Mutex::new(Some(handle)));
    self.jobs.lock().expect("the scope's threads").push((handle.clone(), state.clone()));
    Spawned { handle, state, result, scope: std::marker::PhantomData }
  }

  /// Join every thread not joined yet; whether one of those panicked.
  fn join_all(&self) -> bool {
    let jobs = std::mem::take(&mut *self.jobs.lock().unwrap_or_else(|e| e.into_inner()));
    let mut panicked = false;
    for (handle, state) in jobs {
      if let Some(h) = handle.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = h.join();
      }
      panicked |= state.load(std::sync::atomic::Ordering::SeqCst) == PANICKED;
    }
    panicked
  }
}

/// A thread of a [`Scope`], to join.
pub(crate) struct Spawned<'scope, T> {
  handle: std::sync::Arc<std::sync::Mutex<Option<std::thread::JoinHandle<()>>>>,
  state: std::sync::Arc<std::sync::atomic::AtomicU8>,
  result: std::sync::Arc<std::sync::Mutex<Option<T>>>,
  scope: std::marker::PhantomData<&'scope ()>,
}

impl<T> Spawned<'_, T> {
  /// Wait for the thread: what it returned, or `Err` if it panicked.
  pub(crate) fn join(self) -> std::thread::Result<T> {
    use std::sync::atomic::Ordering::SeqCst;
    if let Some(h) = self.handle.lock().unwrap_or_else(|e| e.into_inner()).take() {
      let _ = h.join();
    }
    let state = self.state.swap(TAKEN, SeqCst);
    match self.result.lock().unwrap_or_else(|e| e.into_inner()).take() {
      Some(v) if state == DONE => Ok(v),
      _ => Err(Box::new("a thread of a scope panicked")),
    }
  }
}

/// The system's calls for a thread's priority. They are declared safe: none of them reads or
/// writes memory through an argument, a handle that is no thread's is refused with an error, and
/// a failure leaves the priority as it was.
#[cfg(windows)]
mod os {
  // SAFETY: the signatures are kernel32's (`HANDLE` is pointer-sized, `int` and `BOOL` 32 bits)
  unsafe extern "system" {
    pub safe fn GetCurrentThread() -> isize;
    pub safe fn GetThreadPriority(thread: isize) -> i32;
    pub safe fn SetThreadPriority(thread: isize, priority: i32) -> i32;
  }
  // SAFETY: the signatures are avrt's (`LPCWSTR` and `LPDWORD` pointers, `HANDLE` pointer-sized,
  // `BOOL` 32 bits); linked by name from avrt.dll, which every Windows since Vista has
  #[link(name = "avrt", kind = "raw-dylib")]
  unsafe extern "system" {
    pub fn AvSetMmThreadCharacteristicsW(task: *const u16, index: *mut u32) -> isize;
    pub fn AvRevertMmThreadCharacteristics(handle: isize) -> i32;
  }
}
#[cfg(all(unix, not(target_os = "macos")))]
mod os {
  // SAFETY: the signature is libc's
  unsafe extern "C" {
    pub safe fn nice(inc: i32) -> i32;
  }
}

#[cfg(test)]
mod tests {
  /// One test at a time of those that make raised threads.
  static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

  /// A session that leaves one processor runs one fewer raised threads than processors at once, its
  /// own included: its thread makes a pool as large as the places left, threads made past them run
  /// at normal priority, a thread raised outside a session is not counted, and every place is given
  /// back.
  #[cfg(windows)]
  #[test]
  fn a_sessions_raised_threads_keep_to_one_fewer_than_the_processors() {
    use std::sync::atomic::Ordering::SeqCst;
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let cap = super::leave_one();
    std::thread::spawn(move || {
      super::set_current(super::ABOVE_NORMAL);
      // a raised thread outside a session: no place, no cap
      assert!(super::places().is_none());
      assert_eq!(super::pool(cap + 4), cap + 4);
      // as a session's thread does
      let place = super::Raised::hold(cap);
      let places = super::places().expect("the session's places");
      assert_eq!(super::pool(cap + 4), cap, "the pool of a session's thread");
      // more threads than places, all alive at once
      let n = cap + 1;
      let all = std::sync::Barrier::new(n);
      let seen: Vec<(bool, super::Level)> = super::scope(|sc| {
        let hs: Vec<_> = (0..n)
          .map(|_| {
            let all = &all;
            sc.spawn(move || {
              all.wait();
              // (the maker gives the priority right after the thread is made: a moment later it holds)
              std::thread::sleep(std::time::Duration::from_millis(20));
              (super::places().is_some(), super::current())
            })
          })
          .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
      });
      let placed: Vec<_> = seen.iter().filter(|s| s.0).collect();
      assert_eq!(placed.len(), cap - 1, "threads that found a place: {seen:?}");
      assert!(placed.iter().all(|s| s.1 == super::ABOVE_NORMAL), "{seen:?}");
      assert!(seen.iter().filter(|s| !s.0).all(|s| s.1 == super::Level(0)), "threads past the cap run at normal priority: {seen:?}");
      assert_eq!(places.taken.load(SeqCst), 1, "the pool's places given back");
      // a thread at normal priority holds no place: its pool is as large as it likes
      assert_eq!(std::thread::spawn(|| super::pool(64)).join().unwrap(), 64);
      drop(place);
      assert_eq!(places.taken.load(SeqCst), 0, "the session's place given back");
      assert!(super::places().is_none());
    })
    .join()
    .unwrap();
  }

  /// A scope's threads borrow what outlives the scope and are joined before it ends; `join` gives
  /// what a thread returned or that it panicked, and a panic nobody joined is the scope's. A thread
  /// made by one above normal priority runs above normal (given by its handle by its maker).
  #[test]
  fn a_scope_joins_its_threads_and_gives_them_their_makers_priority() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut v = vec![0u32; 4];
    super::scope(|sc| {
      for (i, x) in v.iter_mut().enumerate() {
        sc.spawn(move || *x = i as u32 * 2);
      }
    });
    assert_eq!(v, [0, 2, 4, 6]);
    let (a, b) = super::scope(|sc| {
      let a = sc.spawn(|| 7);
      let b = sc.spawn(|| -> u32 { panic!("a thread's panic, joined") });
      (a.join().unwrap(), b.join().is_err())
    });
    assert_eq!((a, b), (7, true));
    let unjoined = std::panic::catch_unwind(|| {
      super::scope(|sc| {
        sc.spawn(|| panic!("a thread's panic, not joined"));
      })
    });
    assert!(unjoined.is_err(), "a panic nobody joined is the scope's");
    #[cfg(windows)]
    std::thread::spawn(|| {
      super::set_current(super::ABOVE_NORMAL);
      let seen = super::scope(|sc| {
        sc.spawn(|| {
          // (the maker gives the priority right after the thread is made: a moment later it holds)
          std::thread::sleep(std::time::Duration::from_millis(20));
          super::current()
        })
        .join()
        .unwrap()
      });
      assert_eq!(seen, super::ABOVE_NORMAL, "the thread's priority");
    })
    .join()
    .unwrap();
  }

  /// A time-critical thread's threads are time critical. A thread in the multimedia class
  /// scheduler keeps its priority before it joined as its base, its threads join it too, and it
  /// leaves when the guard goes (where the scheduler refuses, nothing changes).
  #[cfg(windows)]
  #[test]
  fn threads_follow_their_maker_to_time_critical_and_into_the_multimedia_scheduler() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    std::thread::spawn(|| {
      super::set_current(super::TIME_CRITICAL);
      let seen = super::scope(|sc| sc.spawn(super::current).join().unwrap());
      assert_eq!(seen, super::TIME_CRITICAL);
    })
    .join()
    .unwrap();
    std::thread::spawn(|| {
      super::set_current(super::ABOVE_NORMAL);
      let Some(games) = super::Mmcss::join() else { return };
      let told = super::os::GetThreadPriority(super::os::GetCurrentThread());
      println!("GetThreadPriority in the multimedia class scheduler: {told}");
      assert_eq!(super::current(), super::ABOVE_NORMAL);
      let (level, joined) = super::scope(|sc| sc.spawn(|| (super::current(), super::MMCSS_BASE.get().is_some())).join().unwrap());
      assert_eq!((level, joined), (super::ABOVE_NORMAL, true), "a thread of the scope joined");
      drop(games);
      assert_eq!(super::MMCSS_BASE.get(), None);
      assert!(!super::Inherit::here().mmcss);
    })
    .join()
    .unwrap();
  }
}
