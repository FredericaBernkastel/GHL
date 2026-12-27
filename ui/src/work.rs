//! Work that takes longer than a frame (ui/spec.html, Work in flight): a thread of its own, how
//! far it is, and a way to stop it; and work beside the run for the visuals ([`Aside`]). The only
//! module besides the platform that starts a thread, and that reads a clock for the app.

use std::sync::{
  atomic::{AtomicBool, AtomicU64, Ordering},
  mpsc, Arc, Mutex,
};

/// What a job sees of itself: how far it is, and whether it was asked to stop.
#[derive(Clone, Default)]
pub struct Progress {
  done: Arc<AtomicU64>,
  total: Arc<AtomicU64>,
  stop: Arc<AtomicBool>,
}

impl Progress {
  pub fn set(&self, done: u64, total: u64) {
    self.done.store(done, Ordering::Relaxed);
    self.total.store(total, Ordering::Relaxed);
  }
  pub fn get(&self) -> (u64, u64) {
    (self.done.load(Ordering::Relaxed), self.total.load(Ordering::Relaxed))
  }
  pub fn stopped(&self) -> bool {
    self.stop.load(Ordering::Relaxed)
  }
  pub fn stop(&self) {
    self.stop.store(true, Ordering::Relaxed);
  }
}

/// A job on a thread of its own, and its result once it has one.
pub struct Job<T> {
  rx: mpsc::Receiver<T>,
  pub progress: Progress,
  pub what: String,
  result: Option<T>,
  lost: bool,
  /// its thread is over, whether or not anybody asked for what it made
  over: Arc<AtomicBool>,
}

impl<T: Send + 'static> Job<T> {
  /// `f` on a thread of its own; `wake` is told when it is over, however it ends: a window at rest looks at nothing till then.
  pub fn spawn(wake: &Wake, what: impl Into<String>, f: impl FnOnce(&Progress) -> T + Send + 'static) -> Job<T> {
    let (tx, rx) = mpsc::channel();
    let progress = Progress::default();
    let p = progress.clone();
    let what = what.into();
    let over = Arc::new(AtomicBool::new(false));
    let ends = Over(over.clone(), wake.clone());
    std::thread::Builder::new()
      .name(format!("ghl-ui {what}"))
      .spawn(move || {
        // (dropped after the result is sent, or its sender gone with none)
        let _ends = ends;
        let tx = tx;
        let _ = tx.send(f(&p));
      })
      .expect("a thread for work in flight");
    Job { rx, progress, what, result: None, lost: false, over }
  }

  /// The result, once there is one (taken: a second call gives `None`).
  pub fn poll(&mut self) -> Option<T> {
    if self.result.is_none() {
      match self.rx.try_recv() {
        Ok(v) => self.result = Some(v),
        Err(e) => self.lost = e == mpsc::TryRecvError::Disconnected,
      }
    }
    self.result.take()
  }

  /// Whether the job ended with no result, or with the one already taken ([`Job::poll`]): none
  /// will come.
  pub fn lost(&self) -> bool {
    self.lost
  }

  /// Whether its thread is over, its result taken or not: nobody waits for more of it.
  pub fn over(&self) -> bool {
    self.over.load(Ordering::Acquire)
  }

  /// Wait for the result.
  pub fn wait(mut self) -> Option<T> {
    self.result.take().or_else(|| self.rx.recv().ok())
  }

  /// Wait for it no longer than `most`: [`Job::poll`] then has it, if it came.
  pub fn wait_for(&mut self, most: std::time::Duration) {
    if self.result.is_none() {
      match self.rx.recv_timeout(most) {
        Ok(v) => self.result = Some(v),
        Err(e) => self.lost = e == mpsc::RecvTimeoutError::Disconnected,
      }
    }
  }
}

/// Says that a job's thread is over, and wakes the frames' thread, as it is dropped.
struct Over(Arc<AtomicBool>, Wake);

impl Drop for Over {
  fn drop(&mut self) {
    self.0.store(true, Ordering::Release);
    if let Some(w) = self.1.get() {
      w();
    }
  }
}

/// `f` run, and the seconds it took: for a cost the interface reports (`overlay.cost`), measured on
/// whatever thread runs it.
pub fn timed<T>(f: impl FnOnce() -> T) -> (T, f64) {
  let t = std::time::Instant::now();
  let v = f();
  (v, t.elapsed().as_secs_f64())
}

/// A moment, for the app's measures of time (the app reads no clock of its own).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp(std::time::Instant);

impl Stamp {
  pub fn now() -> Stamp {
    Stamp(std::time::Instant::now())
  }
  /// The moment a thing that carries one says it was made at.
  pub fn of(t: std::time::Instant) -> Stamp {
    Stamp(t)
  }
  /// How long after `earlier` it is (nothing, where it is before it).
  pub fn since(&self, earlier: Stamp) -> std::time::Duration {
    self.0.saturating_duration_since(earlier.0)
  }
  pub fn elapsed(&self) -> std::time::Duration {
    self.0.elapsed()
  }
}

/// Let the thread be for a while (a test that waits for a job).
#[cfg(test)]
pub fn rest(d: std::time::Duration) {
  std::thread::sleep(d);
}

