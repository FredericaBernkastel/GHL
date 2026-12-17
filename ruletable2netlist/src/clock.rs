//! The compiler's clock. Its budgets are seconds of the machine's time, read from
//! `std::time::Instant` wherever the platform has a clock.
//!
//! WebAssembly without an operating system (`wasm32-unknown-unknown`) has none: `Instant::now`
//! panics there. Its clock is this module's [`Instant`] instead, which counts the compiler's looks
//! at the clock, each [`TICK`] of time, unless the program that embeds the compiler gives a clock
//! of its own with [`set_clock`] (JavaScript's `performance.now`, say). Every loop that runs
//! against a deadline also ends by itself, so a budget counted in looks cuts the work short at
//! some point and never runs it without end; it is the same on every run.

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub use std::time::Instant;

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub use counted::{set_clock, Instant, TICK};

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod counted {
  use std::ops::{Add, AddAssign, Sub, SubAssign};
  use std::sync::atomic::{AtomicU64, Ordering};
  use std::sync::RwLock;
  use std::time::Duration;

  /// The time a look at the clock stands for while no clock is given: about what a look costs a
  /// compile in a desktop's WebAssembly, so that a budget lasts about as long as asked, within a
  /// few times either way (in ci/wasm-unknown, a compile given 2 s and checked takes about 8 s).
  pub const TICK: Duration = Duration::from_micros(100);

  static LOOKS: AtomicU64 = AtomicU64::new(0);
  static CLOCK: RwLock<Option<fn() -> f64>> = RwLock::new(None);

  /// Read the time from `now` from here on: milliseconds since any fixed start, as JavaScript's
  /// `performance.now` gives them. Set it before compiling; `None` goes back to counting looks.
  pub fn set_clock(now: Option<fn() -> f64>) {
    *CLOCK.write().unwrap_or_else(|e| e.into_inner()) = now;
  }

  /// A point in time: how long after the clock's start.
  #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
  pub struct Instant(Duration);

  impl Instant {
    pub fn now() -> Instant {
      let given = *CLOCK.read().unwrap_or_else(|e| e.into_inner());
      match given {
        Some(now) => Instant(Duration::from_secs_f64(now().max(0.0) / 1000.0)),
        None => {
          let looks = LOOKS.fetch_add(1, Ordering::Relaxed) + 1;
          Instant(Duration::from_nanos((TICK.as_nanos() as u64).saturating_mul(looks)))
        }
      }
    }

    pub fn duration_since(&self, earlier: Instant) -> Duration {
      self.saturating_duration_since(earlier)
    }

    pub fn saturating_duration_since(&self, earlier: Instant) -> Duration {
      self.0.saturating_sub(earlier.0)
    }

    pub fn checked_duration_since(&self, earlier: Instant) -> Option<Duration> {
      self.0.checked_sub(earlier.0)
    }

    pub fn elapsed(&self) -> Duration {
      Instant::now().saturating_duration_since(*self)
    }

    pub fn checked_add(&self, d: Duration) -> Option<Instant> {
      self.0.checked_add(d).map(Instant)
    }

    pub fn checked_sub(&self, d: Duration) -> Option<Instant> {
      self.0.checked_sub(d).map(Instant)
    }
  }

  impl Add<Duration> for Instant {
    type Output = Instant;
    fn add(self, d: Duration) -> Instant {
      Instant(self.0.saturating_add(d))
    }
  }

  impl AddAssign<Duration> for Instant {
    fn add_assign(&mut self, d: Duration) {
      *self = *self + d;
    }
  }

  impl Sub<Duration> for Instant {
    type Output = Instant;
    fn sub(self, d: Duration) -> Instant {
      Instant(self.0.saturating_sub(d))
    }
  }

  impl SubAssign<Duration> for Instant {
    fn sub_assign(&mut self, d: Duration) {
      *self = *self - d;
    }
  }

  impl Sub<Instant> for Instant {
    type Output = Duration;
    fn sub(self, earlier: Instant) -> Duration {
      self.saturating_duration_since(earlier)
    }
  }
}
