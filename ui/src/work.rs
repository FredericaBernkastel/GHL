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
}

impl<T: Send + 'static> Job<T> {
  pub fn spawn(what: impl Into<String>, f: impl FnOnce(&Progress) -> T + Send + 'static) -> Job<T> {
    let (tx, rx) = mpsc::channel();
    let progress = Progress::default();
    let p = progress.clone();
    let what = what.into();
    std::thread::Builder::new()
      .name(format!("ghl-ui {what}"))
      .spawn(move || {
        let _ = tx.send(f(&p));
      })
      .expect("a thread for work in flight");
    Job { rx, progress, what, result: None, lost: false }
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

  /// Wait for the result.
  pub fn wait(mut self) -> Option<T> {
    self.result.take().or_else(|| self.rx.recv().ok())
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
}

impl<J: Send + 'static, R: Send + Sync + 'static> Aside<J, R> {
  pub fn new(name: &str, wake: Wake, work: impl Fn(J) -> R + Send + 'static) -> Aside<J, R> {
    let shared = Arc::new((Mutex::new(AsideState { job: None, done: None, busy: false, quit: false }), std::sync::Condvar::new()));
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
        let r = Arc::new(work(job));
        {
          let mut g = s.0.lock().expect("lock poisoned");
          g.done = Some(r);
          g.busy = false;
        }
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
    cv.notify_one();
  }
  /// Whether it has nothing to do: a job given now is begun at once.
  pub fn idle(&self) -> bool {
    let g = self.shared.0.lock().expect("lock poisoned");
    !g.busy && g.job.is_none()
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
