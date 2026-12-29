//! A CDCL satisfiability solver, kept in this crate and not taken from another.
//!
//! The searches of this crate ask whether a pattern of cells exists that keeps
//! a contract: a formula over the bits of the cells and over some generations
//! of the rule's netlist. Conflict-driven clause learning is the method for
//! formulas of that shape: a learnt clause names the handful of assignments
//! actually responsible for a failure, where enumeration would go through
//! their product.
//!
//! # Why this is not a dependency
//!
//! This crate adds no dependency of its own to those of GHL, and a solver whose
//! search can be read and instrumented here keeps that. Its answers are not
//! taken on trust either way: a model is checked by evaluating it, and a
//! refutation is to be checked by a second program (`docs/roadmap.html`, step 3).
//!
//! The solver was written by the author of this workspace for another project
//! and is copied from it, with its comments adapted.
//!
//! # What is implemented
//!
//! The 1996–2009 consensus design, which is what a modern solver still is
//! underneath: two-watched-literal propagation, first-UIP conflict analysis with
//! clause minimisation, EVSIDS-style activity with a binary heap, phase saving,
//! Luby restarts, and clause-database reduction ordered by literal-block
//! distance. Nothing here is novel and nothing here is meant to be — the point
//! is a solver whose search is *ours* to instrument.
//!
//! **It is deterministic.** No clock and no randomness anywhere, so the same
//! problem gives the same model on every run and on every machine.
//!
//! # What is not, yet
//!
//! Solving under assumptions, with the failed ones reported, and a log of the
//! learnt clauses from which a refutation can be checked again. Clauses cannot
//! be taken back. There is no inprocessing.

use std::cmp::Ordering;

/// A variable. Indices into every per-variable table below.
pub type Var = u32;

/// A literal: `2 * var` asserts the variable, `2 * var + 1` negates it.
///
/// The packing is the standard one and it is not an implementation detail: it
/// makes negation `l ^ 1`, and the watch lists index by literal, so this is the
/// difference between a branch and an exclusive-or in the hottest loop there
/// is.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct Lit(pub u32);

impl Lit {
  #[inline]
  pub fn new(v: Var, negated: bool) -> Lit {
    Lit((v << 1) | negated as u32)
  }
  #[inline]
  pub fn var(self) -> Var {
    self.0 >> 1
  }
  #[inline]
  pub fn negated(self) -> bool {
    self.0 & 1 == 1
  }
  #[inline]
  pub fn index(self) -> usize {
    self.0 as usize
  }
}

impl std::ops::Not for Lit {
  type Output = Lit;
  #[inline]
  fn not(self) -> Lit {
    Lit(self.0 ^ 1)
  }
}

/// Three-valued, because "not yet decided" is a different answer from "false"
/// and conflating them is the classic way to write a solver that is wrong on
/// about one instance in a thousand.
const UNDEF: u8 = 0;
const TRUE: u8 = 1;
const FALSE: u8 = 2;

#[inline]
fn flip(v: u8) -> u8 {
  // UNDEF stays UNDEF; TRUE and FALSE exchange. `v ^ (v >> 1) ^ ...` games are
  // not worth the reader's time for a two-arm match the compiler turns into a
  // table anyway.
  match v {
    TRUE => FALSE,
    FALSE => TRUE,
    _ => UNDEF,
  }
}

/// What a bounded solve came back with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
  Sat,
  Unsat,
  /// The conflict budget ran out. Says nothing about the instance — which is
  /// the point of having it: a search that is asked *how far* a method reaches
  /// has to be able to say that it stopped.
  Unknown,
}

/// A clause, as a span of the literal arena.
///
/// One arena rather than a `Vec` per clause: an encoding runs to millions of
/// clauses, and a separate allocation for each is both the memory and the
/// cache miss.
#[derive(Clone, Copy)]
struct Clause {
  start: u32,
  len: u32,
  /// Literal-block distance — how many decision levels the clause spans.
  /// Glucose's measure, and the one that decides what survives a reduction: a
  /// clause spanning two levels is a near-unit constraint and worth keeping,
  /// one spanning thirty is an accident of the search.
  lbd: u32,
  learnt: bool,
  deleted: bool,
  activity: f32,
}

type CRef = u32;
const NO_REASON: CRef = u32::MAX;

#[derive(Clone, Copy)]
struct Watch {
  cref: CRef,
  /// One other literal of the clause. If it is already true the clause is
  /// satisfied and propagation can skip the arena entirely, which is where most
  /// of the time in a solver is saved.
  blocker: Lit,
}

