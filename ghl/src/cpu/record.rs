//! One step of the depth-first recursion, recorded window by window as it runs
//! ([`crate::Universe::record_next_step`], [`crate::inspect::StepRecord`]).
//!
//! The recursion's own path ([`Engine::result_fast`]) counts its misses and nothing else: a counter
//! at every window asked for would cost it a tenth of its time. A step that is to be recorded goes
//! through [`Engine::result_recorded`] instead, the same recursion over the same memo with the
//! place and the time of every window at hand, and every other step pays nothing for it. The two
//! ask for the same windows in the same order and memoize the same results.

use std::{
  sync::Arc,
  time::{Duration, Instant},
};

use super::hl::{node_hash, Engine};
use crate::{
  inspect::{Answer, Ask, StepLevel, StepRecord, Windows, STEP_ASKS, STEP_WINDOWS},
  tile::NONE,
};

/// A step being recorded, or a record asked for and not begun.
#[derive(Default)]
pub(crate) struct Recorder {
  /// the step it is of: its padded root (level and ID), its length (log2), and the engine's count of
  /// reclaims, which renumber the nodes. A step taken again after it was given up is the same step
  /// and goes on with its record; any other begins it anew
  of: Option<(usize, u32, usize, u64)>,
  /// per level, a bit a node: the step asked for its result
  seen: Vec<Vec<u64>>,
  record: StepRecord,
  /// the step is given up at this time
  until: Option<Instant>,
}

impl Recorder {
  /// Node `(l, id)` is asked for: whether the step asked for it before.
  fn seen(&mut self, l: usize, id: u32) -> bool {
    if self.seen.len() <= l {
      self.seen.resize_with(l + 1, Vec::new);
    }
    let bits = &mut self.seen[l];
    let w = (id >> 6) as usize;
    if bits.len() <= w {
      bits.resize((w + 1).max(2 * bits.len()), 0);
    }
    let before = bits[w] >> (id & 63) & 1 == 1;
    bits[w] |= 1 << (id & 63);
    before
  }

  fn level(&mut self, l: usize) -> &mut StepLevel {
    let levels = &mut self.record.levels;
    while levels.len() <= l {
      levels.push(StepLevel { level: levels.len() as u32, ..Default::default() });
    }
    &mut levels[l]
  }

  fn answer(&mut self, at: &At, answer: Answer) {
    let n = self.level(at.l);
    *match answer {
      Answer::Found => &mut n.found,
      Answer::Again => &mut n.again,
      Answer::Made => &mut n.made,
      Answer::Computed => &mut n.computed,
    } += 1;
    if self.record.asks.len() < STEP_ASKS {
      let (x, y) = at.corner();
      self.record.asks.push(Ask { x, y, t: at.t, id: at.id, level: at.l as u8, answer });
    } else {
      self.record.asks_left_out += 1;
    }
  }

  fn late(&self) -> bool {
    self.until.is_some_and(|t| Instant::now() >= t)
  }
}

/// A window the step asks for: its level and node, its corner, and the generations into the step it
/// begins at. (Wide numbers: a root padded past level 62 has its corner outside the coordinates.)
struct At {
  l: usize,
  id: u32,
  x: i128,
  y: i128,
  t: u64,
}

impl At {
  fn corner(&self) -> (i64, i64) {
    let within = |v: i128| v.clamp(i64::MIN as i128, i64::MAX as i128) as i64;
    (within(self.x), within(self.y))
  }
}