/// `f` over `0..h` in up to `n` parts of rows, each part on a thread of its own, the results in
/// order.
pub fn in_parts<T: Send>(n: usize, h: usize, f: &(dyn Fn(usize, usize) -> T + Sync)) -> Vec<T> {
  let n = n.clamp(1, h.max(1));
  if n == 1 {
    return vec![f(0, h)];
  }
  std::thread::scope(|s| {
    let hs: Vec<_> = (0..n).map(|i| (h * i / n, h * (i + 1) / n)).map(|(a, b)| s.spawn(move || f(a, b))).collect();
    hs.into_iter().map(|t| t.join().expect("a thread of the visuals")).collect()
  })
}

/// The threads the visuals of the cells in view work with beside the run: half the processor's,
/// at most eight, the rest left to the engines.
pub fn aside_threads() -> usize {
  std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 8))
}

/// What wakes the frames' thread when a result beside the run is ready (the platform sets it).
pub type Wake = Arc<std::sync::OnceLock<Arc<dyn Fn() + Send + Sync>>>;

/// Shown to the work of an [`Aside`] by the thread it runs on, and had nowhere else: what asks for it by its signature cannot be
/// called on the session's thread, where a few milliseconds leave the GPU without work and a run without half its generations, nor on
/// the frames'.
pub struct Beside(());

/// How many times as long as its last job took a thread beside the run rests, before it is [free](Aside::free) for more of what
/// comes by itself: its work is a quarter of its time at the most, however much there is to work out.
const RESTS: u32 = 3;

/// Work a fetch hands from the session's thread to a thread of its own: the newest job waits (an
/// older one still waiting is dropped), and the newest result is what the frames carry, so the
/// session's thread never waits for it and the visual is drawn every frame from the last result.
pub struct Aside<J, R> {
  shared: Arc<(Mutex<AsideState<J, R>>, std::sync::Condvar)>,
}

struct AsideState<J, R> {
  job: Option<J>,
  done: Option<Arc<R>>,
  busy: bool,
  quit: bool,
  /// until when it rests from the last job
  rests: Option<std::time::Instant>,
}

impl<J: Send + 'static, R: Send + Sync + 'static> Aside<J, R> {
  pub fn new(name: &str, wake: Wake, work: impl Fn(J, &Beside) -> R + Send + 'static) -> Aside<J, R> {
    let shared = Arc::new((Mutex::new(AsideState { job: None, done: None, busy: false, quit: false, rests: None }), std::sync::Condvar::new()));
    let s = shared.clone();
    std::thread::Builder::new()
      .name(name.into())
      .spawn(move || loop {
        let job = {
          let (m, cv) = &*s;
          let mut g = m.lock().expect("lock poisoned");
          while g.job.is_none() && !g.quit {
            g = cv.wait(g).expect("lock poisoned");
          }
          if g.quit {
            return;
          }
          g.busy = true;
          g.job.take().expect("a job")
        };
        let from = std::time::Instant::now();
        let r = Arc::new(work(job, &Beside(())));
        {
          let mut g = s.0.lock().expect("lock poisoned");
          g.done = Some(r);
          g.busy = false;
          g.rests = Some(std::time::Instant::now() + from.elapsed() * RESTS);
        }
        s.1.notify_all();
        if let Some(w) = wake.get() {
          w();
        }
      })
      .expect("a thread for the visuals");
    Aside { shared }
  }
  /// The newest job, replacing one that waits.
  pub fn give(&self, job: J) {
    let (m, cv) = &*self.shared;
    m.lock().expect("lock poisoned").job = Some(job);
    cv.notify_all();
  }
  /// Wait until it has nothing to do (for a few seconds at the most: its thread may have failed).
  pub fn settle(&self) {
    let (m, cv) = &*self.shared;
    let g = m.lock().expect("lock poisoned");
    drop(cv.wait_timeout_while(g, std::time::Duration::from_secs(5), |g| g.busy || g.job.is_some()).expect("lock poisoned"));
  }
  /// Whether it has nothing to do: a job given now is begun at once.
  pub fn idle(&self) -> bool {
    let g = self.shared.0.lock().expect("lock poisoned");
    !g.busy && g.job.is_none()
  }
  /// Whether it has nothing to do and has rested from the last it did (`RESTS`): asked before more is fetched for it while the
  /// universe runs, so that nothing is read that it has no time for.
  pub fn free(&self) -> bool {
    let g = self.shared.0.lock().expect("lock poisoned");
    !g.busy && g.job.is_none() && g.rests.is_none_or(|t| std::time::Instant::now() >= t)
  }
  /// The newest result.
  pub fn latest(&self) -> Option<Arc<R>> {
    self.shared.0.lock().expect("lock poisoned").done.clone()
  }
}

impl<J, R> Drop for Aside<J, R> {
  fn drop(&mut self) {
    let (m, cv) = &*self.shared;
    if let Ok(mut g) = m.lock() {
      g.quit = true;
    }
    cv.notify_one();
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::time::{Duration, Instant};

  #[test]
  fn a_thread_beside_the_run_is_free_again_once_it_has_rested_three_times_as_long_as_it_worked() {
    let a = Aside::new("a test's", Wake::default(), |d: Duration, _| std::thread::sleep(d));
    assert!(a.free(), "nothing given yet");
    let (from, work) = (Instant::now(), Duration::from_millis(40));
    a.give(work);
    assert!(!a.free() && !a.idle(), "at work");
    a.settle();
    assert!(a.idle() && !a.free(), "done, and resting");
    while !a.free() {
      assert!(from.elapsed() < Duration::from_secs(5), "it rests for ever");
      std::thread::sleep(Duration::from_millis(1));
    }
    assert!(from.elapsed() >= work * (1 + RESTS), "it rested {:?} for {work:?} of work", from.elapsed().saturating_sub(work));
  }
}