pub struct Solver {
  // --- the formula ---
  arena: Vec<Lit>,
  clauses: Vec<Clause>,
  learnts: Vec<CRef>,
  originals: Vec<CRef>,

  // --- the assignment ---
  value: Vec<u8>,
  level: Vec<u32>,
  reason: Vec<CRef>,
  trail: Vec<Lit>,
  /// Index into `trail` where each decision level begins.
  lim: Vec<u32>,
  /// The next entry of `trail` propagation has not yet looked at.
  head: usize,

  // --- the heuristic ---
  watches: Vec<Vec<Watch>>,
  activity: Vec<f64>,
  bump: f64,
  order: Vec<Var>,
  pos: Vec<i32>,
  /// The value each variable took last time it was assigned. Re-using it is
  /// worth more than any decision heuristic: it keeps the solver inside the
  /// region of the space it was already exploring after a restart.
  phase: Vec<bool>,

  // --- bookkeeping ---
  ok: bool,
  pub conflicts: u64,
  pub decisions: u64,
  pub propagations: u64,
  seen: Vec<bool>,
  clause_bump: f32,
  max_learnts: f64,
}

impl Default for Solver {
  fn default() -> Self {
    Solver::new()
  }
}

impl Solver {
  pub fn new() -> Solver {
    Solver {
      arena: vec![],
      clauses: vec![],
      learnts: vec![],
      originals: vec![],
      value: vec![],
      level: vec![],
      reason: vec![],
      trail: vec![],
      lim: vec![],
      head: 0,
      watches: vec![],
      activity: vec![],
      bump: 1.0,
      order: vec![],
      pos: vec![],
      phase: vec![],
      ok: true,
      conflicts: 0,
      decisions: 0,
      propagations: 0,
      seen: vec![],
      clause_bump: 1.0,
      max_learnts: 0.0,
    }
  }

  pub fn vars(&self) -> usize {
    self.value.len()
  }

  pub fn clause_count(&self) -> usize {
    self.originals.len()
  }

  /// A fresh variable, unassigned and at the bottom of the decision order.
  pub fn var(&mut self) -> Var {
    let v = self.value.len() as Var;
    self.value.push(UNDEF);
    self.level.push(0);
    self.reason.push(NO_REASON);
    self.watches.push(vec![]);
    self.watches.push(vec![]);
    self.activity.push(0.0);
    self.phase.push(false);
    self.seen.push(false);
    self.pos.push(-1);
    self.heap_push(v);
    v
  }

  /// `n` fresh variables, returned as the first index.
  pub fn vars_n(&mut self, n: usize) -> Var {
    let first = self.value.len() as Var;
    for _ in 0..n {
      self.var();
    }
    first
  }

  #[inline]
  fn lit_value(&self, l: Lit) -> u8 {
    let v = self.value[l.var() as usize];
    if l.negated() {
      flip(v)
    } else {
      v
    }
  }

  /// Add a clause. Returns `false` once the formula is known unsatisfiable, at
  /// which point every later call is a no-op.
  ///
  /// Duplicate literals are dropped and a tautology is discarded, because both
  /// break the two-watched-literal invariant in ways that show up much later as
  /// a wrong answer rather than as a panic.
  pub fn clause(&mut self, lits: &[Lit]) -> bool {
    if !self.ok {
      return false;
    }
    assert!(self.lim.is_empty(), "clauses may only be added at decision level 0");
    let mut ls: Vec<Lit> = lits.to_vec();
    ls.sort_unstable();
    ls.dedup();
    if ls.windows(2).any(|w| w[0] == !w[1]) {
      return true; // tautology: satisfied by every assignment
    }
    // Drop literals already false at level 0, and discard the clause if one is
    // already true.
    let mut keep: Vec<Lit> = vec![];
    for &l in &ls {
      match self.lit_value(l) {
        TRUE => return true,
        FALSE => {}
        _ => keep.push(l),
      }
    }
    match keep.len() {
      0 => {
        self.ok = false;
        false
      }
      1 => {
        self.enqueue(keep[0], NO_REASON);
        self.ok = self.propagate().is_none();
        self.ok
      }
      _ => {
        let cref = self.attach(&keep, false, 0);
        self.originals.push(cref);
        true
      }
    }
  }