impl Engine {
  /// Record the next step the depth-first recursion takes, in place of one asked for before that did
  /// not begin.
  pub(crate) fn record_next(&mut self) {
    if self.recorder.is_none() {
      self.recorder = Some(Box::default());
    }
  }
  /// Record no step after all.
  pub(crate) fn record_none(&mut self) {
    self.recorder = None;
  }
  /// Whether the next step is recorded: it takes longer, and one thread.
  pub(crate) fn recording(&self) -> bool {
    self.recorder.is_some() && !self.record_held
  }
  /// Record no step while `held` (the recursion runs beside others, which its time is measured
  /// against); what was asked for waits.
  pub(crate) fn hold_record(&mut self, held: bool) {
    self.record_held = held;
  }
  /// The generation the next step begins at, for its record.
  pub(crate) fn begins_at(&mut self, generation: u64) {
    self.at = generation;
  }
  /// The last step recorded.
  pub(crate) fn recorded(&self) -> Option<Arc<StepRecord>> {
    self.recorded.clone()
  }
  /// The state was edited: the last step recorded is not of its course.
  pub(crate) fn forget_record(&mut self) {
    self.recorded = None;
  }

  /// Take the step of `2^k` generations from `(root, level)` at `(ox, oy)` for its record alone:
  /// the caller keeps its root, the results stay in the memo. `None` when it was not done `within`
  /// that time, or outgrew the node budget or the memory.
  pub(crate) fn rehearse(&mut self, root: u32, level: usize, ox: i64, oy: i64, min_level: usize, within: Duration) -> Option<Arc<StepRecord>> {
    let (waiting, held, last) = (self.recorder.take(), std::mem::take(&mut self.record_held), self.recorded.take());
    self.recorder = Some(Box::new(Recorder { until: Instant::now().checked_add(within), ..Default::default() }));
    let done = self.step_root_fast(root, level, ox, oy, min_level).is_some();
    let record = std::mem::replace(&mut self.recorded, last);
    self.recorder = waiting;
    self.record_held = held;
    record.filter(|_| done)
  }

  /// [`Engine::result_fast`] of a step's padded root `(l, id)` at `(x, y)`, recorded.
  pub(super) fn result_recorded(&mut self, l: usize, id: u32, x: i128, y: i128) -> u32 {
    let Some(mut r) = self.recorder.take() else { return self.result_fast(l, id) };
    let t0 = Instant::now();
    let of = (l, id, self.step_log2(), self.reclaim_epoch());
    if r.of != Some(of) {
      let until = r.until;
      *r = Recorder { of: Some(of), until, ..Default::default() };
      r.record = StepRecord { generation: self.at, step: self.step_log2() as u32, tile: self.a as u32, epoch: self.reclaim_epoch(), windows: Windows::new(self.geom), ..Default::default() };
      r.level(l);
      for (n, lv) in r.record.levels.iter_mut().zip(&self.levels) {
        n.first_new = lv.nodes.len() as u32;
      }
    }
    r.record.attempts += 1;
    let res = self.result_rec(&mut r, At { l, id, x, y, t: 0 });
    r.record.took += t0.elapsed();
    if res == NONE {
      self.recorder = Some(r);
      return NONE;
    }
    let mut record = r.record;
    for (n, lv) in record.levels.iter_mut().zip(&self.levels) {
      n.nodes = lv.nodes.len() as u32;
    }
    // (the levels from the lowest window's on: below are the base tiles)
    record.levels.drain(..=self.a);
    self.recorded = Some(Arc::new(record));
    res
  }

