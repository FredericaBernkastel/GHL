//! What the window does with nobody touching it (ui/spec.html, At rest): over a universe that stands, nothing.
//!
//! A frame, or another look at the app that may lead to one, is asked for by a [`Stir`] and by nothing else. A stir is made in
//! this module alone, from what shows that there is one: a session that runs, a hand on the program, what is on screen not
//! being what is, work that is not over, or a moment at most [`LONGEST`] away. None can be made that goes on by itself over a
//! universe that stands. The frames' thread looks through its [`Looks`] and waits on its [`Wakes`], and where nothing stirs that
//! is until somebody wakes it. Both are the program's and the tests' alike (`tests/rest.rs`).
//!
//! Nobody looks at the app while it sleeps, so its clock stands: what comes from a person or from Windows then goes to it with
//! the time it came at ([`App::hand`]).

use std::{
  sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Condvar, Mutex,
  },
  time::Duration,
};

use ghl::{
  live::{GpuState, Status},
  Activity, EngineKind,
};

use super::{
  saver::Saver,
  scene::{Dynamic, Scene},
  App, Command,
};
use crate::{compose::dial::circuit, work::Job};

/// The longest that anything moves by itself after what made it move, in seconds: past the longest replay (each has its own
/// `const` assertion of that beside it).
pub const LONGEST: f64 = 24.0;
/// How long light runs along the wires of the settings' page after a person last did something, in seconds.
pub const PULSES: f64 = 12.0;
const _: () = assert!(PULSES <= LONGEST);
/// How long the app is looked at again and again after it was woken, in seconds. What it puts off for a moment (a read not asked
/// for twice within a quarter of a second, a button that goes a moment after the pointer left) is done by then: each of those
/// moments is shorter ([`App`]'s `const` assertions beside them).
pub const ATTENTION: f64 = 1.0;
/// How long after a look the next one is, meanwhile and while a run or work goes on: a playing universe's readouts change some
/// ten times a second.
pub const LOOK: f64 = 0.02;

/// How long a universe has stood when what is kept of its session along time has its last point, in seconds: the session's own
/// figures are of its last half second, and are none by then.
pub const STOOD: f64 = 0.6;
const _: () = assert!(STOOD < ATTENTION);

// ---- the reasons --------------------------------------------------------------------------------------------------------