  fn attach(&mut self, lits: &[Lit], learnt: bool, lbd: u32) -> CRef {
    let start = self.arena.len() as u32;
    self.arena.extend_from_slice(lits);
    let cref = self.clauses.len() as CRef;
    self.clauses.push(Clause {
      start,
      len: lits.len() as u32,
      lbd,
      learnt,
      deleted: false,
      activity: 0.0,
    });
    self.watches[(!lits[0]).index()].push(Watch { cref, blocker: lits[1] });
    self.watches[(!lits[1]).index()].push(Watch { cref, blocker: lits[0] });
    cref
  }

  #[inline]
  fn lits(&self, c: CRef) -> &[Lit] {
    let cl = &self.clauses[c as usize];
    &self.arena[cl.start as usize..(cl.start + cl.len) as usize]
  }

  #[inline]
  fn enqueue(&mut self, l: Lit, from: CRef) {
    let v = l.var() as usize;
    self.value[v] = if l.negated() { FALSE } else { TRUE };
    self.level[v] = self.lim.len() as u32;
    self.reason[v] = from;
    self.phase[v] = !l.negated();
    self.trail.push(l);
  }

  /// Unit propagation to fixpoint. Returns the clause that became empty.
  fn propagate(&mut self) -> Option<CRef> {
    let mut confl = None;
    'outer: while self.head < self.trail.len() {
      let p = self.trail[self.head];
      self.head += 1;
      self.propagations += 1;
      let mut i = 0usize;
      let mut j = 0usize;
      // The watch list is rebuilt in place: `i` reads, `j` writes, and a watch
      // that moved to another literal is simply not written back.
      let mut ws = std::mem::take(&mut self.watches[p.index()]);
      while i < ws.len() {
        let w = ws[i];
        i += 1;
        if self.lit_value(w.blocker) == TRUE {
          ws[j] = w;
          j += 1;
          continue;
        }
        let cl = self.clauses[w.cref as usize];
        if cl.deleted {
          continue;
        }
        let start = cl.start as usize;
        let len = cl.len as usize;
        // Put the falsified literal second, so the other watch is always first.
        if self.arena[start] == !p {
          self.arena.swap(start, start + 1);
        }
        let first = self.arena[start];
        if first != w.blocker && self.lit_value(first) == TRUE {
          ws[j] = Watch { cref: w.cref, blocker: first };
          j += 1;
          continue;
        }
        let mut moved = false;
        for k in 2..len {
          let l = self.arena[start + k];
          if self.lit_value(l) != FALSE {
            self.arena.swap(start + 1, start + k);
            self.watches[(!l).index()].push(Watch { cref: w.cref, blocker: first });
            moved = true;
            break;
          }
        }
        if moved {
          continue;
        }
        // No replacement: the clause is unit under the current assignment, or
        // it is falsified outright.
        ws[j] = Watch { cref: w.cref, blocker: first };
        j += 1;
        if self.lit_value(first) == FALSE {
          confl = Some(w.cref);
          self.head = self.trail.len();
          while i < ws.len() {
            ws[j] = ws[i];
            i += 1;
            j += 1;
          }
          ws.truncate(j);
          self.watches[p.index()] = ws;
          break 'outer;
        }
        self.enqueue(first, w.cref);
      }
      ws.truncate(j);
      self.watches[p.index()] = ws;
    }
    confl
  }

  // --- the decision heap ---------------------------------------------------
  //
  // A binary heap on activity, hand-rolled because `BinaryHeap` cannot decrease
  // a key and the whole point of the structure is that bumping a variable moves
  // it up in place.

  fn heap_less(&self, a: Var, b: Var) -> bool {
    match self.activity[a as usize].partial_cmp(&self.activity[b as usize]) {
      Some(Ordering::Greater) => true,
      Some(Ordering::Less) => false,
      // Ties broken by index, so the search order does not depend on how the
      // allocator happened to lay the heap out. Determinism, per the module
      // note.
      _ => a < b,
    }
  }

  fn heap_up(&mut self, mut i: usize) {
    let v = self.order[i];
    while i > 0 {
      let p = (i - 1) >> 1;
      if !self.heap_less(v, self.order[p]) {
        break;
      }
      self.order[i] = self.order[p];
      self.pos[self.order[i] as usize] = i as i32;
      i = p;
    }
    self.order[i] = v;
    self.pos[v as usize] = i as i32;
  }

  fn heap_down(&mut self, mut i: usize) {
    let v = self.order[i];
    let n = self.order.len();
    loop {
      let l = 2 * i + 1;
      if l >= n {
        break;
      }
      let r = l + 1;
      let c = if r < n && self.heap_less(self.order[r], self.order[l]) { r } else { l };
      if !self.heap_less(self.order[c], v) {
        break;
      }
      self.order[i] = self.order[c];
      self.pos[self.order[i] as usize] = i as i32;
      i = c;
    }
    self.order[i] = v;
    self.pos[v as usize] = i as i32;
  }

  fn heap_push(&mut self, v: Var) {
    if self.pos[v as usize] >= 0 {
      return;
    }
    self.order.push(v);
    let i = self.order.len() - 1;
    self.pos[v as usize] = i as i32;
    self.heap_up(i);
  }

  fn heap_pop(&mut self) -> Option<Var> {
    if self.order.is_empty() {
      return None;
    }
    let top = self.order[0];
    let last = *self.order.last().unwrap();
    self.order[0] = last;
    self.pos[last as usize] = 0;
    self.order.pop();
    self.pos[top as usize] = -1;
    if !self.order.is_empty() {
      self.heap_down(0);
    }
    Some(top)
  }

  fn bump_var(&mut self, v: Var) {
    self.activity[v as usize] += self.bump;
    if self.activity[v as usize] > 1e100 {
      for a in self.activity.iter_mut() {
        *a *= 1e-100;
      }
      self.bump *= 1e-100;
    }
    let p = self.pos[v as usize];
    if p >= 0 {
      self.heap_up(p as usize);
    }
  }

  fn bump_clause(&mut self, c: CRef) {
    let a = self.clauses[c as usize].activity + self.clause_bump;
    self.clauses[c as usize].activity = a;
    if a > 1e20 {
      for cl in self.clauses.iter_mut() {
        cl.activity *= 1e-20;
      }
      self.clause_bump *= 1e-20;
    }
  }

  // --- conflict analysis ---------------------------------------------------

  /// First-UIP analysis. Returns the learnt clause with the asserting literal
  /// first, the level to backtrack to, and the clause's LBD.
  fn analyze(&mut self, confl: CRef) -> (Vec<Lit>, u32, u32) {
    let mut learnt: Vec<Lit> = vec![Lit(0)]; // slot 0 reserved for the UIP
    let mut counter = 0usize;
    let mut p: Option<Lit> = None;
    let mut idx = self.trail.len();
    let mut cref = confl;
    let level = self.lim.len() as u32;

    loop {
      self.bump_clause(cref);
      let cl: Vec<Lit> = self.lits(cref).to_vec();
      // The first literal of a reason clause is the one it propagated, and it
      // is already accounted for by `p`.
      let skip = usize::from(p.is_some());
      for &q in cl.iter().skip(skip) {
        let v = q.var() as usize;
        if self.seen[v] || self.level[v] == 0 {
          continue;
        }
        self.seen[v] = true;
        self.bump_var(q.var());
        if self.level[v] >= level {
          counter += 1;
        } else {
          learnt.push(q);
        }
      }
      // Walk back down the trail to the next literal of this level.
      loop {
        idx -= 1;
        if self.seen[self.trail[idx].var() as usize] {
          break;
        }
      }
      let l = self.trail[idx];
      self.seen[l.var() as usize] = false;
      counter -= 1;
      if counter == 0 {
        p = Some(l);
        break;
      }
      cref = self.reason[l.var() as usize];
      p = Some(l);
      debug_assert!(cref != NO_REASON, "a decision cannot be the reason for a conflict");
    }
    learnt[0] = !p.unwrap();

    // --- minimise: drop any literal implied by the others -------------------
    //
    // Worth the trouble. A shorter clause prunes more and, through LBD, is more
    // likely to be kept when the database is reduced.
    let mut keep = vec![learnt[0]];
    for &l in learnt.iter().skip(1) {
      let r = self.reason[l.var() as usize];
      if r == NO_REASON || !self.redundant(l, r) {
        keep.push(l);
      }
    }

    // Second literal is the highest remaining level, which is where to jump to.
    let mut back = 0u32;
    if keep.len() > 1 {
      let mut best = 1usize;
      for i in 2..keep.len() {
        if self.level[keep[i].var() as usize] > self.level[keep[best].var() as usize] {
          best = i;
        }
      }
      keep.swap(1, best);
      back = self.level[keep[1].var() as usize];
    }

    let mut levels: Vec<u32> = keep.iter().map(|l| self.level[l.var() as usize]).collect();
    levels.sort_unstable();
    levels.dedup();
    let lbd = levels.len() as u32;

    for &l in learnt.iter() {
      self.seen[l.var() as usize] = false;
    }
    for &l in keep.iter() {
      self.seen[l.var() as usize] = false;
    }
    (keep, back, lbd)
  }

  /// Whether `l` is implied by the rest of the learnt clause, one level deep.
  ///
  /// The full recursive test is worth more on large instances; this is the
  /// cheap version, and it removes most of what the full one would.
  fn redundant(&self, l: Lit, r: CRef) -> bool {
    self.lits(r).iter().skip(1).all(|&q| {
      let v = q.var() as usize;
      self.seen[v] || self.level[v] == 0
    }) && self.level[l.var() as usize] > 0
  }

  fn backtrack(&mut self, to: u32) {
    if self.lim.len() as u32 <= to {
      return;
    }
    let bound = self.lim[to as usize] as usize;
    for i in (bound..self.trail.len()).rev() {
      let v = self.trail[i].var();
      self.value[v as usize] = UNDEF;
      self.reason[v as usize] = NO_REASON;
      self.heap_push(v);
    }
    self.trail.truncate(bound);
    self.lim.truncate(to as usize);
    self.head = self.trail.len();
  }

  fn decide(&mut self) -> Option<Lit> {
    while let Some(v) = self.heap_pop() {
      if self.value[v as usize] == UNDEF {
        return Some(Lit::new(v, !self.phase[v as usize]));
      }
    }
    None
  }

  /// Drop half the learnt clauses, worst LBD first.
  ///
  /// Without this a long run holds every clause it ever learnt and propagation
  /// slows to a crawl — the database, not the search, becomes the cost.
  fn reduce(&mut self) {
    let mut keep: Vec<CRef> = vec![];
    let mut cand: Vec<CRef> = vec![];
    for &c in &self.learnts {
      let cl = self.clauses[c as usize];
      // Deleting an original would make the solver report SAT on a formula that
      // is not, and nothing downstream could tell: the model it returned would
      // satisfy every clause still in the arena.
      debug_assert!(cl.learnt, "an original clause reached the reduction list");
      if cl.deleted {
        continue;
      }
      // A clause that is currently the reason for an assignment cannot be
      // deleted without unwinding that assignment, and a binary or LBD-2 clause
      // is worth keeping unconditionally.
      let locked = {
        let l = self.arena[cl.start as usize];
        self.lit_value(l) == TRUE && self.reason[l.var() as usize] == c
      };
      if locked || cl.len == 2 || cl.lbd <= 2 {
        keep.push(c);
      } else {
        cand.push(c);
      }
    }
    cand.sort_by(|&a, &b| {
      let (x, y) = (self.clauses[a as usize], self.clauses[b as usize]);
      y.lbd.cmp(&x.lbd).then(x.activity.partial_cmp(&y.activity).unwrap_or(Ordering::Equal))
    });
    let cut = cand.len() / 2;
    for &c in cand.iter().take(cut) {
      self.clauses[c as usize].deleted = true;
      let cl = self.clauses[c as usize];
      let a = self.arena[cl.start as usize];
      let b = self.arena[cl.start as usize + 1];
      self.watches[(!a).index()].retain(|w| w.cref != c);
      self.watches[(!b).index()].retain(|w| w.cref != c);
    }
    keep.extend_from_slice(&cand[cut..]);
    self.learnts = keep;
  }

  /// One restart's worth of search.
  fn search(&mut self, budget: u64) -> Verdict {
    let mut since_restart = 0u64;
    loop {
      match self.propagate() {
        Some(confl) => {
          self.conflicts += 1;
          since_restart += 1;
          if self.lim.is_empty() {
            self.ok = false;
            return Verdict::Unsat;
          }
          let (learnt, back, lbd) = self.analyze(confl);
          self.backtrack(back);
          if learnt.len() == 1 {
            self.enqueue(learnt[0], NO_REASON);
          } else {
            let cref = self.attach(&learnt, true, lbd);
            self.learnts.push(cref);
            self.bump_clause(cref);
            let first = learnt[0];
            self.enqueue(first, cref);
          }
          // Decay: later conflicts count for more, which is what makes the
          // heuristic follow the part of the space the search is now in.
          self.bump *= 1.0 / 0.95;
          self.clause_bump *= 1.0 / 0.999;
          if since_restart >= budget {
            self.backtrack(0);
            return Verdict::Unknown;
          }
          if self.learnts.len() as f64 > self.max_learnts {
            self.reduce();
            self.max_learnts *= 1.1;
          }
        }
        None => match self.decide() {
          Some(l) => {
            self.decisions += 1;
            self.lim.push(self.trail.len() as u32);
            self.enqueue(l, NO_REASON);
          }
          None => return Verdict::Sat,
        },
      }
    }
  }

  /// Luby's sequence, which is the restart schedule with the best proven bound
  /// and needs no tuning — the reason to prefer it to a geometric one here is
  /// that a tuned constant would be one more parameter.
  fn luby(mut i: u64) -> u64 {
    let mut k = 1u64;
    while (1 << (k + 1)) - 1 <= i {
      k += 1;
    }
    loop {
      if (1 << k) - 1 == i + 1 {
        return 1 << (k - 1);
      }
      i -= (1 << k) - 1;
      k = 1;
      while (1 << (k + 1)) - 1 <= i {
        k += 1;
      }
    }
  }

  /// Solve to completion, or until `max_conflicts` conflicts have been seen.
  ///
  /// `None` for the budget means run until an answer, which is what a caller
  /// wanting an exact result asks for; a number makes a search that is too
  /// hard *report* that it is, rather than hang the run.
  pub fn solve(&mut self, max_conflicts: Option<u64>) -> Verdict {
    if !self.ok {
      return Verdict::Unsat;
    }
    if self.max_learnts == 0.0 {
      self.max_learnts = (self.originals.len() as f64 * 0.4).max(2000.0);
    }
    let start = self.conflicts;
    let mut run = 0u64;
    loop {
      let budget = 100 * Solver::luby(run);
      let left = match max_conflicts {
        Some(m) => {
          let used = self.conflicts - start;
          if used >= m {
            return Verdict::Unknown;
          }
          budget.min(m - used)
        }
        None => budget,
      };
      match self.search(left) {
        Verdict::Unknown => {
          run += 1;
        }
        v => return v,
      }
    }
  }

  /// The satisfying assignment, valid only immediately after `Verdict::Sat`.
  pub fn model(&self) -> Vec<bool> {
    self.value.iter().map(|&v| v == TRUE).collect()
  }

  #[inline]
  pub fn assigned(&self, v: Var) -> Option<bool> {
    match self.value[v as usize] {
      TRUE => Some(true),
      FALSE => Some(false),
      _ => None,
    }
  }

  /// Forget the current assignment, keeping the formula and everything learnt.
  ///
  /// This is what makes a refinement loop incremental: a clause is added and
  /// the search resumes with every clause it has already derived, which is the
  /// whole reason a CDCL solver is the right instrument for a loop that solves
  /// the same problem many times over.
  pub fn reset(&mut self) {
    self.backtrack(0);
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn lit(v: i32) -> Lit {
    Lit::new(v.unsigned_abs() - 1, v < 0)
  }

  fn solve_cnf(nvars: usize, cnf: &[&[i32]]) -> Verdict {
    let mut s = Solver::new();
    s.vars_n(nvars);
    for c in cnf {
      let ls: Vec<Lit> = c.iter().map(|&x| lit(x)).collect();
      if !s.clause(&ls) {
        return Verdict::Unsat;
      }
    }
    s.solve(None)
  }

  /// The model a solver returns has to satisfy the formula it was given. Every
  /// other test here is worthless without this one: a solver that answers `Sat`
  /// and hands back rubbish would pass a count-the-verdicts test forever.
  fn check_model(nvars: usize, cnf: &[&[i32]]) -> bool {
    let mut s = Solver::new();
    s.vars_n(nvars);
    for c in cnf {
      let ls: Vec<Lit> = c.iter().map(|&x| lit(x)).collect();
      if !s.clause(&ls) {
        return false;
      }
    }
    if s.solve(None) != Verdict::Sat {
      return false;
    }
    let m = s.model();
    cnf.iter().all(|c| {
      c.iter().any(|&x| {
        let v = (x.unsigned_abs() - 1) as usize;
        m[v] == (x > 0)
      })
    })
  }

  // plan: solver.decides
  #[test]
  fn a_trivial_formula_is_satisfied_and_the_model_says_so() {
    assert!(check_model(3, &[&[1, 2], &[-1, 3], &[-2, -3]]));
  }

  // plan: solver.decides
  #[test]
  fn a_contradiction_is_refused() {
    assert_eq!(solve_cnf(1, &[&[1], &[-1]]), Verdict::Unsat);
    assert_eq!(solve_cnf(2, &[&[1, 2], &[1, -2], &[-1, 2], &[-1, -2]]), Verdict::Unsat);
  }

  // plan: solver.decides
  /// **The pigeonhole principle**, which is the standard stress test for clause
  /// learning and is exponential for resolution: `n + 1` pigeons into `n` holes
  /// is unsatisfiable and a solver has to prove it. Small `n` here because the
  /// point is correctness, not a benchmark.
  #[test]
  fn pigeonhole_is_unsatisfiable() {
    for n in 2..=5usize {
      let pigeons = n + 1;
      let v = |p: usize, h: usize| (p * n + h + 1) as i32;
      let mut cnf: Vec<Vec<i32>> = vec![];
      for p in 0..pigeons {
        cnf.push((0..n).map(|h| v(p, h)).collect());
      }
      for h in 0..n {
        for a in 0..pigeons {
          for b in (a + 1)..pigeons {
            cnf.push(vec![-v(a, h), -v(b, h)]);
          }
        }
      }
      let refs: Vec<&[i32]> = cnf.iter().map(|c| c.as_slice()).collect();
      assert_eq!(solve_cnf(pigeons * n, &refs), Verdict::Unsat, "{pigeons} pigeons, {n} holes");
    }
  }

  // plan: solver.decides
  /// `n` pigeons into `n` holes is satisfiable, and the model must be a genuine
  /// permutation. The companion to the test above: together they show the
  /// solver is deciding rather than always answering one way.
  #[test]
  fn the_same_count_of_holes_is_satisfiable() {
    let n = 6usize;
    let v = |p: usize, h: usize| (p * n + h + 1) as i32;
    let mut cnf: Vec<Vec<i32>> = vec![];
    for p in 0..n {
      cnf.push((0..n).map(|h| v(p, h)).collect());
    }
    for h in 0..n {
      for a in 0..n {
        for b in (a + 1)..n {
          cnf.push(vec![-v(a, h), -v(b, h)]);
        }
      }
    }
    let refs: Vec<&[i32]> = cnf.iter().map(|c| c.as_slice()).collect();
    assert!(check_model(n * n, &refs));
  }

  // plan: solver.decides
  /// **Against brute force, on every formula of a small shape.**
  ///
  /// A solver is wrong in the cases nobody thought of, so this enumerates
  /// rather than samples: every choice of three distinct two-literal clauses
  /// over four variables — 3 276 formulas — decided both ways, and every `Sat`
  /// verdict checked by evaluating the model it returned. Tautologies and
  /// duplicated literals are in the pool on purpose, since both are paths that
  /// break the two-watched-literal invariant if they are handled wrongly.
  #[test]
  fn every_small_formula_agrees_with_exhaustive_search() {
    let nvars = 4usize;
    let pool: Vec<i32> = (1..=nvars as i32).flat_map(|v| [v, -v]).collect();
    let two: Vec<[i32; 2]> = (0..pool.len())
      .flat_map(|i| ((i + 1)..pool.len()).map(move |j| (i, j)))
      .map(|(i, j)| [pool[i], pool[j]])
      .collect();
    let mut checked = 0u32;
    for a in 0..two.len() {
      for b in (a + 1)..two.len() {
        for c in (b + 1)..two.len() {
          let cnf: Vec<Vec<i32>> = vec![two[a].to_vec(), two[b].to_vec(), two[c].to_vec()];
          let refs: Vec<&[i32]> = cnf.iter().map(|x| x.as_slice()).collect();
          let got = solve_cnf(nvars, &refs);
          let want = (0..1u32 << nvars).any(|m| {
            cnf.iter().all(|cl| {
              cl.iter().any(|&x| {
                let v = x.unsigned_abs() - 1;
                ((m >> v) & 1 == 1) == (x > 0)
              })
            })
          });
          let want = if want { Verdict::Sat } else { Verdict::Unsat };
          assert_eq!(got, want, "{cnf:?}");
          if got == Verdict::Sat {
            assert!(check_model(nvars, &refs), "model does not satisfy {cnf:?}");
          }
          checked += 1;
        }
      }
    }
    assert_eq!(checked, 3276, "the enumeration is not the one this claims to be");
  }

  // plan: solver.decides
  /// Random 3-SAT at the satisfiable end of the ratio, checked by evaluating
  /// the model rather than by trusting the verdict.
  #[test]
  fn random_three_sat_models_are_models() {
    let mut seed = 0x243F_6A88_85A3_08D3u64;
    let mut next = || {
      seed ^= seed << 13;
      seed ^= seed >> 7;
      seed ^= seed << 17;
      seed
    };
    for _ in 0..40 {
      let n = 30usize;
      let m = 100usize; // ratio 3.3, comfortably below the 4.27 threshold
      let mut cnf: Vec<Vec<i32>> = vec![];
      for _ in 0..m {
        let mut cl: Vec<i32> = vec![];
        while cl.len() < 3 {
          let v = (next() % n as u64) as i32 + 1;
          let l = if next() & 1 == 0 { v } else { -v };
          if !cl.iter().any(|&x| x.abs() == v) {
            cl.push(l);
          }
        }
        cnf.push(cl);
      }
      let refs: Vec<&[i32]> = cnf.iter().map(|c| c.as_slice()).collect();
      if solve_cnf(n, &refs) == Verdict::Sat {
        assert!(check_model(n, &refs));
      }
    }
  }

  // plan: solver.repeats
  /// **The same problem gives the same answer**, which this crate requires of
  /// everything it reports and which a solver is the most likely thing to
  /// break — an iteration order over a hash map is enough to do it.
  #[test]
  fn the_search_is_deterministic() {
    let n = 25usize;
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = || {
      seed ^= seed << 13;
      seed ^= seed >> 7;
      seed ^= seed << 17;
      seed
    };
    let mut cnf: Vec<Vec<i32>> = vec![];
    for _ in 0..90 {
      let mut cl: Vec<i32> = vec![];
      while cl.len() < 3 {
        let v = (next() % n as u64) as i32 + 1;
        let l = if next() & 1 == 0 { v } else { -v };
        if !cl.iter().any(|&x| x.abs() == v) {
          cl.push(l);
        }
      }
      cnf.push(cl);
    }
    let refs: Vec<&[i32]> = cnf.iter().map(|c| c.as_slice()).collect();
    let run = || {
      let mut s = Solver::new();
      s.vars_n(n);
      for c in &refs {
        let ls: Vec<Lit> = c.iter().map(|&x| lit(x)).collect();
        s.clause(&ls);
      }
      let v = s.solve(None);
      (v, s.model(), s.conflicts, s.decisions)
    };
    assert_eq!(run(), run());
  }

  // plan: solver.again
  /// Adding a clause after a solve and solving again keeps everything learnt,
  /// which is what a refinement loop depends on.
  #[test]
  fn a_solver_can_be_asked_twice() {
    let mut s = Solver::new();
    let v = s.vars_n(3);
    let x = |i: u32| Lit::new(v + i, false);
    s.clause(&[x(0), x(1), x(2)]);
    assert_eq!(s.solve(None), Verdict::Sat);
    s.reset();
    s.clause(&[!x(0)]);
    s.clause(&[!x(1)]);
    assert_eq!(s.solve(None), Verdict::Sat);
    assert_eq!(s.assigned(v + 2), Some(true));
    s.reset();
    s.clause(&[!x(2)]);
    assert_eq!(s.solve(None), Verdict::Unsat);
  }

  // plan: solver.again
  /// A budget that runs out says `Unknown` and says nothing else — it must not
  /// be mistaken for `Unsat`, which is the failure that would turn "too hard
  /// for this budget" into "no such pattern exists".
  #[test]
  fn a_spent_budget_is_not_a_refusal() {
    let n = 60usize;
    let pigeons = n + 1;
    let v = |p: usize, h: usize| (p * n + h + 1) as i32;
    let mut cnf: Vec<Vec<i32>> = vec![];
    for p in 0..pigeons {
      cnf.push((0..n).map(|h| v(p, h)).collect());
    }
    for h in 0..n {
      for a in 0..pigeons {
        for b in (a + 1)..pigeons {
          cnf.push(vec![-v(a, h), -v(b, h)]);
        }
      }
    }
    let mut s = Solver::new();
    s.vars_n(pigeons * n);
    for c in &cnf {
      let ls: Vec<Lit> = c.iter().map(|&x| lit(x)).collect();
      s.clause(&ls);
    }
    assert_eq!(s.solve(Some(200)), Verdict::Unknown);
  }
}