  /// [`Engine::result_fast`] with the window's place and time, every ask noted. Kept beside it: a
  /// change of one is a change of both.
  fn result_rec(&mut self, r: &mut Recorder, at: At) -> u32 {
    let At { l, id, x, y, t } = at;
    if self.is_empty(l, id) {
      r.level(l).empty += 1;
      return self.result_fast(l, id);
    }
    let again = r.seen(l, id);
    let known = self.result(l, id);
    if known != NONE {
      r.answer(&at, if again { Answer::Again } else { Answer::Found });
      return known;
    }
    let (a, k) = (self.a, self.step_log2());
    let full = l - 2 <= k;
    let floor = l <= self.floor() || (!full && l < a + 3);
    if !again {
      // (asked before and without a result: the step was given up in it, and takes it again)
      r.answer(&at, if floor { Answer::Computed } else { Answer::Made });
    }
    let res = if floor {
      let direct = if l == a + 1 { self.brute_direct(id) } else { None };
      let res = match direct {
        Some(res) => res,
        None => self.brute_window(l, id),
      };
      if r.record.windows.len() < STEP_WINDOWS {
        let (x, y) = at.corner();
        r.record.windows.push(l as u32, id, (x, y, t), 1 << (l - 2).min(k), |out| {
          self.tiles_of(l, id, out);
          self.tiles_of(l - 1, res, out);
        });
      } else {
        r.record.windows_left_out += 1;
      }
      res
    } else {
      if self.over_budget() || r.late() {
        return NONE;
      }
      self.began(l, id, !full);
      let u = 1i128 << (l - 2);
      // the four windows about the centre, half a quarter in
      let quarter = |i: usize| (x + u / 2 + (i % 2) as i128 * u, y + u / 2 + (i / 2) as i128 * u);
      let (four, t) = if full {
        let nine = self.nine(l, id);
        let mut n = [0u32; 9];
        for i in 0..9 {
          self.ask(l - 1, nine[i]);
          n[i] = self.result_rec(r, At { l: l - 1, id: nine[i], x: x + (i % 3) as i128 * u, y: y + (i / 3) as i128 * u, t });
          if n[i] == NONE {
            return NONE;
          }
        }
        // (each made as it is asked for, as in the recursion)
        (Err([[n[0], n[1], n[3], n[4]], [n[1], n[2], n[4], n[5]], [n[3], n[4], n[6], n[7]], [n[4], n[5], n[7], n[8]]]), t + (1u64 << (l - 3)))
      } else {
        (Ok(self.four_centres(l, id)), t)
      };
      let mut s = [0u32; 4];
      for i in 0..4 {
        let node = match &four {
          Ok(ids) => ids[i],
          Err(keys) => self.intern_hashed(l - 1, keys[i], node_hash(keys[i])),
        };
        self.ask(l - 1, node);
        let (x, y) = quarter(i);
        s[i] = self.result_rec(r, At { l: l - 1, id: node, x, y, t });
        if s[i] == NONE {
          return NONE;
        }
      }
      self.intern_hashed(l - 1, s, node_hash(s))
    };
    self.levels[l].stats.misses += 1;
    self.memoize(l, id, res);
    res
  }

