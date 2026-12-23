//! How often the visuals' data are fetched (ui/spec.html, Visuals, in general: its cost and its
//! rate). All the visuals together may take [`BUDGET`] of the session's thread a frame. A fetch that
//! costs less than its share is made as often as any is, [`FETCH_EVERY`]; one that costs more is made
//! the less often, so that its share is all it takes; and the fetches due at one frame go one after
//! another over the frames that follow, as far as the budget of each goes.
//!
//! While the universe stands there is nothing to take the thread from: what is due is fetched at once.

use std::time::Duration;

use super::visuals::{Fetch, FETCH_EVERY};

/// What all the visuals together may take of the session's thread a frame.
pub const BUDGET: Duration = Duration::from_micros(300);

/// The longest between two fetches of what costs more than its share: once a second it is made
/// whatever it costs, or what it shows would be of long ago.
pub const SELDOM: Duration = Duration::from_secs(1);

/// How many of its last times a fetch's cost is the middle of: one kept waiting, by the system or by
/// the GPU, says nothing of what the next takes.
const TIMES: usize = 9;

/// What a fetch's turn did of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
  Nothing,
  /// a part of a fetch: asked for what comes at a later cut, or looked for the word to follow
  Part,
  /// the fetch is done: new data
  Fetched,
}

/// A fetch open: the least time between two that its settings leave it, what one takes (the middle of
/// the last [`TIMES`], none before the first), those times, the newest last, what the one begun has so
/// far, and how often it is made.
#[derive(Clone, Copy, Debug)]
struct One {
  fetch: Fetch,
  least: Duration,
  cost: Option<Duration>,
  times: [Duration; TIMES],
  made: usize,
  begun: Duration,
  every: Duration,
}

/// The visuals' fetches as they share the budget: written by the session's thread as it makes them,
/// and by the app where what is open changes.
#[derive(Debug, Default)]
pub struct Pace {
  /// the time between two frames of the session
  frame: Duration,
  open: Vec<One>,
  /// what the fetches of the frame being made have taken so far
  spent: Duration,
}

impl Pace {
  /// The fetches open and the least time between two of each, a frame of the session every `frame`.
  /// What those that stay open cost is known already.
  pub fn open(&mut self, frame: Duration, fetches: &[(Fetch, Duration)]) {
    let same = self.frame == frame && self.open.len() == fetches.len() && self.open.iter().zip(fetches).all(|(o, f)| (o.fetch, o.least) == *f);
    if same {
      return;
    }
    self.frame = frame;
    self.open = fetches
      .iter()
      .map(|&(fetch, least)| match self.open.iter().find(|o| o.fetch == fetch) {
        Some(o) => One { least, ..*o },
        None => One { fetch, least, cost: None, times: [Duration::ZERO; TIMES], made: 0, begun: Duration::ZERO, every: least },
      })
      .collect();
    self.share();
  }

  /// A frame begins: its budget is whole.
  pub fn begin(&mut self) {
    self.spent = Duration::ZERO;
  }

  fn one(&self, f: Fetch) -> Option<&One> {
    self.open.iter().find(|o| o.fetch == f)
  }

  /// The time between two of a fetch while the run moves.
  pub fn every(&self, f: Fetch) -> Duration {
    self.one(f).map_or(FETCH_EVERY, |o| o.every)
  }

  /// Whether a fetch that is due may begin at this frame: the first may, whatever it costs, and one
  /// that fits in what is left of the budget; else it is made at a frame that follows.
  pub fn may(&self, f: Fetch) -> bool {
    self.spent.is_zero() || self.spent + self.one(f).and_then(|o| o.cost).unwrap_or_default() <= BUDGET
  }

  /// The share of the session's thread the fetches open take at the pace they have (a test holds it to
  /// the budget's).
  pub fn share_taken(&self) -> f64 {
    self.open.iter().map(|o| o.cost.unwrap_or_default().as_secs_f64() / o.every.as_secs_f64().max(1e-6)).sum()
  }

  /// What the last fetch took, all its turns together.
  pub fn last(&self, f: Fetch) -> Option<Duration> {
    self.one(f).filter(|o| o.made > 0).map(|o| o.times[(o.made - 1) % TIMES])
  }

  /// A turn of a fetch took `t`, and whether the fetch is done with it.
  pub fn took(&mut self, f: Fetch, t: Duration, did: Did) {
    if did == Did::Nothing {
      return;
    }
    self.spent += t;
    let Some(o) = self.open.iter_mut().find(|o| o.fetch == f) else { return };
    o.begun += t;
    if did == Did::Fetched {
      let took = std::mem::take(&mut o.begun);
      o.times[o.made % TIMES] = took;
      o.made += 1;
      let mut of = o.times;
      let of = &mut of[..o.made.min(TIMES)];
      of.sort_unstable();
      o.cost = Some(of[of.len() / 2]);
      self.share();
    }
  }