/// A reason for a frame, or for another look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stir(Why);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Why {
  /// the session plays, or runs steps asked for: a frame where there is something new
  Runs,
  /// something in the background that has an end, and says how far it is: a frame where that changed
  Works,
  /// a person's hand: every frame there can be
  Hand,
  /// the screensaver, which a person or Windows started: the same
  Saver,
  /// what is on screen of this is not what is: one frame
  Unshown(&'static str),
  /// this moves until then: every frame till that moment
  Moves(&'static str, f64),
  /// this changes at that moment: looked at till then
  Due(&'static str, f64),
  /// says that it waits, for a while: a frame where its spinner turned
  Spins,
}

/// Whether what a session's status has in the background goes on. The memo's tables are made larger ahead of need between
/// strides, and wait where there are none; everything else comes to its end, over a universe that stands as well.
pub fn goes_on(a: &Activity, st: &Status) -> bool {
  !matches!(a, Activity::Growing { .. }) || Stir::runs(st).is_some()
}

impl Stir {
  /// The session plays, or carries out steps asked for.
  pub fn runs(st: &Status) -> Option<Stir> {
    (st.running || st.pending_steps > 0).then_some(Stir(Why::Runs))
  }

  /// The engines work at something in the background: kernels compiled, a race or a reclaim finished.
  pub fn works(st: &Status) -> Option<Stir> {
    (st.background.iter().any(|a| goes_on(a, st)) || matches!(st.gpu, GpuState::Compiling)).then_some(Stir(Why::Works))
  }

  /// A job whose progress is on screen, while its thread is at it. (One that shows nothing meanwhile wakes the window when it is
  /// over.)
  pub fn job<T: Send + 'static>(j: Option<&Job<T>>) -> Option<Stir> {
    j.filter(|j| !j.over()).map(|_| Stir(Why::Works))
  }

  /// A key held or a thing dragged: `held` of them.
  pub fn hand(held: usize) -> Option<Stir> {
    (held > 0).then_some(Stir(Why::Hand))
  }

  pub fn saver(s: Option<&Saver>) -> Option<Stir> {
    s.map(|_| Stir(Why::Saver))
  }

  /// What is on screen of `what`, `shown`, is not what there is to show of it, `now`.
  pub fn unshown<T: PartialEq + ?Sized>(what: &'static str, shown: &T, now: &T) -> Option<Stir> {
    (shown != now).then_some(Stir(Why::Unshown(what)))
  }

  /// `what` began at `since` and moves for `lasts` seconds ([`LONGEST`] at the most), at `now`.
  pub fn moves(what: &'static str, now: f64, (since, lasts): (f64, f64)) -> Option<Stir> {
    debug_assert!(lasts <= LONGEST, "{what} moves for {lasts} s: it would be cut short");
    let ends = since + lasts.min(LONGEST);
    (now < ends).then_some(Stir(Why::Moves(what, ends)))
  }

  /// `what` changes by itself at the moment `at`, no more than [`LONGEST`] from `now`: the window is looked at till then.
  pub fn due(what: &'static str, now: f64, at: f64) -> Option<Stir> {
    (now < at && at - now <= LONGEST).then_some(Stir(Why::Due(what, at)))
  }

  /// Something that has waited since `since` and says so with a spinner, which turns for [`LONGEST`] and then stands, at `now`.
  pub fn spins(now: f64, since: f64) -> Option<Stir> {
    (now < since + LONGEST).then_some(Stir(Why::Spins))
  }
}

/// All that stirs the window at one look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stirs {
  /// what a frame is wanted for, whatever else is in it: the first of the reasons
  frame: Option<Stir>,
  /// a run or work: a frame where the readouts say something else than on screen
  goes: bool,
  /// what made it stir goes on by itself for a while: it is looked at for a while after
  lasts: bool,
}

impl Stirs {
  /// Whether a frame is to be drawn, the readouts on screen saying something else than now or not (`changed`).
  pub fn draws(&self, changed: bool) -> bool {
    self.frame.is_some() || self.goes && changed
  }
  /// Whether something goes on by itself: the window is looked at again.
  pub fn lasts(&self) -> bool {
    self.lasts
  }
}

impl FromIterator<Option<Stir>> for Stirs {
  fn from_iter<I: IntoIterator<Item = Option<Stir>>>(it: I) -> Stirs {
    let mut s = Stirs::default();
    for r in it.into_iter().flatten() {
      match r.0 {
        Why::Runs | Why::Works | Why::Spins => (s.goes, s.lasts) = (true, true),
        Why::Hand | Why::Saver | Why::Moves(..) => (s.frame, s.lasts) = (s.frame.or(Some(r)), true),
        Why::Due(..) => s.lasts = true,
        // (it does not keep the window awake: what changes with time alone would, for ever)
        Why::Unshown(_) => s.frame = s.frame.or(Some(r)),
      }
    }
    s
  }
}

// ---- the frames' thread's looks -----------------------------------------------------------------------------------------

/// What the frames' thread does after a look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
  /// draw a frame, and look again
  Draw,
  /// nothing new to draw: look again after [`LOOK`], or when woken
  Look,
  /// nothing at all, until woken
  Sleep,
}

/// How long the window stays awake: a while after it was woken last, or something last went on.
#[derive(Clone, Copy, Debug, Default)]
struct Rest {
  until: f64,
}

impl Rest {
  /// Something came from outside: a key, the pointer, a frame of the session's, work that is over.
  fn woken(&mut self, now: f64) {
    self.until = now + ATTENTION;
  }

  /// What follows the look at `now` that found `s`, the readouts saying something else than on screen or not (`changed`).
  fn next(&mut self, now: f64, s: &Stirs, changed: bool) -> Next {
    if s.lasts {
      self.woken(now);
    }
    let awake = now < self.until;
    if s.draws(changed) || awake && changed {
      Next::Draw
    } else if awake {
      Next::Look
    } else {
      Next::Sleep
    }
  }
}