  /// The words of the base tiles under `(l, id)`, quarter by quarter.
  fn tiles_of(&self, l: usize, id: u32, out: &mut Vec<u32>) {
    if l == self.a {
      out.extend_from_slice(self.tile_words(id));
      return;
    }
    for c in self.ch(l, id) {
      self.tiles_of(l - 1, c, out);
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{
    cpu::{FloorPolicy, Outcome},
    io::Grid,
    rule::Rule,
  };

  fn soup(w: usize, h: usize, states: u32, seed: u64) -> Grid {
    let mut g = Grid::new(w, h);
    let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for c in g.cells.iter_mut() {
      s ^= s << 13;
      s ^= s >> 7;
      s ^= s << 17;
      *c = if s.is_multiple_of(3) { (1 + (s >> 20) % (states as u64 - 1)) as u8 } else { 0 };
    }
    g
  }

  /// The asks of the position-aware recursion ([`Engine::result_at`]), another path to the same.
  struct Listed(usize, Vec<(usize, i64, i64, Outcome)>);
  impl FloorPolicy for Listed {
    fn floor(&mut self, _: i64, _: i64, _: usize) -> usize {
      self.0
    }
    fn record(&mut self, cx: i64, cy: i64, l: usize, o: Outcome) {
      self.1.push((l, cx, cy, o));
    }
  }

  /// A step recorded against a twin's through the position-aware recursion: the same windows, in
  /// the same order, at the same places and with the same answers; the same state after; and the
  /// record's counts are those of its asks.
  #[test]
  fn a_recorded_step_asks_for_what_the_recursion_does() {
    for (name, a, w, h, ks) in [("B3/S23", 3usize, 300usize, 200usize, [5usize, 7, 3, 2]), ("B3/S23", 4, 200, 200, [6, 1, 8, 6]), ("Hutton32b", 3, 120, 90, [4, 4, 6, 0])] {
      let rule = Rule::named(name).unwrap();
      let g = soup(w, h, rule.states(), 11);
      let (mut e, mut twin) = (Engine::new(&rule, a, 1), Engine::new(&rule, a, 1));
      let ((r, l), (tr, tl)) = (e.from_grid(&g), twin.from_grid(&g));
      let (mut s, mut t) = ((r, l, 0i64, 0i64), (tr, tl, 0i64, 0i64));
      let mut generation = 0;
      for k in ks {
        e.set_step(k);
        twin.set_step(k);
        e.record_next();
        e.begins_at(generation);
        s = e.step_root_fast(s.0, s.1, s.2, s.3, a + 2).expect("no budget is set");
        let mut p = Listed(a, Vec::new());
        t = twin.step_root_at(t.0, t.1, t.2, t.3, a + 2, &mut p);
        assert_eq!((s.1, s.2, s.3, e.fingerprint(s.0, s.1)), (t.1, t.2, t.3, twin.fingerprint(t.0, t.1)), "{name}, 2^{k}");
        let rec = e.recorded().expect("a record");
        assert!(!e.recording(), "one step is recorded");
        assert_eq!((rec.generation, rec.step, rec.attempts, rec.asks_left_out), (generation, k as u32, 1, 0));
        let asks: Vec<(usize, i64, i64, Outcome)> = rec
          .asks
          .iter()
          .map(|q| {
            let half = 1i64 << (q.level - 1);
            let o = match q.answer {
              Answer::Found | Answer::Again => Outcome::Hit,
              Answer::Made => Outcome::Descend,
              Answer::Computed => Outcome::Brute,
            };
            (q.level as usize, q.x + half, q.y + half, o)
          })
          .collect();
        assert!(asks == p.1, "{name}, 2^{k}: the asks differ ({} and {})", asks.len(), p.1.len());
        for n in &rec.levels {
          let count = |a: Answer| rec.asks.iter().filter(|q| q.level as u32 == n.level && q.answer == a).count() as u64;
          assert_eq!((n.found, n.again, n.made, n.computed), (count(Answer::Found), count(Answer::Again), count(Answer::Made), count(Answer::Computed)), "{name}, 2^{k}, level {}", n.level);
        }
        assert_eq!(rec.levels.iter().map(|n| n.computed).sum::<u64>(), rec.windows.len() as u64 + rec.windows_left_out);
        generation += 1 << k;
      }
    }
  }

  /// A step given up on the way goes on with its record: each window counts once, whatever the
  /// attempts, and the state is that of a step taken in one.
  #[test]
  fn a_step_taken_again_keeps_its_record() {
    let rule = Rule::named("B3/S23").unwrap();
    let g = soup(500, 400, 2, 5);
    let (mut e, mut whole) = (Engine::new(&rule, 3, 7), Engine::new(&rule, 3, 7));
    let ((r, l), (wr, wl)) = (e.from_grid(&g), whole.from_grid(&g));
    whole.record_next();
    let w = whole.step_root_fast(wr, wl, 0, 0, 5).expect("no budget is set");
    let one = whole.recorded().unwrap();
    e.record_next();
    let mut attempts = 0;
    let s = loop {
      attempts += 1;
      e.set_node_budget(2_000);
      if let Some(s) = e.step_root_fast(r, l, 0, 0, 5) {
        break s;
      }
      assert!(e.recorded().is_none() && e.recording(), "a step given up is no record");
    };
    assert_eq!(e.fingerprint(s.0, s.1), whole.fingerprint(w.0, w.1));
    let rec = e.recorded().unwrap();
    assert!(attempts > 2, "guard: the budget gave the step up");
    assert_eq!(rec.attempts, attempts);
    for (n, m) in rec.levels.iter().zip(&one.levels) {
      assert_eq!((n.level, n.found, n.made, n.computed), (m.level, m.found, m.made, m.computed), "level {}", n.level);
    }
  }
}