  /// The budget shared: each fetch what it needs to be made as often as it may, as long as that is no
  /// more than an equal part of what is left; those that need more, that part each.
  fn share(&mut self) {
    let mut left = BUDGET.as_secs_f64() / self.frame.as_secs_f64().max(1e-6);
    let mut order: Vec<usize> = (0..self.open.len()).collect();
    let need = |o: &One| o.cost.unwrap_or_default().as_secs_f64() / o.least.as_secs_f64().max(1e-6);
    order.sort_by(|&a, &b| need(&self.open[a]).total_cmp(&need(&self.open[b])));
    let n = order.len();
    for (k, i) in order.into_iter().enumerate() {
      let part = left / (n - k) as f64;
      let o = &mut self.open[i];
      let wants = need(o);
      if wants <= part {
        (o.every, left) = (o.least, left - wants);
      } else {
        let every = o.cost.unwrap_or_default().as_secs_f64() / part.max(1e-9);
        o.every = Duration::from_secs_f64(every.min(SELDOM.as_secs_f64())).max(o.least);
        left -= part;
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn ms(v: f64) -> Duration {
    Duration::from_secs_f64(v / 1e3)
  }
  /// A pace whose fetches took what is given, a frame every `frame`.
  fn pace(frame: Duration, costs: &[(Fetch, f64)]) -> Pace {
    let mut p = Pace::default();
    p.open(frame, &costs.iter().map(|c| (c.0, FETCH_EVERY)).collect::<Vec<_>>());
    for &(f, c) in costs {
      p.took(f, ms(c), Did::Fetched);
    }
    p
  }
  /// The share of the thread they take at that pace.
  fn taken(p: &Pace) -> f64 {
    p.open.iter().map(|o| o.cost.unwrap().as_secs_f64() / o.every.as_secs_f64()).sum()
  }

  #[test]
  fn what_costs_little_is_fetched_as_often_as_any_and_the_dear_ones_share_what_is_left() {
    // 500 frames a second: 150 ms of a second's thread; three cheap ones, two dear ones
    let of = [(Fetch::Word, 0.02), (Fetch::View, 0.1), (Fetch::Cells, 2.0), (Fetch::Events, 0.05), (Fetch::Lut, 3.0)];
    let p = pace(ms(2.0), &of);
    for f in [Fetch::Word, Fetch::View, Fetch::Events] {
      assert_eq!(p.every(f), FETCH_EVERY, "{f:?}");
    }
    let (a, b) = (p.every(Fetch::Cells).as_secs_f64(), p.every(Fetch::Lut).as_secs_f64());
    assert!(a > FETCH_EVERY.as_secs_f64() && (b / a - 1.5).abs() < 0.01, "as much of the thread each: {a} and {b}");
    assert!((taken(&p) - 0.15).abs() < 0.001, "the whole budget, no more: {}", taken(&p));
    // the same at 60 frames a second, of a budget eight times as small
    let p = pace(ms(1000.0 / 60.0), &of);
    assert!(taken(&p) <= 0.0181 && p.every(Fetch::Word) == FETCH_EVERY, "{}", taken(&p));
    assert!(p.every(Fetch::Cells) > ms(200.0));
    // and with nothing dear, all of them at the full rate
    let p = pace(ms(2.0), &of[..2]);
    assert!(p.open.iter().all(|o| o.every == FETCH_EVERY));
  }

  #[test]
  fn a_fetch_is_made_once_a_second_whatever_it_costs_and_never_more_often_than_it_is_set_to() {
    let p = pace(ms(2.0), &[(Fetch::View, 900.0)]);
    assert_eq!(p.every(Fetch::View), SELDOM);
    let mut p = pace(ms(2.0), &[(Fetch::View, 0.01), (Fetch::Word, 0.01)]);
    p.open(ms(2.0), &[(Fetch::View, ms(500.0)), (Fetch::Word, FETCH_EVERY)]);
    assert_eq!((p.every(Fetch::View), p.every(Fetch::Word)), (ms(500.0), FETCH_EVERY));
    assert_eq!(p.last(Fetch::View), Some(ms(0.01)), "what it costs is known still");
    assert_eq!(p.every(Fetch::Cells), FETCH_EVERY, "one not open yet");
  }

  #[test]
  fn a_fetch_kept_waiting_once_goes_on_as_often_and_one_that_grew_dear_does_not() {
    let mut p = pace(ms(1000.0 / 60.0), &[(Fetch::Word, 0.03), (Fetch::View, 1.0), (Fetch::Cells, 1.0)]);
    for t in [0.03, 0.04, 20.0, 0.03, 0.5, 0.05, 3.0, 0.03] {
      p.took(Fetch::Word, ms(t), Did::Fetched);
    }
    assert_eq!(p.every(Fetch::Word), FETCH_EVERY);
    for _ in 0..TIMES {
      p.took(Fetch::Word, ms(3.0), Did::Fetched);
    }
    assert!(p.every(Fetch::Word) > ms(200.0), "{:?}", p.every(Fetch::Word));
  }

  #[test]
  fn fetches_due_at_one_frame_are_spread_over_those_that_follow() {
    let mut p = pace(ms(2.0), &[(Fetch::Word, 0.2), (Fetch::View, 0.2), (Fetch::Events, 0.05)]);
    p.begin();
    assert!(p.may(Fetch::Word));
    p.took(Fetch::Word, ms(0.2), Did::Fetched);
    assert!(!p.may(Fetch::View) && p.may(Fetch::Events), "one that fits in what is left is made, one that does not waits");
    p.begin();
    assert!(p.may(Fetch::View), "the next frame's first");
    // a fetch in two turns costs both
    p.took(Fetch::View, ms(0.3), Did::Part);
    p.took(Fetch::View, ms(0.1), Did::Fetched);
    assert_eq!(p.last(Fetch::View), Some(ms(0.4)));
    // a turn that did nothing costs nothing
    p.begin();
    p.took(Fetch::Word, ms(5.0), Did::Nothing);
    assert!(p.may(Fetch::View) && p.last(Fetch::Word) == Some(ms(0.2)));
  }
}