/// What the renderer has under way that the app knows nothing of: a frame each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Renders {
  /// egui's build is there to be drawn
  pub meshes: bool,
  /// a zoomed-out frame too large for one draw is on its way in parts, or what the graphics card counts in the one drawn is on its way back
  pub sending: bool,
  /// a visual's marks fall back from their flash
  pub falling: bool,
  /// a picture of the screen was asked for
  pub shot: bool,
  /// the chrome's halo lies round what was there before (`compose::halo::Halo::owed`)
  pub halo: bool,
}

/// What a look at the app came to, and why: for the window that is left alone and says what it draws a frame for (`--rest`).
#[derive(Clone, Copy, Debug)]
pub struct Look {
  pub next: Next,
  stirs: Stirs,
  renders: Renders,
  readouts: bool,
  marks: bool,
  /// the frame that says that there are none any more
  none: bool,
}

impl Look {
  /// Whether something goes on by itself: the app is looked at again, whether or not there is a window to draw it in.
  pub fn lasts(&self) -> bool {
    self.stirs.lasts()
  }
  pub fn why(&self) -> String {
    let r = &self.renders;
    let also = [
      (r.meshes, ", egui's build"),
      (r.falling, ", a visual's flash"),
      (r.halo, ", the halo"),
      (self.marks, ", marks"),
      (self.readouts, ", the readouts"),
      (self.none, ", no frame for a second"),
    ];
    format!("{:?}{}", self.stirs, also.iter().filter(|a| a.0).map(|a| a.1).collect::<String>())
  }
}

/// What the frames' thread knows of the screen from one look at the app to the next, and how long it stays awake.
#[derive(Clone, Debug, Default)]
pub struct Looks {
  rest: Rest,
  /// the number of the session's frame on screen; none where nothing on screen counts
  shown: Option<u64>,
  /// what the readouts and the marks said in the frame drawn last
  said: Option<Dynamic>,
  /// before the thread went to sleep, the chrome on screen was held against the app's, once since it was woken
  compared: bool,
}

impl Looks {
  /// Something came from outside at `now`.
  pub fn woken(&mut self, now: f64) {
    self.rest.woken(now);
    self.compared = false;
  }

  /// Nothing on screen counts any more: the window has another size, or another device. (So it is from the look that has a frame drawn until
  /// that frame is presented, too: one that never comes to be shown, its window giving nothing to draw into, is owed.)
  pub fn forget(&mut self) {
    self.shown = None;
  }

  /// The session's frame numbered `seq` is on screen, with the readouts and the marks of `says`.
  pub fn presented(&mut self, seq: u64, says: Dynamic) {
    (self.shown, self.said) = (Some(seq), Some(says));
  }

  /// The readouts and the marks on screen.
  pub fn said(&self) -> Option<&Dynamic> {
    self.said.as_ref()
  }

  /// One look at the app, its clock brought up to now ([`App::tick`]): the session stands as `st` says and its newest frame is
  /// numbered `newest`; `says` is what the readouts and the marks would say in a frame drawn now, `r` what the renderer has.
  pub fn look(&mut self, a: &mut App, st: &Status, newest: u64, says: &Dynamic, r: Renders) -> Look {
    let stirs = a.stirs(st, newest, self.shown.unwrap_or(u64::MAX));
    let readouts = self.said.as_ref().is_none_or(|s| s.differs(says));
    let marks = self.said.as_ref().is_some_and(|s| s.marks != says.marks);
    let mut next = self.rest.next(a.now, &stirs, readouts);
    // how many frames there were is told with each of them, and no reason for one; but the last must not go on saying it. The app is looked at for
    // the second till there are none, and one frame more says so (which it does not count: it asks for no other)
    let some = self.said.as_ref().is_some_and(Dynamic::counts_frames);
    let none = some && !says.counts_frames();
    if r != Renders::default() || marks || none {
      next = Next::Draw;
    } else if some && next == Next::Sleep {
      next = Next::Look;
    }
    // whatever was forgotten: the chrome left standing is the chrome there is. (Once, so that one that were never the same
    // twice kept nobody awake.)
    if next == Next::Sleep && !std::mem::replace(&mut self.compared, true) && a.chrome_is_old() {
      a.chrome_dirty = true;
      next = Next::Look;
    }
    if next == Next::Draw {
      a.drawn();
      self.forget();
    }
    Look { next, stirs, renders: r, readouts, marks, none }
  }
}

// ---- what wakes it ------------------------------------------------------------------------------------------------------

/// Who woke the frames' thread since it last slept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Woken {
  any: bool,
  /// what came from outside last: a key, the pointer, a frame of the session's, work that is over; nothing where it was only
  /// egui's build of what the app had to show already, for which a frame is drawn and nothing else follows
  pub outside: Option<&'static str>,
  /// something else than a frame of the session's was among what came from outside: a hand, it may be
  pub asked: bool,
}

/// What wakes the frames' thread, and the threads of the undocked panels' windows.
#[derive(Debug, Default)]
pub struct Wakes {
  woken: Mutex<Woken>,
  wake: Condvar,
  /// the frames' thread is asleep over a run that has come to its end: there is nothing new to draw, nor will be
  ended: AtomicBool,
  /// how often the panels' bell was rung
  rung: Mutex<u64>,
  bell: Condvar,
}

impl Wakes {
  /// `what` came from outside: the frames' thread looks at the app, now and for a while after.
  pub fn kick(&self, what: &'static str) {
    *self.woken.lock().expect("lock poisoned") = Woken { any: true, outside: Some(what), asked: true };
    self.wake.notify_one();
  }
  /// The session has published a frame: as something from outside, but no hand's.
  pub fn published(&self) {
    let mut w = self.woken.lock().expect("lock poisoned");
    *w = Woken { any: true, outside: Some("a frame of the session's"), asked: w.asked };
    drop(w);
    self.wake.notify_one();
  }
  /// egui's build is there to be drawn.
  pub fn built(&self) {
    self.woken.lock().expect("lock poisoned").any = true;
    self.wake.notify_one();
  }
  /// The frames' thread with nothing new to draw, asleep until it is woken or `most` is over (`None`: until it is woken), and who
  /// woke it; `ended`, the run can go no further (its last generation, the universe's edge).
  pub fn rest(&self, most: Option<Duration>, ended: bool) -> Woken {
    self.ended.store(ended, Ordering::Relaxed);
    let w = self.sleep(most);
    self.ended.store(false, Ordering::Relaxed);
    w
  }
  /// The same with a frame owed, or that may be, which the window gives nothing to draw into.
  pub fn sleep(&self, most: Option<Duration>) -> Woken {
    let g = self.woken.lock().expect("lock poisoned");
    let mut g = match most {
      Some(d) => self.wake.wait_timeout_while(g, d, |w| !w.any).expect("lock poisoned").0,
      None => self.wake.wait_while(g, |w| !w.any).expect("lock poisoned"),
    };
    std::mem::take(&mut *g)
  }
  /// The frames' thread between two frames of a run that has fewer than the display shows (`view.cap`): asleep for `rest`, or
  /// until something comes that is no frame of the session's.
  pub fn between(&self, rest: Duration) -> Woken {
    let g = self.woken.lock().expect("lock poisoned");
    let mut g = self.wake.wait_timeout_while(g, rest, |w| !w.asked).expect("lock poisoned").0;
    std::mem::take(&mut *g)
  }
  /// The undocked panels' windows have something new to draw: the app has, or one of them.
  pub fn ring(&self) {
    *self.rung.lock().expect("lock poisoned") += 1;
    self.bell.notify_all();
  }
  /// An undocked panel's thread, asleep until the bell is rung past `heard`; how often it was rung by then.
  pub fn listen(&self, heard: u64) -> u64 {
    *self.bell.wait_while(self.rung.lock().expect("lock poisoned"), |n| *n == heard).expect("lock poisoned")
  }
}

/// What a timing run's watch has seen of the frames' thread, which presents a frame, or rests over a run that has come to its end.
/// Where it does neither the run is no timing: the thread is stuck, or the universe stands for a reason of another kind (its engines'
/// thread stopped, a key paused it).
#[derive(Clone, Copy, Debug)]
pub struct Watched {
  frames: u64,
  /// when it last did either
  at: f64,
}

impl Watched {
  pub fn from(now: f64, frames: u64) -> Watched {
    Watched { frames, at: now }
  }
  /// How long it has done neither at `now`, in seconds, having presented `frames` in all.
  pub fn stuck(&mut self, now: f64, frames: u64, wakes: &Wakes) -> f64 {
    if frames != self.frames || wakes.ended.load(Ordering::Relaxed) {
      *self = Watched::from(now, frames);
    }
    now - self.at
  }
}

// ---- the app's part -----------------------------------------------------------------------------------------------------

/// How a universe stands: what a person can change of it with no run and nothing in the background to show for it (a step is over
/// before anybody sees it begun), and what a stride leaves behind.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Standing {
  at: (u64, u128, u64),
  holder: EngineKind,
  held: Option<EngineKind>,
  left_out: Vec<EngineKind>,
  gpu: GpuState,
  halted: (Option<u64>, bool, bool),
}

impl Standing {
  fn of(st: &Status) -> Standing {
    Standing {
      at: (st.generation, st.population, st.origin),
      holder: st.holder,
      held: st.held,
      left_out: st.left_out.clone(),
      gpu: st.gpu.clone(),
      halted: (st.edge, st.end, st.stopped.is_some()),
    }
  }
}

impl App {
  /// A command from a person's hand, from Windows or from a thread of the program's own, that came at `now`. The app's clock is
  /// brought up to it first where nobody has looked for a while: what begins with the command (an arrow held, the name of a key
  /// shown) begins now, and not when the window fell asleep.
  pub fn hand(&mut self, now: f64, c: Command) {
    if now - self.now > 2.0 * LOOK {
      self.tick(now);
    }
    self.apply(c);
  }

  /// The chrome for egui to build: from here on, what is on screen of it.
  pub fn build(&mut self) -> Arc<Scene> {
    self.chrome_dirty = false;
    let s = Arc::new(self.scene());
    self.built = Some(s.clone());
    s
  }

  /// Whether the chrome built last says something else than it would now.
  fn chrome_is_old(&self) -> bool {
    self.built.as_deref().is_some_and(|b| *b != self.scene())
  }

  /// Whether the universe has stood for a while, with nothing going on ([`STOOD`]): what is drawn along time stands with it.
  pub(super) fn stood(&self) -> bool {
    self.stands.is_some_and(|t| self.now - t >= STOOD)
  }

  /// The session stands as `st` says at this tick, and work of the visuals' own goes on beside it (`times`) or not.
  pub(super) fn note_standing(&mut self, st: &Status, times: bool) {
    let here = Standing::of(st);
    let moved = self.stands_as.as_ref() != Some(&here);
    if moved {
      self.stands_as = Some(here);
    }
    let goes = times || Stir::runs(st).is_some() || Stir::works(st).is_some();
    self.stands = if goes { None } else { self.stands.filter(|_| !moved).or(Some(self.now)) };
  }

  /// What stirs the window now: the session has the status `st` and its newest frame's number is `newest`, where `shown` is on
  /// screen.
  pub fn stirs(&self, st: &Status, newest: u64, shown: u64) -> Stirs {
    let (now, l) = (self.now, self.levels());
    // what changed glows and falls back, and its sparks drift
    let glow = if l.afterglow || l.sparks { (l.fall as f64).max(if l.sparks { crate::compose::gpu::SPARK_LIFE as f64 } else { 0.0 }) + 0.05 } else { 0.0 };
    let v = &self.visuals;
    [
      Stir::runs(st),
      Stir::works(st),
      Stir::hand(self.held.len() + self.drag.is_some() as usize),
      Stir::saver(self.saver.as_ref()),
      Stir::job(self.opening.as_ref().map(|o| &o.job)),
      Stir::job(v.again.as_ref().filter(|a| !a.over()).map(|a| &a.job)),
      Stir::job(v.lengths.as_ref().filter(|l| !l.over()).map(|l| &l.job)),
      Stir::unshown("the session's newest frame", &shown, &newest),
      Stir::unshown("the chrome", &false, &self.chrome_dirty),
      Stir::unshown("the cell under the pointer", &self.pointed, &self.pointer_cell()),
      Stir::unshown("the visuals' marks", &self.marks_drawn, &self.marks_now()),
      Stir::unshown("the visuals' data", &v.news_drawn, &v.got.news()),
      Stir::moves("the glow of what changed", now, (self.changed_at.1, glow)),
      self.lights.back().and_then(|l| Stir::moves("the light in the dial's circuit", now, (l.0, circuit::through() as f64))),
      self.light_till(st.running).and_then(|ends| Stir::moves("light along the settings' wires", now, (ends - PULSES, PULSES))),
      self.key_shown.as_ref().and_then(|k| Stir::moves("the key shown", now, (k.1, super::saver::KEY_SHOWN + 0.05))),
      self.key_hit.filter(|_| self.help).and_then(|k| Stir::moves("the flash of the key pressed", now, (k.1, super::scene::KEY_FLASH + 0.05))),
      self.lanes_plays().and_then(|p| Stir::moves("Lanes", now, p)),
      self.epoch_plays().and_then(|p| Stir::moves("the epoch over the cells", now, p)),
      Stir::due("the guard against flashing", now, self.flash.until).filter(|_| self.settings.light.flash_guard),
      self.empty_since.and_then(|t| Stir::due("an empty view", now, t + super::empty::SAYS_EMPTY)),
      v.prints.stirs(),
    ]
    .into_iter()
    // (the spinner of a visual whose data are on their way)
    .chain(v.empties.iter().filter(|e| e.1.why.kind() == crate::nodata::Kind::Coming).map(|e| Stir::spins(now, v.waits.iter().find(|w| w.0 == e.0).map_or(self.started, |w| w.1))))
    .chain(self.awaits.iter().map(|w| Stir::spins(now, w.1)))
    .collect()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_wake_between_a_look_and_the_wait_is_not_lost() {
    let w = Wakes::default();
    w.kick("a key");
    assert_eq!(w.sleep(None).outside, Some("a key"), "at once, though it came before the wait");
    w.built();
    assert_eq!(w.sleep(None), Woken { any: true, ..Default::default() }, "a build of egui's comes from nobody outside");
    // (a build after a key hides nothing of the key)
    w.kick("a key");
    w.built();
    assert_eq!(w.sleep(None).outside, Some("a key"));
    assert_eq!(w.sleep(Some(Duration::from_millis(5))), Woken::default(), "and once taken, there is none");
  }

  /// spec: view.cap
  #[test]
  fn between_two_frames_of_a_capped_run_a_hand_wakes_it_and_a_frame_of_the_sessions_does_not() {
    let w = Wakes::default();
    w.published();
    let woken = w.between(Duration::from_millis(5));
    assert!(!woken.asked && woken.outside.is_some(), "the whole wait, and told of the frame: {woken:?}");
    // (a key before the wait, with a frame of the session's after it)
    w.kick("a key");
    w.published();
    assert!(w.between(Duration::from_secs(60)).asked, "at once");
    assert_eq!(w.between(Duration::from_millis(5)), Woken::default(), "and once taken, there is none");
  }

  #[test]
  fn a_stir_lasts_no_longer_than_it_may() {
    assert!(Stir::moves("a replay", 10.0, (0.0, 21.0)).is_some());
    assert!(Stir::moves("a replay", 21.0, (0.0, 21.0)).is_none());
    assert!(Stir::spins(LONGEST - 0.1, 0.0).is_some() && Stir::spins(LONGEST, 0.0).is_none());
    assert!(Stir::due("a guard", 1.0, 2.0).is_some() && Stir::due("a guard", 2.0, 2.0).is_none());
    assert!(Stir::due("never", 0.0, LONGEST + 1.0).is_none(), "a moment further off keeps nobody awake");
    // one that is due is looked for, and nothing is drawn for it
    let s: Stirs = [Stir::due("a guard", 1.0, 2.0)].into_iter().collect();
    assert!(s.lasts() && !s.draws(true));
  }
}
