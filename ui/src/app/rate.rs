//! How many frames a second a universe is drawn with while it plays, and what they cost it (ui/spec.html, Viewport: `view.cap`,
//! `view.cap-cost`).
//!
//! As shipped the display paces the frames, one a refresh. A person may have fewer: every frame ends a stride of the engines
//! and takes its time on the processor and on the graphics card, so that a run at full speed goes the faster the fewer there are.
//! Or more than the display shows, where the driver can show the newest of them at each refresh: what is on screen is then of a
//! moment ago and not of a refresh ago, and the frames drawn over cost the run what the others do.
//!
//! What paces the frames ([`Paced`]) is one for the session, which cuts them, and for the frames' thread, which draws them
//! ([`Due`]). A cap is on a run: what moves over a universe that stands has every refresh, and so has a hand on the view or on a
//! thing in the window.
//!
//! What a rate costs differs from universe to universe and from machine to machine, and no figure of the engines' says it: a frame
//! ends a stride, which is then shorter than the engines do best, its cells are cut on the session's thread, and what draws it
//! has the same graphics card and the same processors as they have. So it is measured, on the run itself and by turns
//! ([`Turns`]): each rate paces the run for a third of a second, one after another and back again, and the speed each had is
//! held against that with the fewest frames at the same moment. The run goes on meanwhile and loses nothing.
//!
//! The settings have the rates on a scale of equal ratios ([`Scale`]), whose post is held by the common ones and by the display's own,
//! with the speed left along it ([`RateScale`]).

use std::time::Duration;

use ghl::live::Frame;
use serde::{Deserialize, Serialize};

use super::*;
use crate::{
  settings::{Fps, FrameCap},
  work::Stamp,
};

/// How long after a person last moved the view it still counts as in hand, in seconds: from one notch of the wheel to the next.
const HAND: f64 = 0.3;

/// A cap this near the display's own rate, as a share of it, is that rate: two clocks almost alike would miss a refresh now and
/// then, and give nothing for it.
const ALIKE: f64 = 0.02;

/// What paces the window's frames while a universe plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Paced {
  /// the display: one a refresh, as the swapchain gives them
  #[default]
  Display,
  /// a clock slower than the display, a frame so long after the one before
  Clock(Duration),
  /// a clock faster than the display: each refresh shows the newest frame, and those before it were drawn for nothing
  Past(Duration),
}

impl Paced {
  /// By a cap, on a display that is refreshed every `display`, whose driver can show the newest of more frames than that or
  /// not (`past`).
  pub fn by(cap: FrameCap, display: Duration, past: bool) -> Paced {
    let FrameCap::At(n) = cap else { return Paced::Display };
    let (every, own) = (n.every(), display.as_secs_f64());
    let of = every.as_secs_f64() / own.max(1e-6);
    if of > 1.0 + ALIKE {
      Paced::Clock(every)
    } else if of < 1.0 - ALIKE && past {
      Paced::Past(every)
    } else {
      Paced::Display
    }
  }

  /// The least time between two frames, on a display that is refreshed every `display`.
  pub fn every(self, display: Duration) -> Duration {
    match self {
      Paced::Display => display,
      Paced::Clock(d) | Paced::Past(d) => d,
    }
  }

  /// Whether more frames are drawn than the display shows.
  pub fn past(self) -> bool {
    matches!(self, Paced::Past(_))
  }
}

/// When the next frame of a run is due, as the frames' thread keeps it. The frames keep to the times a clock would have them at,
/// so that one that came late takes nothing from how many there are in a second; after one that came later than a whole frame's
/// time the clock begins anew, and none come in a burst.
#[derive(Clone, Copy, Debug, Default)]
pub struct Due {
  next: f64,
}

impl Due {
  /// How long, from `now`, until the next may be drawn; none where it may at once.
  pub fn rest(&self, p: Paced, now: f64) -> Option<f64> {
    match p {
      Paced::Display => None,
      // (never longer than one frame's time: the clock before may have been a slower one)
      Paced::Clock(d) | Paced::Past(d) => Some((self.next - now).min(d.as_secs_f64())).filter(|&r| r > 0.0),
    }
  }

  /// One is drawn at `now`.
  pub fn drawn(&mut self, p: Paced, now: f64) {
    self.next = match p {
      Paced::Display => now,
      Paced::Clock(d) | Paced::Past(d) => {
        let every = d.as_secs_f64();
        every + if now - self.next < every { self.next.min(now) } else { now }
      }
    };
  }
}

// ---- past the display's rate ---------------------------------------------------------------------------------------------

/// How long a time between two frames is tried before it is judged, in seconds; what of that does not count, for the stride under way;
/// and what does not where the swapchain is another meanwhile.
const TRIED: f64 = 0.3;
const TRY_SETTLES: f64 = 0.1;
const SWAP_SETTLES: f64 = 0.3;
/// How long the time between two frames settled on is left alone, in seconds; and how many steps back it is then found from again, all
/// past the display's rate: what the universe is made of has changed, it may be.
const REACH_AGAIN: f64 = 20.0;
const REACH_BACK: usize = 3;
/// How long a run that was taken past the display's rate in vain is left alone, in seconds: the first time, for that may have met a long
/// step or the engines' race; four times as long after each time more in a row; and at the most. (Each try has the swapchain made anew
/// twice, which holds a tenth of a second up.)
const VAIN_AGAIN: f64 = 4.0;
const VAIN_MOST: f64 = 300.0;
/// How long a run has played before it is taken anywhere, in seconds: at first the engines race.
const REACH_WARMS: f64 = 1.0;
/// A run that has fewer new frames than this part of the display's refreshes has no more to show, whatever is asked: it goes at a speed
/// it keeps, or by long steps.
const ENOUGH: f64 = 0.6;
/// A run past the display's rate at less than this part of the speed it had at the display's own pace came apart, whatever each step said
/// of the one before.
const CAME_APART: f64 = 0.35;

/// How a run was at one time between two frames: the frames a second with something new in them, and the generations a second.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Reading {
  frames: f64,
  speed: f64,
}

impl Reading {
  /// Whether more frames than at `other` were worth their price. The `first` past the display's pace are what a person asked for: there
  /// were more, and the run did not come apart for them. A further step has to add half as large a part again of the frames as it takes of
  /// the speed: by less than that it is a matter of chance which of the two a run comes to, and what it costs is not what was told.
  /// (On a display of 500 Hz the first gave a fifth to a third more of them for a fifth of the speed; the second, of squares.rle, a tenth for
  /// a seventh, and of the movie of a computer, a fifth for a third and over.)
  fn pays(&self, other: Reading, first: bool) -> bool {
    let (more, less) = (self.frames / other.frames - 1.0, 1.0 - self.speed / other.speed.max(1.0));
    more > 0.03 && less < 0.45 && (first || 1.5 * less < more)
  }
}

/// The frames there have been: those the window drew (none, where there is no window), and those the session cut; and the
/// generation. A window draws some for what fades over the cells as well, with no new generation in them, and a session cuts some
/// that none is drawn of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Frames {
  drawn: Option<u64>,
  cut: u64,
  generation: u64,
}

/// What is done to find the shortest time between two frames.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Doing {
  /// nothing, till then
  Rests(f64),
  /// how the run is at the step it has come to
  Here,
  /// how it is a step on, held against what it was here
  On(Reading),
}

/// How far past the display's rate a run is taken. The window draws no more frames than it can beside the engines on one graphics
/// card (on a display of 500 Hz some 570 to 625 a second with the board as shipped, 740 with the readout alone, whatever more was asked); and
/// a session asked for too many has strides so short that what each costs before its first generation is all of its time: with a frame every 1.6 ms squares.rle had four fifths of the speed it has
/// at the display's pace, every 1.28 ms seven tenths, every 1.02 ms a seventh (research/logs/2026-12-25/frame-rate). So the time between two
/// frames goes from the display's own towards the one asked for, a step at a time, as long as the frames each step adds are worth the speed it
/// takes; and now and then the last of these steps are taken again.
#[derive(Clone, Debug, Default)]
pub struct Reach {
  /// what it was found for: another window, display or speed has another
  of: Option<ReachOf>,
  /// the times between two frames that are tried, in seconds, each shorter than the one before; before the first of them the display
  /// paces the frames
  steps: Vec<f64>,
  /// how many new frames a second at the display's own pace are enough to take it further ([`ENOUGH`]), and the generations a second it
  /// had there last
  enough: f64,
  own: f64,
  /// the step it has come to: 0, the display's own pace; and how many times in a row it was taken further than that in vain
  at: usize,
  vain: u32,
  doing: Option<Doing>,
  /// since when what is tried counts, and the frames there were by then
  counts: f64,
  from: Option<(f64, Frames)>,
}

/// What the most frames there can be hang on, beside the universe: the speed asked for, the display's own rate, HDR output on or off,
/// the window's size in pixels, and whether the graphics card's kernels are still being compiled.
type ReachOf = (Asked, Duration, bool, (f64, f64), bool);

impl Reach {
  /// Nothing is known yet of `of`, where one frame every `asked` is wanted on a display refreshed every `display`.
  fn new(of: ReachOf, asked: Duration, display: Duration) -> Reach {
    let (asked, mut d) = (asked.as_secs_f64(), display.as_secs_f64());
    let mut steps = Vec::new();
    while d > 1.02 * asked {
      // (by large steps while a frame's time is far longer than what a stride costs before its first generation; the last no smaller than
      // the others)
      let next = if d > 0.0033 { d / 1.5 } else { 0.8 * d };
      d = if next < 1.1 * asked { asked } else { next };
      steps.push(d);
    }
    Reach { of: Some(of), steps, enough: ENOUGH / display.as_secs_f64().max(1e-6), ..Default::default() }
  }

  /// The step the run is at now.
  fn step(&self) -> usize {
    self.at + matches!(self.doing, Some(Doing::On(_))) as usize
  }

  /// The time between two frames now, for a rate of one every `asked`; none, the display paces them.
  fn every(&self, asked: Duration) -> Option<Duration> {
    let step = self.step().checked_sub(1)?;
    Some(asked.max(Duration::from_secs_f64(self.steps[step])))
  }

  /// Whether it is found as of `now`: nothing is being tried or is to be by then, nor was the first try, which may have met anything,
  /// the only one and in vain.
  fn found(&self, now: f64) -> bool {
    matches!(self.doing, Some(Doing::Rests(until)) if now < until) && (self.at > 0 || self.vain != 1)
  }

  /// Whether it was found, or is being found, for `of`, and for as many frames as one every `asked`.
  fn is_for(&self, of: ReachOf, asked: Duration) -> bool {
    self.of == Some(of) && self.steps.last().is_none_or(|&d| asked.as_secs_f64() > 0.99 * d)
  }

  /// The frames there have been by `now`, each sent in so many `parts`. Whether another time between two frames is tried from here on.
  fn seen(&mut self, now: f64, frames: Frames, parts: u32) -> bool {
    let doing = *self.doing.get_or_insert_with(|| {
      self.counts = now + REACH_WARMS;
      Doing::Here
    });
    if let Doing::Rests(until) = doing {
      if now >= until {
        self.at = self.at.saturating_sub(REACH_BACK).max(self.at.min(1));
        self.does(Doing::Here, now);
      }
      return now >= until;
    }
    if now < self.counts {
      return false;
    }
    let Some((t, was)) = self.from else {
      self.from = Some((now, frames));
      return false;
    };
    let secs = now - t;
    if secs < TRIED {
      return false;
    }
    let cut = frames.cut.saturating_sub(was.cut);
    let new = frames.drawn.zip(was.drawn).map_or(cut, |(a, b)| cut.min(a.saturating_sub(b)));
    // (a time in which none came is a long step's, and says nothing)
    if new < 2 {
      self.from = Some((now, frames));
      return false;
    }
    let had = Reading { frames: new as f64 / secs, speed: frames.generation.saturating_sub(was.generation) as f64 / secs };
    if self.step() == 0 {
      self.own = had.speed;
    }
    let apart = had.speed < CAME_APART * self.own;
    if let Doing::On(here) = doing {
      if apart || !had.pays(here, self.at == 0) {
        self.vain = if self.at == 0 { self.vain + 1 } else { 0 };
        let rests = if self.at == 0 { (VAIN_AGAIN * 4f64.powi(self.vain as i32 - 1)).min(VAIN_MOST) } else { REACH_AGAIN };
        self.does(Doing::Rests(now + rests), now);
        return true;
      }
      self.at += 1;
    } else if apart {
      // (or the universe is another by now than when it had that speed: which of the two shows there)
      self.at = 0;
      self.does(Doing::Here, now);
      return true;
    }
    if self.at == 0 && had.frames * (parts.max(1) as f64) < self.enough {
      self.does(Doing::Rests(now + VAIN_AGAIN), now);
      return false;
    }
    let on = self.at < self.steps.len();
    self.does(if on { Doing::On(had) } else { Doing::Rests(now + REACH_AGAIN) }, now);
    on
  }

  fn does(&mut self, d: Doing, now: f64) {
    self.doing = Some(d);
    // (between the display's own pace and the first step past it the swapchain is made anew)
    self.counts = now + if self.step() < 2 { SWAP_SETTLES } else { TRY_SETTLES };
    self.from = None;
  }

  /// The run stands, or another rate paces it: what was counted says nothing of what comes, and a step that was being tried is not kept to
  /// unseen.
  fn pauses(&mut self, now: f64) {
    if let Some(Doing::On(_)) = self.doing {
      self.doing = Some(Doing::Here);
    }
    self.from = None;
    self.counts = self.counts.max(now + TRY_SETTLES);
  }
}

// ---- the rates to choose among ------------------------------------------------------------------------------------------

/// The rates named under the settings' scale beside the display's own, which are those measured: each twice the one before, or nearly,
/// from a picture that still moves, and by half that past the rate of the fastest displays, where a few frames more cost the most. The
/// last is no cap.
pub const OFFERED: [u32; 8] = [30, 60, 120, 240, 500, 750, 1000, 2000];
/// The others that hold the scale's post as it comes by: what displays are refreshed at.
const OTHERS: [u32; 5] = [75, 90, 144, 165, 360];
/// One of all these as near the display's own as this, as a share of it, is left out: the display's stands in its place.
const NEAR: f64 = 0.1;

/// A rate a person may choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate {
  pub cap: FrameCap,
  /// the frames a second it stands for
  pub fps: u32,
}

/// The frames a second of a display refreshed every `display`, a whole number of them.
fn own_fps(display: Duration) -> u32 {
  (1.0 / display.as_secs_f64().max(1e-6)).round() as u32
}

/// Those of `of` that the display's own does not stand in place of.
fn beside(of: &'static [u32], display: Duration) -> impl Iterator<Item = Rate> {
  let own = 1.0 / display.as_secs_f64().max(1e-6);
  of.iter().filter(move |&&n| (n as f64 / own - 1.0).abs() > NEAR).map(|&n| Rate { cap: FrameCap::At(Fps::new(n)), fps: n })
}

/// The rates to choose among by name on a display refreshed every `display`, the fewest frames first: those offered, the display's
/// own, and `chosen` where it is none of these.
pub fn rates(display: Duration, chosen: FrameCap) -> Vec<Rate> {
  let mut v: Vec<Rate> = beside(&OFFERED, display).collect();
  v.push(Rate { cap: FrameCap::Display, fps: own_fps(display) });
  // (one like the display's own is the display's: `ALIKE`)
  if let FrameCap::At(n) = chosen {
    if Paced::by(chosen, display, true) != Paced::Display && v.iter().all(|r| r.cap != chosen) {
      v.push(Rate { cap: chosen, fps: n.get() });
    }
  }
  v.sort_by_key(|r| (r.fps, r.cap != FrameCap::Display));
  v
}

/// Where the rates lie on the settings' scale, on which equal ratios are equally far: from the fewest frames, 0, to no cap, 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
  least: f64,
}

impl Scale {
  /// That for a display refreshed every `display`: from the fewest frames there may be, or its own where those are fewer.
  pub fn of(display: Duration) -> Scale {
    Scale { least: own_fps(display).clamp(1, Fps::LEAST.get()) as f64 }
  }
  /// How many times the fewest the most are, as a power of e.
  fn length(self) -> f64 {
    (Fps::MOST.get() as f64 / self.least).ln()
  }
  pub fn at(self, fps: u32) -> f32 {
    ((fps.max(1) as f64 / self.least).ln() / self.length()).clamp(0.0, 1.0) as f32
  }
  /// The frames a second `at` of it, as a person may choose them: a whole number.
  pub fn fps(self, at: f32) -> u32 {
    self.frames(at).round() as u32
  }
  /// The same in full: a whole number where it is as near one as a place on it can be told.
  pub fn frames(self, at: f32) -> f64 {
    let n = self.least * (at.clamp(0.0, 1.0) as f64 * self.length()).exp();
    if (n - n.round()).abs() < 0.01 {
      n.round()
    } else {
      n
    }
  }
}

// ---- what they cost -----------------------------------------------------------------------------------------------------

/// How long a rate paces the run at a stretch while they are measured, in seconds.
pub const TURN: f64 = 0.35;
/// What of a turn after another rate's does not count: the stride under way, and what the engines keep of how long a stride may be.
const SETTLES: f64 = 0.1;
/// The turns each rate has, every second round in the opposite order: a universe that grows steadily faster or slower favours none.
pub const ROUNDS: usize = 4;
/// How long a run has played at full speed before its first turn, in seconds: its engines race, and those of the graphics card join
/// them.
pub const WARMS: f64 = 2.0;
/// How long it is thought to take before the first turn to find how many frames there can be past the display's rate ([`Reach`]), in
/// seconds: the most frames of the rates pace the run meanwhile.
const REACHES: f64 = 4.5;
/// How long a warm run waits at the most for that, in seconds: past a slow display there are more steps to take.
const WAITS: f64 = 10.0;
/// How much longer than its time a turn lasts at the most to have two frames, in seconds: a large frame of the host's is sent in parts, and
/// takes a quarter of a second on a slow display.
const LASTS: f64 = 0.7;
/// Where the middle half of a rate's turns lies further apart than this, as a part of what they say, they say nothing: a universe the
/// recursion leaps through goes twenty times as fast in one turn as in the next, whatever its frames. (Of steady ones they lay within
/// a tenth.)
const APART: f64 = 0.3;
/// How long the settings show the rates, or a rate has been chosen, before it is measured unasked, in seconds: longer than from
/// one repeat of a held key to the next.
const UNASKED: f64 = 0.4;

/// What a rate costs a run at full speed, as it was measured.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cost {
  /// the frames a second asked, and those that were drawn
  pub fps: u32,
  pub drawn: f32,
  /// the generations a second, and what they are of those with the fewest frames, in the middle of its turns
  pub speed: f64,
  pub share: f32,
  /// how far apart the middle half of its turns lie, as a share of the same
  pub spread: f32,
  /// on which day
  #[serde(default)]
  pub day: String,
}

/// What the cost of a frame hangs on beside the universe.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct On {
  /// the window's size in pixels, and HDR output
  pub px: (u32, u32),
  pub hdr: bool,
  /// the engine the run is held on, and those left out of the race
  pub held: Option<String>,
  pub left_out: Vec<String>,
}

impl On {
  /// In words, as far as it is another than `now`.
  fn beside(&self, now: &On) -> String {
    let mut w = String::new();
    if self.px != now.px {
      w += &format!(", in a window of {} × {}", self.px.0, self.px.1);
    }
    if self.hdr != now.hdr {
      w += if self.hdr { ", with HDR output" } else { ", without HDR output" };
    }
    if self.held != now.held {
      w += &self.held.as_ref().map_or(", held on no engine".to_string(), |e| format!(", held on {e}"));
    }
    if self.left_out != now.left_out {
      w += if self.left_out.is_empty() { ", with every engine in the race" } else { ", with other engines left out" };
    }
    w
  }
}

/// What the rates cost the universe they were measured on last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Costs {
  /// the pattern by its name, its file where it has one, its rule
  pub of: String,
  pub file: Option<String>,
  pub rule: String,
  pub on: On,
  /// the fewest frames first
  pub costs: Vec<Cost>,
  /// the rates of which nothing could be told: with them the run's speed changed by itself by far more than a frame costs
  pub uneven: Vec<u32>,
}

/// The value at `x` between those of `v`, in order: in proportion between two of them, the first's before it, none past the last.
fn between(v: &[(u32, f32)], x: f64) -> Option<f32> {
  let k = v.iter().position(|m| m.0 as f64 >= x)?;
  let (a, b) = (v[k.saturating_sub(1)], v[k]);
  Some(if k == 0 { b.1 } else { a.1 + (b.1 - a.1) * ((x - a.0 as f64) / (b.0 - a.0) as f64) as f32 })
}

impl Costs {
  pub fn at(&self, fps: u32) -> Option<&Cost> {
    self.costs.iter().find(|c| c.fps == fps)
  }
  /// The rate the run is fastest at, of those measured.
  fn best(&self) -> Option<&Cost> {
    self.costs.iter().filter(|c| c.share > 0.0).max_by(|a, b| a.share.total_cmp(&b.share))
  }
  /// The speed at each of the rates measured, as a share of the best's.
  fn speeds(&self) -> Vec<(u32, f32)> {
    let best = self.best().map_or(1.0, |b| b.share);
    self.costs.iter().map(|c| (c.fps, c.share / best)).collect()
  }
  /// The speed left at `fps`, as a share of the best's, and whether it was measured: between two rates that were, every frame
  /// costs the same.
  pub fn left(&self, fps: u32) -> Option<(f32, bool)> {
    self.best()?;
    let told = self.at(fps).is_some();
    between(&self.speeds(), fps as f64).filter(|_| told || self.costs.len() > 1 && !self.uneven.contains(&fps)).map(|l| (l, told))
  }
  /// How much slower the run is at `fps` than at the best of the rates, where it was measured: none, 0; as much as nothing, 1.
  pub fn loss(&self, fps: u32) -> Option<f32> {
    self.left(fps).filter(|l| l.1).map(|l| 1.0 - l.0)
  }

  /// These with what was measured since: joined by a rate that both have, where that had about the speed it has now, on the same universe in
  /// the same window; else the older ones are given up.
  fn with(&mut self, mut new: Costs) {
    let same = (&self.of, &self.file, &self.rule, &self.on) == (&new.of, &new.file, &new.rule, &new.on);
    let both = new.costs.iter().filter_map(|c| Some((self.at(c.fps)?, c))).find(|(was, is)| same && (0.8..1.25).contains(&(is.speed / was.speed)));
    let Some(scale) = both.map(|(was, is)| was.share / is.share).filter(|k| k.is_finite() && *k > 0.0) else {
      *self = new;
      return;
    };
    new.costs.iter_mut().for_each(|c| (c.share, c.spread) = (c.share * scale, c.spread * scale));
    self.costs.retain(|c| new.at(c.fps).is_none() && !new.uneven.contains(&c.fps));
    self.uneven.retain(|&n| new.at(n).is_none() && !new.uneven.contains(&n));
    self.costs.extend(new.costs);
    self.uneven.extend(new.uneven);
    self.costs.sort_by_key(|c| c.fps);
  }
}

/// A frame of the session's: when it was cut (in seconds since some moment, the same for all), at which generation, its number; when it
/// was seen, how many times the window had drawn by then, and in how many of these a frame is sent.
#[derive(Clone, Copy, Debug)]
struct Cut {
  at: f64,
  generation: u64,
  seq: u64,
  seen: f64,
  draws: u64,
  parts: u32,
}

/// What a turn had.
#[derive(Clone, Copy, Debug)]
struct Had {
  /// the middle of it, in seconds since the same moment as its frames'
  at: f64,
  /// the generations a second, and the frames a second drawn
  speed: f64,
  drawn: f64,
}

/// How a universe stood that was set to play for a measurement.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Before {
  playing: bool,
  asked: Asked,
  /// at the generation a rewind goes back to
  home: bool,
}

/// Rates measured by turns on the run itself.
#[derive(Clone, Debug)]
pub struct Turns {
  /// the one with the fewest frames first
  rates: Vec<Rate>,
  /// asked for, not begun by itself for the rate chosen
  pub all: bool,
  /// the window and the engine it was begun with
  on: On,
  /// the turn it is, of [`ROUNDS`] for each rate; when it began to count, and when it ends
  turn: usize,
  counts: f64,
  ends: f64,
  /// the first of its frames with a new generation and the newest of them, of those cut since it counts; and the generation of the frame
  /// looked at last
  frames: Option<(Cut, Cut)>,
  generation: Option<u64>,
  /// what each rate's turns had; none of a turn in which no two frames came with a new generation each
  had: Vec<Vec<Option<Had>>>,
  before: Option<Before>,
  /// before the first turn, the rate that paces the run; since when, and how long it is thought to be, in seconds; and since when the run
  /// is warm
  first: Option<FrameCap>,
  begun: f64,
  guess: f64,
  waits: Option<f64>,
  /// the last of the rates has more frames drawn than the display shows
  past: bool,
  /// the two of the rates, one after the other, between which the swapchain is another
  swaps: Option<(usize, usize)>,
  /// the moment its frames' times are counted from
  zero: Stamp,
}

impl Turns {
  /// `rates` measured from `now` on, of a run that is warm after `warm` seconds more; `past`, the last of them would have more frames
  /// drawn than the display shows, and how many that can be is `known` or not.
  fn new(rates: Vec<Rate>, all: bool, before: Option<Before>, (past, known): (bool, bool), warm: f64, now: f64) -> Turns {
    let had = vec![Vec::with_capacity(ROUNDS); rates.len()];
    let guess = warm + if past && !known { REACHES } else { 0.0 };
    let first = (guess > 0.0).then(|| rates[if past { rates.len() - 1 } else { 0 }].cap);
    let own = rates.iter().position(|r| r.cap == FrameCap::Display).filter(|&k| past && k + 1 < rates.len());
    let swaps = own.map(|k| (k, k + 1));
    Turns {
      rates,
      all,
      on: On::default(),
      turn: 0,
      counts: now + SETTLES,
      ends: now + SETTLES + TURN,
      frames: None,
      generation: None,
      had,
      before,
      first,
      begun: now,
      guess,
      waits: None,
      past,
      swaps,
      zero: Stamp::now(),
    }
  }

  /// Whose turn the `turn`th is: a round in order, the next the other way.
  fn whose(&self, turn: usize) -> usize {
    let (round, k) = (turn / self.rates.len(), turn % self.rates.len());
    if round.is_multiple_of(2) {
      k
    } else {
      self.rates.len() - 1 - k
    }
  }

  /// How long a turn takes before it counts, after one of another rate: longer where one of them is past the display's rate and the
  /// other the display's own, for which the swapchain is another.
  fn settles(&self, turn: usize) -> f64 {
    let (k, before) = (self.whose(turn), turn.checked_sub(1).map(|t| self.whose(t)));
    match before {
      Some(b) if b == k => 0.0,
      Some(b) if self.swaps == Some((b.min(k), b.max(k))) => SWAP_SETTLES,
      _ => SETTLES,
    }
  }

  /// Whether the first turn has not begun yet.
  fn warms(&self) -> bool {
    self.first.is_some()
  }

  /// The rate that paces the run now.
  pub fn cap(&self) -> FrameCap {
    self.first.unwrap_or(self.rates[self.whose(self.turn)].cap)
  }

  /// How far it is at `now`, and how long it takes, in seconds: as it is thought before the first turn, which may begin sooner or later.
  pub fn progress(&self, now: f64) -> (f64, f64) {
    let n = self.rates.len() * ROUNDS;
    let left = |turns: usize| (n - turns..n).map(|t| TURN + self.settles(t)).sum::<f64>();
    let total = left(n) + self.guess;
    if self.warms() {
      return ((now - self.begun).clamp(0.0, self.guess), total);
    }
    ((total - left(n - 1 - self.turn) - (self.ends - now).max(0.0)).clamp(0.0, total), total)
  }

  /// Whether every rate has had all its turns.
  fn over(&self) -> bool {
    self.had.iter().all(|h| h.len() == ROUNDS)
  }

  /// Whether the run keeps to about one speed with the fewest frames.
  fn steady(&self) -> bool {
    let mut v: Vec<f64> = self.had[0].iter().flatten().map(|h| h.speed).collect();
    v.len() == self.had[0].len() && !v.is_empty() && part(&mut v, 0.75) - part(&mut v, 0.25) <= APART * part(&mut v, 0.5)
  }

  /// The turn begun anew at `now`: what paced the run meanwhile was a hand.
  fn again(&mut self, now: f64) {
    (self.counts, self.ends, self.frames) = (now + SETTLES, now + SETTLES + TURN, None);
  }

  /// Whether the first turn begins at `now`: as soon as the run is `warm` and it is `found` how many frames there can be, or has been
  /// waited for.
  fn begins(&mut self, now: f64, warm: bool, found: bool) -> bool {
    if !warm {
      self.waits = None;
      return false;
    }
    let since = *self.waits.get_or_insert(now);
    let begins = found || !self.past || now >= since + WAITS;
    if begins {
      self.first = None;
      self.again(now);
    }
    begins
  }

  /// The session's newest frame `f`, as it is looked at at `now`, the window having drawn so many times by then, `parts` for a frame.
  fn sees(&mut self, now: f64, f: &Frame, draws: u64, parts: u32) -> Option<bool> {
    let at = Stamp::of(f.at);
    self.look(now, at.elapsed().as_secs_f64(), Cut { at: at.since(self.zero).as_secs_f64(), generation: f.generation, seq: f.seq, seen: now, draws, parts })
  }

  /// The newest frame at `now`, `age` seconds old. True where a turn is over with it, false where nothing is; the last turn
  /// over, `None`.
  fn look(&mut self, now: f64, age: f64, cut: Cut) -> Option<bool> {
    // (one cut before the turn counts is of the rate before; and from one that landed further to another that did, a run that leaps has the
    // speed it has)
    let new = self.generation.replace(cut.generation) != Some(cut.generation);
    if new && now >= self.counts && age <= now - self.counts {
      match &mut self.frames {
        None => self.frames = Some((cut, cut)),
        Some((_, last)) => *last = cut,
      }
    }
    let two = self.frames.is_some_and(|(a, b)| b.seq > a.seq);
    // (waited for only while every turn before had two: a run that leaps is not measured all the longer for it)
    let waits = || !two && now < self.ends + LASTS && self.had.iter().flatten().all(Option::is_some);
    if now < self.ends || waits() {
      return Some(false);
    }
    let had = self.frames.take().and_then(|(a, b)| {
      let (secs, seen) = (b.at - a.at, b.seen - a.seen);
      let (ran, drawn) = (b.generation.saturating_sub(a.generation) as f64, b.draws.saturating_sub(a.draws) as f64 / b.parts.max(1) as f64);
      (two && secs > 0.0 && seen > 0.0).then(|| Had { at: (a.at + b.at) / 2.0, speed: ran / secs, drawn: drawn / seen })
    });
    let (who, next) = (self.whose(self.turn), self.turn + 1);
    self.had[who].push(had);
    if next == self.rates.len() * ROUNDS {
      return None;
    }
    let settles = self.settles(next);
    (self.turn, self.counts, self.ends) = (next, now + settles, now + settles + TURN);
    Some(true)
  }

  /// The speed with the fewest frames at the moment `t`, between its turn before and the one after.
  fn least_at(&self, t: f64) -> Option<f64> {
    let v: Vec<(f64, f64)> = self.had[0].iter().flatten().filter(|h| h.speed > 0.0).map(|h| (h.at, h.speed.ln())).collect();
    let k = v.iter().position(|h| h.0 >= t).unwrap_or(v.len());
    Some(
      match (k.checked_sub(1).map(|k| v[k]), v.get(k)) {
        (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0),
        (a, b) => a.or(b.copied())?.1,
      }
      .exp(),
    )
  }

  /// What the turns so far say each rate costs, of those that had as many as `turns`: the speed of every turn held against that with
  /// the fewest frames at the same moment. And the rates of which they say nothing: their turns say each another thing ([`APART`]), or
  /// there is one in which no generation came, and the run leaps; all of them, where that is so of most.
  fn costs(&self, turns: usize) -> (Vec<Cost>, Vec<u32>) {
    let (mut told, mut uneven) = (Vec::new(), Vec::new());
    for (rate, had) in self.rates.iter().zip(&self.had).filter(|r| r.1.len() >= turns.max(1)) {
      let ran: Vec<Had> = had.iter().flatten().copied().filter(|h| h.speed > 0.0).collect();
      let mut shares: Vec<f64> = ran.iter().filter_map(|h| Some(h.speed / self.least_at(h.at)?)).collect();
      if shares.len() < had.len() {
        uneven.push(rate.fps);
        continue;
      }
      let share = part(&mut shares, 0.5);
      let spread = part(&mut shares, 0.75) - part(&mut shares, 0.25);
      if spread > APART * share {
        uneven.push(rate.fps);
        continue;
      }
      let (mut speeds, mut drawn): (Vec<f64>, Vec<f64>) = ran.iter().map(|h| (h.speed, h.drawn)).unzip();
      told.push(Cost { fps: rate.fps, drawn: part(&mut drawn, 0.5) as f32, speed: part(&mut speeds, 0.5), share: share as f32, spread: spread as f32, day: String::new() });
    }
    // (the first is held against itself, and says nothing of how even the run is)
    let others = |n: usize| n.saturating_sub(1);
    if 2 * others(told.len()) < others(told.len() + uneven.len()) {
      uneven.extend(told.drain(..).map(|c| c.fps));
    }
    (told, uneven)
  }
}

/// The value under which the part `q` of `v` lies, between two of them in proportion.
fn part(v: &mut [f64], q: f64) -> f64 {
  v.sort_unstable_by(f64::total_cmp);
  let at = q * (v.len() - 1) as f64;
  let (i, f) = (at.floor() as usize, at.fract());
  v[i] + f * (v[(i + 1).min(v.len() - 1)] - v[i])
}

// ---- the settings' page -------------------------------------------------------------------------------------------------

/// The setting's name, what it says of itself, and the button's names.
pub const FRAMES: &str = "Frames a second while a universe plays, at most";
pub const FRAMES_ABOUT: &str = "Every frame takes time from the engines: at full speed (max) fewer frames make a faster run; at a speed it \
keeps they cost nothing. Past the display's rate each refresh shows a newer generation, and the frames between are drawn for nothing. \
Panning, zooming or dragging a panel gets every refresh whatever is chosen.";
pub const MEASURE: &str = "Measure what each costs";
pub const MEASURE_PLAYING: &str = "Play at full speed and measure what each costs";
pub const STOP: &str = "Stop measuring";

/// The page's settings, by their place on it.
const RATE: usize = 0;
const BUTTON: usize = 2;

/// Where fewer frames than this part of those asked are drawn, it is said how many.
const FEWER: f32 = 0.85;

/// A rate that holds the scale's post as it comes by.
#[derive(Clone, Debug, PartialEq)]
pub struct RateStop {
  pub fps: u32,
  /// its name, where it is written under the scale
  pub name: Option<String>,
  /// how much slower the run is at it than at the best, where that was measured
  pub loss: Option<String>,
  /// it cannot be chosen here
  pub off: bool,
}

/// The rates as the settings show them: a scale from the fewest frames to no cap, how fast the run is along it as far as that was
/// measured, and the one chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct RateScale {
  pub scale: Scale,
  /// the one chosen: how many, in words, what there is to say of it, and what it costs
  pub fps: u32,
  pub name: String,
  pub beside: String,
  pub cost: String,
  /// the display's own, as shipped; and the most that can be chosen here
  pub own: u32,
  pub most: u32,
  /// the fewest frames first
  pub stops: Vec<RateStop>,
  /// the speed at the rates measured, as a share of the best's, the fewest frames first; and whether that is of another universe
  pub speed: Vec<(u32, f32)>,
  pub elsewhere: bool,
}

impl RateScale {
  /// Where the post is for a pointer `at` of the scale: at the stop nearest to it, where one is within `near`, else there.
  pub fn held(&self, at: f32, near: f32) -> f32 {
    let at = at.clamp(0.0, self.scale.at(self.most));
    let stops = self.stops.iter().filter(|s| !s.off).map(|s| self.scale.at(s.fps));
    stops.min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs())).filter(|s| (s - at).abs() <= near).unwrap_or(at)
  }
  /// The next stop from the one chosen, to more frames (`up`) or to fewer.
  pub fn next(&self, up: bool) -> Option<f32> {
    let mut on = self.stops.iter().filter(|s| !s.off && if up { s.fps > self.fps } else { s.fps < self.fps });
    let next = if up { on.next() } else { on.next_back() };
    next.map(|s| self.scale.at(s.fps))
  }
  /// The speed left at `at` of the scale, as a share of the best's: none past the rates measured.
  pub fn left(&self, at: f32) -> Option<f32> {
    between(&self.speed, self.scale.frames(at)).filter(|_| self.speed.len() > 1)
  }
  /// The rate at `at` of the scale and what it costs, in words.
  pub fn said(&self, at: f32) -> String {
    let fps = self.scale.fps(at);
    let left = left_words(self.left(at).map(|l| (l, self.speed.iter().any(|m| m.0 == fps))));
    if left.is_empty() {
      rate_name(fps)
    } else {
      format!("{}, {left}", rate_name(fps))
    }
  }
}

/// The settings showing the rates: which one was in force when they were looked at last and since when; the window and the engine
/// then; the rates measured since they were opened, or left alone by a person; and whether the run keeps the speed asked for.
#[derive(Clone, Debug)]
pub(super) struct Shown {
  rate: Rate,
  since: f64,
  on: On,
  had: Vec<u32>,
  keeps: bool,
}

/// A rate in words: so many, or as many as there can be.
fn rate_name(fps: u32) -> String {
  if fps >= Fps::MOST.get() {
    "no cap".into()
  } else {
    values::group(fps)
  }
}

/// A loss as a whole number of hundredths, which it is worth.
fn percent(loss: f32) -> u32 {
  (loss * 100.0).round().max(0.0) as u32
}

/// A loss in words: how much slower than the best of the rates.
fn loss_words(loss: f32) -> String {
  match percent(loss) {
    0 => "the fastest".into(),
    n => format!("{n} % slower"),
  }
}

/// What is left of the speed in words, where it is known: as it was measured, or about as much.
fn left_words(left: Option<(f32, bool)>) -> String {
  match left {
    Some((l, told)) if !told && percent(1.0 - l) > 0 => format!("about {}", loss_words(1.0 - l)),
    Some((l, _)) => loss_words(1.0 - l),
    None => String::new(),
  }
}

/// A speed in words, to the three digits it is worth.
fn speed_words(v: f64) -> String {
  let unit = 10f64.powi((v.max(1.0).log10().floor() as i32 - 2).max(0));
  values::rate((v / unit).round() * unit)
}

/// Seconds in words, a whole number of them.
fn secs(t: f64) -> String {
  format!("{:.0} s", t.ceil())
}

impl Cost {
  /// The frames a second that were drawn, where they were far fewer than those asked.
  fn fewer(&self) -> Option<String> {
    (self.drawn < FEWER * self.fps as f32).then(|| values::group(self.drawn.round() as u32))
  }
}

impl Costs {
  /// What a rate costs, in figures: the speed, and how much slower that is than at the best.
  fn figures(&self, fps: u32) -> String {
    let Some(((left, told), best)) = self.left(fps).zip(self.best()) else {
      return if self.uneven.contains(&fps) {
        "at this rate its speed changes by itself from one moment to the next by far more than a frame costs".into()
      } else {
        "not measured at this rate yet".into()
      };
    };
    let cost = self.at(fps);
    let about = if told { "" } else { "about " };
    let drawn = cost.and_then(Cost::fewer).map(|n| format!("{n} frames a second drawn, ")).unwrap_or_default();
    let speed = speed_words(cost.map_or(best.speed * left as f64, |c| c.speed));
    match percent(1.0 - left) {
      0 => format!("{drawn}{about}{speed} generations a second at full speed, as fast as at any rate"),
      n => format!("{drawn}{about}{speed} generations a second at full speed, {n} % slower than at {}", rate_name(best.fps)),
    }
  }
}

impl App {
  /// The settings' page of the frames a second.
  pub(super) fn rates_page(&self) -> Vec<pages::Setting> {
    use pages::{Field, Setting};
    let own = own_fps(self.frame_interval);
    let mut v = vec![
      Setting::new(FRAMES, FRAMES_ABOUT, Field::Rate(self.rate_scale())).changed_from((self.settings.frames != FrameCap::Display).then(|| format!("the display's own, {own}"))),
      Setting::new(self.costs_words(), "", Field::Note),
      self.measure_button(),
    ];
    v.extend(self.speed_asked_words().map(|w| Setting::new(w, "", Field::Note)));
    if !self.display.past {
      v.push(Setting::new(format!("This display's driver shows no more frames than there are refreshes: {} a second", values::group(own)), "", Field::Note));
    }
    v
  }

  fn rate_scale(&self) -> RateScale {
    let (display, force) = (self.frame_interval, self.rate_in_force());
    let (costs, elsewhere) = self.costs_shown();
    let own = own_fps(display);
    let named = rates(display, FrameCap::Display).into_iter().map(|r| (r, true));
    let mut stops: Vec<RateStop> = named
      .chain(beside(&OTHERS, display).map(|r| (r, false)))
      .map(|(r, named)| RateStop {
        fps: r.fps,
        name: named.then(|| rate_name(r.fps)),
        loss: costs.loss(r.fps).map(|l| format!("{} %", percent(l))),
        off: self.rate_out_of_reach(&r),
      })
      .collect();
    stops.sort_by_key(|s| s.fps);
    let beside = match (force.cap == FrameCap::Display, costs.at(force.fps).and_then(Cost::fewer)) {
      (true, None) => "the display's".into(),
      (true, Some(n)) => format!("the display's, {n} drawn"),
      (false, n) => n.map(|n| format!("{n} drawn")).unwrap_or_default(),
    };
    let most = if self.display.past { Fps::MOST.get() } else { own };
    RateScale {
      scale: Scale::of(display),
      fps: force.fps,
      name: rate_name(force.fps),
      beside,
      cost: left_words(costs.left(force.fps)),
      own,
      most,
      stops,
      speed: costs.speeds(),
      elsewhere,
    }
  }

  /// What is shown of what the rates cost, and whether it is another universe's: of a measurement of them all, what it has so far; else
  /// what was measured last, on another universe only while nothing is being said of this one.
  fn costs_shown(&self) -> (Costs, bool) {
    if let Some(t) = self.turns.as_ref().filter(|t| t.all) {
      let (costs, uneven) = t.costs(1);
      return (Costs { costs, uneven, ..Default::default() }, false);
    }
    let of_this = self.turns.is_some() || self.unmeasured.as_ref().is_some_and(|u| u.0 == self.rate_in_force());
    match self.costs_here() {
      Some(c) => (c.clone(), false),
      None if of_this || self.settings.frame_costs.costs.is_empty() => Default::default(),
      None => (self.settings.frame_costs.clone(), true),
    }
  }

  /// What the rate in force costs this universe, in a sentence: or on what it was measured, or that it was not.
  fn costs_words(&self) -> String {
    if let Some(t) = &self.turns {
      let (done, total) = t.progress(self.now);
      return match t.warms() {
        true => format!("The run warms up, and then each rate paces it in turn: {} in all", secs(total)),
        false => format!("Each rate paces the run in turn: {:.0} of {}", done.floor(), secs(total)),
      };
    }
    let (fps, force, here) = (self.rate_in_force().fps, self.rate_in_force(), self.costs_here());
    if let Some((_, why)) = self.unmeasured.as_ref().filter(|u| u.0 == force && here.is_none_or(|c| c.at(fps).is_none())) {
      return why.clone();
    }
    let c = &self.settings.frame_costs;
    let Some(day) = c.at(fps).or_else(|| c.best()).map(|k| k.day.as_str()) else {
      return "What a frame costs differs from universe to universe: it is measured on the one that is open, while it plays at full speed".into();
    };
    let said = format!("{}: {} ({day}{})", c.of, c.figures(fps), c.on.beside(&self.rates_on()));
    if here.is_some() {
      said
    } else {
      format!("{said}. On {} it is not measured yet", self.doc.name)
    }
  }

  /// The button that measures what each rate costs, or ends that, with what becomes of the universe.
  fn measure_button(&self) -> pages::Setting {
    use pages::{Field, Setting};
    let not = match (&self.stopped, self.long.is_some() || self.steps_since.is_some()) {
      (Some(_), _) => Some("the engines stopped"),
      (_, true) => Some("a long step is under way"),
      _ => None,
    };
    if self.turns.as_ref().is_some_and(|t| t.all) {
      return Setting::new(STOP, "", Field::Button).unless(not);
    }
    let within: Vec<Rate> = self.rates().into_iter().filter(|r| !self.rate_out_of_reach(r)).collect();
    let past = self.goes_past(&within);
    let takes = secs(Turns::new(within, true, None, past, self.warms_for(), 0.0).progress(0.0).1);
    let st = self.session.status();
    let (name, then) = match (self.at_full_speed(), self.playing) {
      (true, _) => (MEASURE, "the run goes on meanwhile"),
      (_, true) => (MEASURE_PLAYING, "it then plays on at its own speed, from a later generation"),
      _ if st.generation == st.origin => (MEASURE_PLAYING, "it is then at its start again"),
      _ => (MEASURE_PLAYING, "it is then paused, at a later generation"),
    };
    Setting::new(name, format!("By turns on this universe, in {takes}; {then}"), Field::Button).unless(not)
  }

  /// What the frames cost a run at the speed that is asked for now, where that is not full speed.
  fn speed_asked_words(&self) -> Option<String> {
    match self.asked {
      Asked::Max => None,
      _ if self.turns.is_some() => None,
      Asked::PerSecond(e) if self.speed_kept() => Some(format!("At the speed asked for now, {}, the frames cost nothing, as long as it is kept", values::per_second(e))),
      Asked::PerSecond(e) => Some(format!("The speed asked for now, {}, is not kept: the frames cost what they cost at full speed", values::per_second(e))),
      Asked::Stride(k) => {
        let fps = self.rate_in_force().fps;
        Some(format!("At 2^{k} generations a frame, as is asked for now, a run is as fast as its frames come: {} a second at most, half of them half as fast", values::group(fps)))
      }
    }
  }

  /// Whether the run keeps the speed asked for, as far as is known.
  fn speed_kept(&self) -> bool {
    let has = self.session.status().rate;
    match self.asked {
      Asked::PerSecond(e) if self.playing && has > 0.0 => has >= 0.9 * 2f64.powi(e as i32),
      _ => true,
    }
  }

  pub(super) fn set_rates_page(&mut self, i: usize, v: pages::Value) {
    match (i, v) {
      (RATE, pages::Value::Shipped) => self.settings.frames = FrameCap::Display,
      (RATE, pages::Value::Num(at)) => self.settings.frames = self.cap_of(Scale::of(self.frame_interval).fps(at)),
      (BUTTON, pages::Value::Press) if self.turns.as_ref().is_some_and(|t| t.all) => {
        self.stop_measuring();
        // (nor is it begun unasked now, until another rate is chosen or the page is opened again)
        let force = self.rate_in_force().fps;
        self.rates_shown.iter_mut().for_each(|s| s.had.push(force));
      }
      (BUTTON, pages::Value::Press) => self.measure_rates(true),
      _ => {}
    }
    self.pace_session();
  }

  /// The cap that so many frames a second are: the display's own where they are its, or more than its driver shows.
  fn cap_of(&self, n: u32) -> FrameCap {
    let cap = FrameCap::At(Fps::new(n));
    match Paced::by(cap, self.frame_interval, self.display.past) {
      Paced::Display => FrameCap::Display,
      _ => cap,
    }
  }

  /// The palette's rows for a rate: a number typed that is none of those there are to choose among, and these, with what each costs
  /// where that is known.
  pub(super) fn rate_rows(&self, text: &str) -> Vec<PaletteRow> {
    let (typed, force, costs) = (text.trim().replace(',', "").to_lowercase(), self.rate_in_force(), self.costs_now());
    let all = self.rates();
    let own = typed.parse().ok().filter(|&n| n == Fps::new(n).get() && all.iter().all(|r| r.fps != n)).map(|n| Rate { cap: FrameCap::At(Fps::new(n)), fps: n });
    let named =
      |r: &&Rate| r.fps.to_string().starts_with(&typed) || r.cap == FrameCap::Display && "display".starts_with(&typed) || r.fps >= Fps::MOST.get() && "no cap".starts_with(&typed);
    own
      .iter()
      .chain(all.iter().filter(named))
      .map(|r| {
        let name = if r.fps >= Fps::MOST.get() { "No cap".to_string() } else { format!("{} a second", values::group(r.fps)) };
        let whose = if r.cap == FrameCap::Display { ", the display's" } else { "" };
        let cost = costs.and_then(|c| c.left(r.fps)).map(|l| format!("  ·  {}", left_words(Some(l)))).unwrap_or_default();
        let enabled = match (self.rate_out_of_reach(r), *r == force) {
          (true, _) => Err("its driver shows no more than the display has".to_string()),
          (_, true) => Err("so it is now".to_string()),
          _ => Ok(()),
        };
        let value = match r.cap {
          FrameCap::Display => "display".to_string(),
          FrameCap::At(Fps::MOST) => "no cap".to_string(),
          FrameCap::At(n) => n.get().to_string(),
        };
        PaletteRow { label: format!("{name}{whose}{cost}"), key: None, icon: "activity".into(), svg: None, action: None, value: Some(value), enabled }
      })
      .collect()
  }

  /// A rate typed: a number of frames a second, or the display's own; or why it cannot be.
  pub(super) fn rate_value(&mut self, text: &str) -> Result<(), String> {
    let t = text.trim().to_lowercase().replace(',', "");
    let cap = match t.as_str() {
      "display" | "display's" => FrameCap::Display,
      "no cap" | "none" => FrameCap::At(Fps::MOST),
      _ => {
        let n = t.split_whitespace().next().and_then(|n| n.parse::<u32>().ok()).filter(|&n| n == Fps::new(n).get());
        FrameCap::At(Fps::new(n.ok_or_else(|| format!("a number of frames a second from {} to {}, display, or no cap", Fps::LEAST.get(), values::group(Fps::MOST.get())))?))
      }
    };
    if !self.display.past && Paced::by(cap, self.frame_interval, true).past() {
      return Err("its driver shows no more frames than the display has refreshes".into());
    }
    self.settings.frames = if let FrameCap::At(n) = cap { self.cap_of(n.get()) } else { cap };
    self.pace_session();
    let (force, name) = (self.rate_in_force(), &self.doc.name);
    let here = self.costs_now();
    let cost = match here.and_then(|c| c.left(force.fps)) {
      Some((left, _)) if percent(1.0 - left) == 0 => format!("at full speed {name} is then at its fastest"),
      Some((left, told)) => format!("at full speed {name} is then {}{} % slower than at its best rate", if told { "" } else { "about " }, percent(1.0 - left)),
      None => "what that costs a run at full speed is measured in the settings, under Frame rate".to_string(),
    };
    let drawn = here.and_then(|c| c.at(force.fps)?.fewer()).map(|n| format!(" ({n} are drawn)")).unwrap_or_default();
    let most = if force.fps >= Fps::MOST.get() { "As many frames as there can be".to_string() } else { format!("At most {} frames a second", values::group(force.fps)) };
    self.message = Some(Message::Note(format!("{most}{drawn} while a universe plays; {cost}.")));
    Ok(())
  }

  /// What paces the frames now. A cap is on a run: over a universe that stands what moves has every refresh, as while a hand is on
  /// the view.
  pub fn paced(&self) -> Paced {
    let cap = self.turns.as_ref().map_or(self.settings.frames, Turns::cap);
    // (steps asked for are a run as well)
    let runs = self.playing || self.steps_since.is_some();
    match Paced::by(cap, self.frame_interval, self.display.past) {
      Paced::Clock(_) if !runs || self.in_hand() => Paced::Display,
      Paced::Past(asked) => self.reach.every(asked).map_or(Paced::Display, Paced::Past),
      p => p,
    }
  }

  /// Whether the window is to have a swapchain that shows the newest of more frames than the display has refreshes, where it has one
  /// or not now (`is`). While rates are measured by turns, one of fewer frames has the one that is there.
  pub fn past(&self, is: bool) -> bool {
    match self.paced() {
      Paced::Clock(_) if self.turns.is_some() => is,
      p => p.past(),
    }
  }

  /// The time a frame of a run has: the display's, or a cap's where that is longer.
  pub(super) fn frame_time(&self) -> Duration {
    Paced::by(self.settings.frames, self.frame_interval, false).every(self.frame_interval)
  }

  /// Whether a hand is on the view or on a thing in the window: an arrow held, something dragged, or the view moved by a person
  /// a moment ago.
  fn in_hand(&self) -> bool {
    !self.held.is_empty() || self.drag.is_some() || self.aim.is_some() || self.now - self.hand_at < HAND
  }

  /// The view as a person has just moved it, sent.
  pub(super) fn moved_by_hand(&mut self) {
    self.hand_at = self.now;
    self.send_view();
  }

  /// The least time between two frames of the session: the pace's. A frame has parts to be sent in, a draw each, where it is large:
  /// it takes as many refreshes at the least, and is one frame to a cap. With the main window minimized it is no less than a sixtieth
  /// of a second, for the panels that have windows of their own.
  pub(super) fn cut_every(&self) -> Duration {
    let least = if self.minimized { Duration::from_micros(16_667) } else { Duration::ZERO };
    self.frame_every().max(least)
  }

  /// The same of a window that is seen.
  pub(super) fn frame_every(&self) -> Duration {
    let whole = self.frame_interval * self.frame_parts;
    match (self.paced(), self.asked) {
      // (a run of so many generations a frame goes by its frames: a hand on the view makes it no faster)
      (Paced::Display, Asked::Stride(_)) if self.playing => match Paced::by(self.settings.frames, self.frame_interval, false) {
        Paced::Clock(d) => d.max(whole),
        _ => whole,
      },
      (Paced::Display, _) => whole,
      (Paced::Clock(d), _) => d.max(whole),
      (Paced::Past(d), _) => d * self.frame_parts,
    }
  }

  /// The frames drawn since the program started: those the window presented, or where there is no window, those cut.
  fn frames_drawn(&self) -> u64 {
    if self.presents > 0 {
      self.presents
    } else {
      self.session.frame().seq
    }
  }

  fn reach_of(&self) -> ReachOf {
    (self.asked, self.frame_interval, self.levels().hdr, self.window_px(), self.session.status().gpu == ghl::live::GpuState::Compiling)
  }

  /// A run past the display's rate taken as far as it can be ([`Reach`]).
  pub(super) fn reach_out(&mut self) {
    let cap = self.turns.as_ref().map_or(self.settings.frames, Turns::cap);
    let Paced::Past(asked) = Paced::by(cap, self.frame_interval, self.display.past) else {
      self.reach.pauses(self.now);
      return;
    };
    if !self.reach.is_for(self.reach_of(), asked) {
      self.reach = Reach::new(self.reach_of(), asked, self.frame_interval);
      self.pace_session();
      // (turns measured with another are of another window)
      if let Some(all) = self.turns.as_ref().filter(|t| !t.warms()).map(|t| t.all) {
        self.measure_rates(all);
      }
    }
    // (while the rates are measured by turns it is left as it was found before the first of them)
    if !self.playing || self.minimized || self.turns.as_ref().is_some_and(|t| !t.warms()) {
      self.reach.pauses(self.now);
      return;
    }
    let f = self.session.frame();
    let frames = Frames { drawn: (self.presents > 0).then_some(self.presents), cut: f.seq, generation: f.generation };
    if self.reach.seen(self.now, frames, self.frame_parts) {
      self.pace_session();
    }
  }

  /// The session told the time between two of its frames, where it is another than it was told last.
  pub(super) fn pace_session(&mut self) {
    let every = self.cut_every();
    if self.cut != every {
      self.cut = every;
      self.session.set_frame_interval(every);
    }
  }

  /// The rates to choose among here by name, the fewest frames first; one past the display's own may be chosen where its driver can show
  /// the newest of so many ([`light::Display::past`]).
  pub fn rates(&self) -> Vec<Rate> {
    rates(self.frame_interval, self.settings.frames)
  }

  /// Whether a rate would have more frames drawn than the display shows, and its driver cannot show the newest of them.
  pub(super) fn rate_out_of_reach(&self, r: &Rate) -> bool {
    !self.display.past && Paced::by(r.cap, self.frame_interval, true).past()
  }

  /// The rate in force: where it is out of reach, the display's own.
  pub fn rate_in_force(&self) -> Rate {
    let all = self.rates();
    let own = |r: &&Rate| r.cap == FrameCap::Display;
    let chosen = all.iter().find(|r| r.cap == self.settings.frames && !self.rate_out_of_reach(r));
    *chosen.or_else(|| all.iter().find(own)).expect("the display's own is always among them")
  }

  /// What the rates cost the universe that is open, where they were measured on it.
  pub fn costs_here(&self) -> Option<&Costs> {
    Some(&self.settings.frame_costs).filter(|c| !c.costs.is_empty() && c.of == self.doc.name && c.file == self.doc_file() && c.rule == self.doc.rule.name())
  }

  /// The same where they were measured in the window and on the engines there are now.
  fn costs_now(&self) -> Option<&Costs> {
    self.costs_here().filter(|c| c.on == self.rates_on())
  }

  fn doc_file(&self) -> Option<String> {
    self.doc.path.as_ref().map(|p| p.display().to_string())
  }

  /// What a frame's cost hangs on now, beside the universe.
  fn rates_on(&self) -> On {
    let (px, st) = (self.window_px(), self.session.status());
    let name = |k: &ghl::EngineKind| k.name().to_string();
    On { px: (px.0 as u32, px.1 as u32), hdr: self.levels().hdr, held: st.held.as_ref().map(name), left_out: st.left_out.iter().map(name).collect() }
  }

  /// How much longer a run is to play at full speed before what it does counts, in seconds.
  fn warms_for(&self) -> f64 {
    self.full_since.map_or(WARMS, |t| (WARMS - (self.now - t)).clamp(0.0, WARMS))
  }

  /// Whether the universe plays as fast as it can: what its frames cost shows then, and only then.
  pub(super) fn at_full_speed(&self) -> bool {
    self.playing && self.asked == Asked::Max
  }

  /// The settings opened at the frames' rates, and all of these measured, as a person has it done there.
  pub fn measure_all_rates(&mut self) {
    self.settings_at(pages::Section::Frames);
    self.measure_rates(true);
  }

  /// The rates measured on the run, by turns: all those named (`all`), or the one in force. A universe that does not play at full speed is
  /// set to, for as long as this takes.
  pub(super) fn measure_rates(&mut self, all: bool) {
    // (one under way gives way to it, and the universe is to be as it was before that one)
    let mut before = self.turns.take().and_then(|t| {
      self.keep_costs(&t);
      t.before
    });
    self.unmeasured = None;
    let within: Vec<Rate> = self.rates().into_iter().filter(|r| !self.rate_out_of_reach(r)).collect();
    let (least, now) = (within[0], self.rate_in_force());
    let rates = if all {
      within
    } else {
      // (the fewest frames themselves are held against the display's own)
      let other = if now == least { within.into_iter().find(|r| r.cap == FrameCap::Display).unwrap_or(least) } else { now };
      vec![least, other]
    };
    if self.stopped.is_some() || rates.iter().all(|r| *r == least) {
      self.go_back(before);
      return;
    }
    if !self.at_full_speed() {
      let st = self.session.status();
      before = Some(Before { playing: self.playing, asked: self.asked, home: st.generation == st.origin });
      self.run_action("run.max", Arg::None);
      if !self.playing && !self.run_action("run.play", Arg::None) {
        // (it can go no further, and the message row says why)
        self.go_back(before);
        self.unmeasured = Some((self.rate_in_force(), format!("{} stands where it can run no further: rewind it (Home) to measure what a frame costs it", self.doc.name)));
        return;
      }
    }
    let past = self.goes_past(&rates);
    let warm = if before.is_some() { WARMS } else { self.warms_for() };
    self.turns = Some(Turns { on: self.rates_on(), ..Turns::new(rates, all, before, past, warm, self.now) });
    self.pace_session();
    self.chrome_dirty = true;
  }

  /// Whether the last of `rates` has more frames drawn than the display shows, and whether how many that can be is found already.
  fn goes_past(&self, rates: &[Rate]) -> (bool, bool) {
    let Some(Paced::Past(asked)) = rates.last().map(|r| Paced::by(r.cap, self.frame_interval, self.display.past)) else { return (false, false) };
    (true, self.at_full_speed() && self.reach.found(self.now) && self.reach.is_for(self.reach_of(), asked))
  }

  /// A measurement under way ended, at its end or before: what it has of every rate is kept, and the universe is as it was
  /// before.
  pub(super) fn stop_measuring(&mut self) {
    if let Some(t) = self.turns.take() {
      self.keep_costs(&t);
      self.go_back(t.before);
      self.pace_session();
      self.chrome_dirty = true;
    }
  }

  /// The universe as it stood before it was set to play at full speed: at its own speed, paused where it was, and at the start
  /// again where it stood there.
  fn go_back(&mut self, before: Option<Before>) {
    let Some(b) = before else { return };
    let st = self.session.status();
    // (paused, or given another speed, by a person meanwhile: it stays so. One that ran as far as it can did that by itself)
    let ran_out = st.end || st.edge.is_some();
    if self.asked == Asked::Max {
      self.asked = b.asked;
      self.session.set_speed(b.asked.speed());
    }
    if !b.playing && (self.playing || ran_out) {
      if self.playing {
        self.run_action("run.play", Arg::None);
      }
      if b.home {
        self.run_action("run.rewind", Arg::None);
      }
    }
  }

  fn keep_costs(&mut self, t: &Turns) {
    let (mut costs, uneven) = t.costs(2);
    let day = self.hooks.today.as_ref().map(|d| d()).unwrap_or_default();
    costs.iter_mut().for_each(|c| c.day = day.clone());
    let force = self.rate_in_force();
    // (those that had all their turns are measured, whatever came of it)
    let over = t.rates.iter().zip(&t.had).filter(|r| r.1.len() == ROUNDS).map(|r| r.0.fps);
    self.rates_shown.iter_mut().for_each(|s| s.had.extend(over.clone()));
    if costs.len() < 2 {
      let (st, name) = (self.session.status(), &self.doc.name);
      let why = if st.end {
        Some(format!("{name} comes to the end of the count too soon at full speed to measure what a frame costs it"))
      } else if st.edge.is_some() {
        Some(format!("{name} comes to the universe's edge too soon at full speed to measure what a frame costs it"))
      } else if t.over() && t.steady() && t.rates[0] != force {
        let rate = if force.fps >= Fps::MOST.get() { "no cap".into() } else { format!("{} frames a second", rate_name(force.fps)) };
        Some(format!("With {rate} the speed of {name} changes by itself from one moment to the next by far more than a frame costs"))
      } else if t.over() {
        Some(format!("What a frame costs {name} cannot be told: by itself its speed changes from one moment to the next by far more"))
      } else {
        None
      };
      self.unmeasured = why.map(|w| (force, w));
      // (and nothing older is told of a rate that says nothing now)
      if uneven.contains(&force.fps) && self.costs_here().is_some() {
        self.settings.frame_costs.costs.retain(|c| c.fps != force.fps);
      }
      return;
    }
    self.unmeasured = None;
    let new = Costs { of: self.doc.name.clone(), file: self.doc_file(), rule: self.doc.rule.name().to_string(), on: t.on.clone(), costs, uneven };
    if t.all && t.over() {
      self.settings.frame_costs = new;
    } else {
      self.settings.frame_costs.with(new);
    }
  }

  /// The rates' measurement a look further: begun by itself for the rate in force while the settings show the rates over a run
  /// at full speed that it has not been measured on since; its turns; and its end, also where the settings show something else.
  pub(super) fn poll_rates(&mut self) {
    let now = self.now;
    // (while the graphics card's kernels are being compiled the run is not at what it comes to)
    let full = self.at_full_speed() && self.session.status().gpu != ghl::live::GpuState::Compiling;
    self.full_since = if full { self.full_since.or(Some(now)) } else { None };
    let shown = self.settings_window.as_ref().is_some_and(|w| w.section == pages::Section::Frames) && !self.minimized;
    if !shown {
      self.rates_shown = None;
      self.stop_measuring();
      return;
    }
    if self.rates_shown.is_none() {
      // (why nothing was told is of the time before)
      self.unmeasured = None;
    }
    let (force, on, keeps) = (self.rate_in_force(), self.rates_on(), self.speed_kept());
    let s = self.rates_shown.get_or_insert_with(|| Shown { rate: force, since: now, on: on.clone(), had: Vec::new(), keeps });
    if s.rate != force {
      (s.rate, s.since) = (force, now);
    }
    if s.on != on {
      // (another window, or another engine: what was measured is of the one before)
      *s = Shown { rate: force, since: now, on, had: Vec::new(), keeps: s.keeps };
    }
    self.chrome_dirty |= std::mem::replace(&mut s.keeps, keeps) != keeps;
    let due = !s.had.contains(&force.fps) && now - s.since >= UNASKED;
    let hand = self.in_hand();
    let (f, drawn) = (self.session.frame(), self.frames_drawn());
    let Some(t) = &self.turns else {
      if due && self.at_full_speed() {
        self.measure_rates(false);
      }
      return;
    };
    // (one of another window or engine is begun anew)
    if t.on != self.rates_on() {
      self.measure_rates(t.all);
      return;
    }
    // another rate chosen: the one begun by itself was for the one before
    if !t.all && !t.rates.contains(&force) || !self.at_full_speed() {
      self.stop_measuring();
      return;
    }
    let (found, warm) = (self.reach.found(now), self.warms_for() <= 0.0);
    if !t.warms() && !warm {
      // (the graphics card's kernels are being compiled since: another run comes of it)
      self.measure_rates(t.all);
      return;
    }
    let Some(t) = &mut self.turns else { return };
    if t.warms() {
      if t.begins(now, warm && !hand, found) {
        self.pace_session();
        self.chrome_dirty = true;
      }
      return;
    }
    if hand {
      t.again(now);
      return;
    }
    match t.sees(now, &f, drawn, self.frame_parts) {
      Some(false) => {}
      Some(true) => {
        self.pace_session();
        self.chrome_dirty = true;
      }
      None => self.stop_measuring(),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::settings::Fps;

  const HZ500: Duration = Duration::from_millis(2);

  fn at(n: u32) -> FrameCap {
    FrameCap::At(Fps::new(n))
  }

  /// spec: view.cap
  #[test]
  fn a_cap_paces_by_a_clock_and_one_like_the_displays_rate_by_the_display() {
    assert_eq!(Paced::by(FrameCap::Display, HZ500, true), Paced::Display);
    assert_eq!(Paced::by(at(240), HZ500, true), Paced::Clock(Fps::new(240).every()));
    for n in [495, 500, 505] {
      assert_eq!(Paced::by(at(n), HZ500, true), Paced::Display, "{n} on a display of 500 Hz");
    }
    assert_eq!(Paced::by(at(1000), HZ500, true), Paced::Past(Duration::from_millis(1)));
    // (Windows gives 59 for a mode of 59.94 Hz)
    assert_eq!(Paced::by(at(60), Duration::from_secs_f64(1.0 / 59.0), true), Paced::Display);
    // where the driver cannot show the newest of more frames than the display has refreshes, there are no more than those
    assert_eq!(Paced::by(at(1000), HZ500, false), Paced::Display);
    assert_eq!(Paced::by(at(240), HZ500, false), Paced::Clock(Fps::new(240).every()));
  }

  /// A thread that draws a frame as soon as one is due, taking `work` each, woken `late` after it asked to be: how many it draws
  /// in ten seconds.
  fn drawn_in_10_s(p: Paced, work: f64, late: impl Fn(u32) -> f64) -> u32 {
    let (mut due, mut now, mut n) = (Due::default(), 100.0, 0);
    let ends = now + 10.0;
    while now < ends {
      if let Some(rest) = due.rest(p, now) {
        now += rest + late(n);
        continue;
      }
      due.drawn(p, now);
      n += 1;
      now += work;
    }
    n
  }

  /// spec: view.cap
  #[test]
  fn frames_that_come_late_take_nothing_from_how_many_there_are() {
    for n in [30, 60, 240, 1000] {
      let p = Paced::Clock(Fps::new(n).every());
      let every = 1.0 / n as f64;
      assert!(drawn_in_10_s(p, 0.0002, |_| 0.0).abs_diff(10 * n) <= 1, "{n} on time");
      // (each woken a third of a frame late, and one in fifty by half a frame more)
      let k = drawn_in_10_s(p, 0.0002, |i| every * if i % 50 == 0 { 0.8 } else { 0.3 });
      assert!(k.abs_diff(10 * n) <= 1, "{n} a second asked, {} had where each comes late", k as f64 / 10.0);
      assert!(k <= 10 * n + 1, "and never more");
    }
  }

  /// spec: view.cap
  #[test]
  fn after_a_stall_no_frames_come_in_a_burst() {
    let p = Paced::Clock(Duration::from_millis(100));
    let mut due = Due::default();
    due.drawn(p, 1.0);
    assert!((due.rest(p, 1.0).unwrap() - 0.1).abs() < 1e-9);
    // three seconds later: one at once, and the next a frame's time after it
    assert_eq!(due.rest(p, 4.0), None);
    due.drawn(p, 4.0);
    assert!((due.rest(p, 4.0).unwrap() - 0.1).abs() < 1e-9);
    // from a slow clock to a fast one: no wait of the slow one's
    let fast = Paced::Past(Duration::from_millis(1));
    assert!(due.rest(fast, 4.0).unwrap() <= 0.001);
    assert_eq!(due.rest(Paced::Display, 4.0), None, "the display paces by itself");
  }

  /// A run asked for a frame every `asked` ms on a display refreshed every `display` ms, for `secs`: `answers` says the new frames
  /// and the generations a second for a time between two frames in ms (none, at the display's pace) at that time. What it came to, and
  /// for how much of the time it was at each.
  fn reached(asked: f64, display: f64, secs: f64, answers: impl Fn(Option<f64>, f64) -> (f64, f64)) -> (Reach, Vec<(Option<f64>, f64)>) {
    let ms = |t: f64| Duration::from_secs_f64(t / 1e3);
    let mut r = Reach::new((Asked::Max, ms(display), false, (0.0, 0.0), false), ms(asked), ms(display));
    let (mut now, mut cut, mut generation) = (0.0, 0.0f64, 0.0f64);
    let mut at: Vec<(Option<f64>, f64)> = Vec::new();
    while now < secs {
      now += 0.001;
      let every = r.every(ms(asked)).map(|d| d.as_secs_f64() * 1e3);
      let (frames, speed) = answers(every, now);
      (cut, generation) = (cut + 0.001 * frames, generation + 0.001 * speed);
      match at.last_mut().filter(|a| a.0 == every) {
        Some(a) => a.1 += 0.001,
        None => at.push((every, 0.001)),
      }
      // (the window draws some more, for what fades over the cells)
      r.seen(now, Frames { drawn: Some((5000.0 * now) as u64), cut: cut as u64, generation: generation as u64 }, 1);
    }
    (r, at)
  }
  fn every_ms(r: &Reach, asked: f64) -> Option<f64> {
    r.every(Duration::from_secs_f64(asked / 1e3)).map(|d| d.as_secs_f64() * 1e3)
  }
  /// squares.rle in a maximized window, as it was measured: a frame takes the session 0.35 ms more than it is asked every, the window draws
  /// 590 of them at the most, and under `apart` ms its strides come apart.
  fn squares(every: Option<f64>, apart: f64) -> (f64, f64) {
    let ms = every.unwrap_or(2.0);
    ((1000.0 / (ms + 0.35)).min(590.0), if ms < apart { 4.3e4 } else { 2.9e5 * (ms / 2.0).powf(0.9) })
  }

  /// spec: view.cap
  #[test]
  fn past_the_displays_rate_a_run_goes_as_far_as_more_frames_are_worth_their_price() {
    // found within the time the measurement leaves for it, and kept to: little of a minute is spent with strides that came apart
    for asked in [1.0, 0.5] {
      let (r, _) = reached(asked, 2.0, REACHES, |e, _| squares(e, 1.2));
      assert!(r.found(REACHES) && every_ms(&r, asked).is_some_and(|ms| (1.2..1.7).contains(&ms)), "{:?} ms", every_ms(&r, asked));
      let (r, at) = reached(asked, 2.0, 120.0, |e, _| squares(e, 1.2));
      let apart: f64 = at.iter().filter(|a| a.0.is_some_and(|ms| ms < 1.2)).map(|a| a.1).sum();
      assert!(apart / 120.0 < 0.03, "{:.1} % of two minutes came apart", apart / 1.2);
      // (nor is it ever taken back to the display's own pace, for which the swapchain is made anew)
      assert!(every_ms(&r, asked).is_some() && at.iter().filter(|a| a.0.is_none()).count() == 1, "{at:?}");
    }
    // a run that takes no notice has all that is asked for, past a slow display as well
    for (asked, display, secs) in [(1.0, 2.0, 4.0), (0.5, 2.0, 5.0), (1.0, 16.7, 7.0)] {
      let (r, _) = reached(asked, display, secs, |e, _| (1000.0 / (e.unwrap_or(display) + 0.1), 1e6));
      assert_eq!(every_ms(&r, asked).map(|ms| (ms * 1e3).round()), Some(asked * 1e3), "on a display refreshed every {display} ms");
    }
  }

  /// spec: view.cap
  #[test]
  fn where_more_frames_are_not_worth_their_price_the_run_is_left_at_the_pace_before() {
    // where more are asked for there are fewer, and the engines wait
    let (r, at) = reached(1.0, 2.0, 120.0, |e, _| if e.is_none() { (450.0, 2.9e5) } else { (420.0, 3.4e4) });
    assert_eq!((every_ms(&r, 1.0), r.at), (None, 0));
    let past: f64 = at.iter().filter(|a| a.0.is_some()).map(|a| a.1).sum();
    assert!((3..=9).contains(&at.len()) && past < 3.0, "tried, and seldom: {past:.1} s of two minutes, {at:?}");
    // a step that gives a fifth more frames for a third of the speed and more is not kept to, as the movie of a computer had it: the one
    // before it is
    let movie = |e: Option<f64>, _| match e {
      None => (414.0, 7.9e4),
      Some(ms) if ms > 1.5 => (506.0, 6.3e4),
      _ => (603.0, 4.0e4),
    };
    let (_, at) = reached(0.5, 2.0, 60.0, movie);
    let kept: f64 = at.iter().filter(|a| a.0.is_some_and(|ms| ms > 1.5)).map(|a| a.1).sum();
    assert!(kept > 50.0, "{kept:.1} s of a minute: {at:?}");
    // a run at a speed it keeps, 64 generations a second or 250, has no more frames to show: it is not even tried
    for kept in [64.0, 250.0] {
      let (_, at) = reached(1.0, 2.0, 30.0, |_, _| (kept, kept));
      assert_eq!(at.len(), 1, "{at:?}");
    }
  }

  /// spec: view.cap
  #[test]
  fn a_universe_that_changes_is_found_out_and_a_long_step_says_nothing() {
    // its strides come apart sooner after half a minute: it steps back when it is looked at again, to the display's own pace where they
    // do at any other
    for (apart, kept) in [(1.45, Some(1.6)), (1.7, None)] {
      let (_, at) = reached(1.0, 2.0, 30.0 + REACH_AGAIN + 20.0, |e, t| squares(e, if t < 30.0 { 1.2 } else { apart }));
      let last = at.iter().rev().find(|a| a.1 > 2.0).expect("a time it kept to").0;
      assert_eq!(last.map(|ms| (ms * 100.0).round()), kept.map(|ms: f64| (ms * 100.0).round()), "under {apart} ms: {at:?}");
    }
    // a step of the recursion's in which no frame comes, in the middle of it
    let (r, _) = reached(1.0, 2.0, REACH_AGAIN + 6.0, |e, t| if (1.6..2.8).contains(&t) { (0.0, 0.0) } else { squares(e, 1.2) });
    assert!(r.found(REACH_AGAIN + 6.0) && every_ms(&r, 1.0).is_some_and(|ms| (1.2..1.7).contains(&ms)), "{:?} ms", every_ms(&r, 1.0));
  }

  fn fps(v: &[Rate]) -> Vec<u32> {
    v.iter().map(|r| r.fps).collect()
  }
  fn hz(n: f64) -> Duration {
    Duration::from_secs_f64(1.0 / n)
  }

  /// spec: view.cap
  #[test]
  fn the_displays_own_rate_stands_among_those_offered_and_one_typed_in_its_place() {
    let own = |v: &[Rate]| v.iter().find(|r| r.cap == FrameCap::Display).map(|r| r.fps);
    for (display, want) in [
      (500.0, vec![30, 60, 120, 240, 500, 750, 1000, 2000]),
      (480.0, vec![30, 60, 120, 240, 480, 750, 1000, 2000]),
      (60.0, vec![30, 60, 120, 240, 500, 750, 1000, 2000]),
      (144.0, vec![30, 60, 120, 144, 240, 500, 750, 1000, 2000]),
      (360.0, vec![30, 60, 120, 240, 360, 500, 750, 1000, 2000]),
    ] {
      let v = rates(hz(display), FrameCap::Display);
      assert_eq!((fps(&v), own(&v)), (want, Some(display as u32)), "on a display of {display} Hz");
    }
    assert_eq!(fps(&rates(HZ500, at(144))), [30, 60, 120, 144, 240, 500, 750, 1000, 2000]);
    // (one like the display's own is the display's)
    assert_eq!(fps(&rates(HZ500, at(500))), fps(&rates(HZ500, FrameCap::Display)));
    assert_eq!(fps(&rates(hz(60.0), at(500))), [30, 60, 120, 240, 500, 750, 1000, 2000], "chosen on another display");
  }

  fn scale(display: Duration, chosen: u32, speed: &[(u32, f32)]) -> RateScale {
    let named = rates(display, FrameCap::Display).into_iter().chain(beside(&OTHERS, display));
    let mut stops: Vec<RateStop> = named.map(|r| RateStop { fps: r.fps, name: None, loss: None, off: false }).collect();
    stops.sort_by_key(|s| s.fps);
    RateScale {
      scale: Scale::of(display),
      fps: chosen,
      name: String::new(),
      beside: String::new(),
      cost: String::new(),
      own: own_fps(display),
      most: 2000,
      stops,
      speed: speed.to_vec(),
      elsewhere: false,
    }
  }

  /// spec: view.cap
  #[test]
  fn equal_ratios_are_equally_far_on_the_scale_and_each_number_of_frames_has_a_place() {
    for (display, least) in [(HZ500, 30), (hz(59.94), 30), (hz(24.0), 24)] {
      let s = Scale::of(display);
      assert_eq!((s.fps(0.0), s.fps(1.0), s.at(least), s.at(2000)), (least, 2000, 0.0, 1.0));
      assert!((s.at(120) - s.at(60) - (s.at(1000) - s.at(500))).abs() < 1e-6, "twice as many is as far everywhere");
      for n in least..=2000 {
        assert_eq!(s.fps(s.at(n)), n, "a number has a place, and that place the number");
      }
    }
  }

  /// spec: view.cap
  #[test]
  fn the_post_is_held_by_the_common_rates_and_the_displays_own_and_free_between_them() {
    let near = 6.0 / 500.0;
    let to = |s: &RateScale, n: u32, off: f32| s.scale.fps(s.held(s.scale.at(n) + off, near));
    for (display, own, common) in
      [(HZ500, 500, vec![30, 60, 75, 90, 120, 144, 165, 240, 360, 750, 1000, 2000]), (hz(170.0), 170, vec![120, 144, 240]), (hz(59.94), 60, vec![75, 90, 120])]
    {
      let s = scale(display, 240, &[]);
      for n in common.into_iter().chain([own]) {
        assert_eq!((to(&s, n, 0.9 * near), to(&s, n, -0.9 * near)), (n, n), "on a display of {own} Hz");
      }
      // (as far off as from 240 to 290)
      let free = to(&s, 290, 0.0);
      assert_eq!(free, 290, "between two of them any other number");
    }
    // one as near the display's own as a tenth gives way to it
    assert_eq!(to(&scale(hz(170.0), 240, &[]), 165, 0.0), 170);
    // past what can be chosen the post stays at the last there is
    let mut s = scale(HZ500, 240, &[]);
    s.most = 500;
    s.stops.iter_mut().for_each(|t| t.off = t.fps > 500);
    assert_eq!((to(&s, 1000, 0.0), to(&s, 2000, 0.0), s.next(true).map(|at| s.scale.fps(at))), (500, 500, Some(360)));
    // by the keys from one to the next, also from between two of them, and no further than the ends
    let next = |chosen: u32, up: bool| {
      let s = scale(HZ500, chosen, &[]);
      s.next(up).map(|at| s.scale.fps(at))
    };
    assert_eq!([next(240, true), next(240, false), next(290, true), next(290, false), next(30, false), next(2000, true)], [Some(360), Some(165), Some(360), Some(240), None, None]);
  }

  /// spec: view.cap-cost
  #[test]
  fn between_two_rates_that_were_measured_a_frame_costs_what_it_does_from_the_one_to_the_other() {
    // a frame takes 0.6 ms of the run: a straight line over the frames, whatever the scale they are shown on
    let of = |n: u32| 1.0 - (n - 30) as f32 * 0.0006;
    let s = scale(HZ500, 240, &[(30, of(30)), (120, of(120)), (500, of(500)), (1000, of(1000))]);
    for n in [30, 45, 120, 144, 240, 500, 720, 1000] {
      let had = s.left(s.scale.at(n)).expect("within what was measured");
      assert!((had - of(n)).abs() < 1e-3, "{n}: {had}, where it is {}", of(n));
    }
    assert_eq!(s.left(s.scale.at(1400)), None, "past the last nothing is known");
    assert_eq!((s.said(s.scale.at(500)).as_str(), s.said(s.scale.at(240)).as_str(), s.said(1.0).as_str()), ("500, 28 % slower", "240, about 13 % slower", "no cap"));
    assert_eq!(scale(HZ500, 240, &[(30, 1.0)]).left(0.0), None, "one alone says nothing");
  }

  /// A run whose speed is `speed(fps, t)`, its frames as many as the turn's rate asks, looked at a thousand times a second: what is told of
  /// the rates, and of which nothing.
  fn measured(which: &[u32], speed: impl Fn(u32, f64) -> f64) -> (Vec<Cost>, Vec<u32>) {
    let all = rates(HZ500, FrameCap::Display);
    let mut t = Turns::new(all.into_iter().filter(|r| which.contains(&r.fps)).collect(), true, None, (which.contains(&1000), false), 0.0, 0.0);
    let total = t.progress(0.0).1;
    let (mut now, mut generation, mut cut) = (0.0, 0.0f64, Cut { at: 0.0, generation: 0, seq: 1, seen: 0.0, draws: 1, parts: 1 });
    let mut far = 0.0;
    loop {
      let n = if t.first.is_some() { 1000 } else { t.rates[t.whose(t.turn)].fps };
      now += 0.001;
      generation += speed(n, now) * 0.001;
      if now - cut.at >= 1.0 / n as f64 - 1e-9 {
        cut = Cut { at: now, generation: generation as u64, seq: cut.seq + 1, seen: now, draws: cut.draws + 1, parts: 1 };
      }
      let (done, all) = t.progress(now);
      assert!(done >= far - 0.002 && done <= all, "how far it is only grows: {done} of {all} after {far}");
      far = done;
      if t.warms() {
        t.begins(now, true, now >= REACHES);
      } else if t.look(now, now - cut.at, cut).is_none() {
        let (told, uneven) = t.costs(2);
        // (one that lands now and then has its turns waited for)
        assert!(now > total - 0.2 && now < total + if told.iter().any(|c| c.share < 0.95) { 0.2 } else { 6.0 }, "it took {now:.2} s, and said {total:.2}");
        return (told, uneven);
      }
    }
  }

  /// spec: view.cap-cost
  #[test]
  fn the_first_turn_begins_once_the_run_is_warm_and_what_its_speed_hangs_on_is_there() {
    // when it begins, looked at a thousand times a second, where that is there from `there` on
    let begins = |there: f64| {
      let (mut t, mut now) = (Turns::new(rates(HZ500, FrameCap::Display), true, None, (true, false), WARMS, 0.0), 0.0);
      assert_eq!(t.cap(), at(2000), "the most frames pace the run meanwhile");
      while t.warms() {
        now += 0.001;
        t.begins(now, now >= WARMS, now >= there);
      }
      assert_eq!(t.cap(), at(30));
      now
    };
    for (there, want) in [(0.0, WARMS), (WARMS + 1.0, WARMS + 1.0), (f64::INFINITY, WARMS + WAITS)] {
      assert!((begins(there) - want).abs() < 0.01, "there after {there} s, it begins after {}", begins(there));
    }
  }

  /// spec: view.cap-cost
  #[test]
  fn what_a_rate_costs_is_told_of_a_run_that_grows_slower_as_of_one_that_does_not() {
    // a frame takes 0.6 ms of the run
    let of = |n: u32| 1.0 - n as f64 * 0.0006;
    for (what, by_itself) in [("a steady run", 0.0), ("one that loses a twentieth a second", -0.05), ("one that gains a tenth", 0.1)] {
      let (costs, _) = measured(&[30, 60, 240, 500, 1000], |n, t| 1e5 * of(n) * (1.0 + by_itself * t));
      assert_eq!(costs.iter().map(|c| c.fps).collect::<Vec<_>>(), [30, 60, 240, 500, 1000]);
      for c in &costs {
        let want = of(c.fps) / of(30);
        assert!((c.share as f64 - want).abs() < 0.02, "{what}: at {} frames a second {:.3} of the speed, where it is {want:.3}", c.fps, c.share);
      }
    }
    // (two alone, as it is measured by itself for the rate in force)
    let (costs, _) = measured(&[30, 500], |n, t| 1e5 * of(n) * (1.0 - 0.05 * t));
    assert!((costs[1].share as f64 - of(500) / of(30)).abs() < 0.02, "{costs:?}");
  }

  /// spec: view.cap-cost
  #[test]
  fn a_turn_lasts_until_it_has_two_frames_where_they_are_sent_in_many_parts() {
    // a display of 60 Hz, a frame in fifteen parts: one every quarter of a second, whatever is asked
    let mut t = Turns::new(rates(hz(60.0), FrameCap::Display).into_iter().filter(|r| r.fps <= 60).collect(), true, None, (false, false), 0.0, 0.0);
    let (mut now, mut seq) = (0.0, 0);
    let done = loop {
      now += 0.004;
      seq = (now / 0.25) as u64;
      let at = seq as f64 * 0.25;
      let cut = Cut { at, generation: (at * 1e5) as u64, seq, seen: now, draws: (now * 60.0) as u64, parts: 15 };
      if t.look(now, now - at, cut).is_none() {
        break now;
      }
    };
    let (costs, uneven) = t.costs(2);
    assert!(uneven.is_empty() && costs.len() == 2 && done < 8.0, "{costs:?}, {uneven:?} in {done:.1} s, {seq} frames");
    assert!(costs.iter().all(|c| (c.speed - 1e5).abs() < 1e3 && c.drawn < 5.0), "of the frames, and not of their parts: {costs:?}");
  }

  /// spec: view.cap-cost
  #[test]
  fn a_leap_in_one_turn_says_nothing_of_the_rate_it_came_in() {
    // the recursion lands once, a hundred thousand generations further
    let (costs, _) = measured(&[30, 500], |n, t| if (0.9..0.901).contains(&t) { 1e8 } else { 1e5 * (1.0 - n as f64 * 0.0006) });
    assert!((costs[1].share - 0.713).abs() < 0.03, "{costs:?}");
    // one that leaps all the time: each turn says another thing, and nothing is told
    let (costs, uneven) = measured(&[30, 240, 500, 1000], |n, t| 1e5 * (1.0 - n as f64 * 0.0006) * (3.0 * (7.3 * t).sin()).exp());
    assert!(costs.is_empty() && uneven.len() == 4, "{costs:?}");
    // nor of one that stands while a long step is worked on, its frames with the same generation in them, and lands now and then; where it
    // lands some times in each turn, that its frames cost it nothing
    for (every, from) in [0.8, 0.5, 0.3, 0.2, 0.1].into_iter().flat_map(|e| (0..20).map(move |k| (e, k))) {
      let lands = |t: f64| ((t / every) + 0.05 * from as f64).fract() < 0.001 / every;
      let (costs, _) = measured(&[30, 500], |_, t| if lands(t) { 1e9 } else { 0.0 });
      assert!(costs.iter().all(|c| (c.share - 1.0).abs() < 0.12), "landing every {every} s, from {from}: {costs:?}");
    }
    // one rate alone at which the strides come apart now and then: it is told of the others
    let (costs, uneven) = measured(&[30, 120, 240, 500], |n, t| 1e5 * if n == 500 && (t * 1.7).fract() < 0.5 { 0.15 } else { 1.0 - n as f64 * 0.0006 });
    assert_eq!((costs.iter().map(|c| c.fps).collect::<Vec<_>>(), uneven), (vec![30, 120, 240], vec![500]));
  }

  /// spec: view.cap-cost
  #[test]
  fn a_loss_is_against_the_best_there_is_and_what_is_measured_later_joins_what_was() {
    let cost = |fps, share| Cost { fps, drawn: fps as f32, speed: 1e5 * share as f64, share, spread: 0.0, day: "2026-12-24".into() };
    let of = |of: &str, costs| Costs { of: of.into(), rule: "B3/S23".into(), costs, ..Default::default() };
    let mut c = Costs::default();
    assert_eq!(c.loss(30), None);
    c.with(of("a", vec![cost(30, 1.0), cost(500, 0.7)]));
    assert!((c.loss(500).unwrap() - 0.3).abs() < 1e-6 && c.loss(30) == Some(0.0));
    c.with(of("a", vec![cost(30, 1.0), cost(240, 0.85)]));
    assert_eq!(c.costs.iter().map(|c| c.fps).collect::<Vec<_>>(), [30, 240, 500]);
    // (one that came out better than the fewest frames: nothing is slower than the best by less than nothing)
    c.with(of("a", vec![cost(30, 1.0), cost(60, 1.02)]));
    assert_eq!(c.loss(60), Some(0.0));
    assert!((c.loss(30).unwrap() - 0.0196).abs() < 1e-3);
    // measured against other fewest frames, 20 a second: joined by a rate that both have
    c.with(of("a", vec![cost(20, 1.0), cost(500, 0.69)]));
    assert_eq!(c.costs.iter().map(|c| c.fps).collect::<Vec<_>>(), [20, 30, 60, 240, 500]);
    assert!((c.at(20).unwrap().share - 0.7 / 0.69).abs() < 1e-6 && (c.at(500).unwrap().share - 0.7).abs() < 1e-6, "{c:?}");
    // nothing more is told of a rate that said nothing the next time, and again once it does
    c.with(Costs { uneven: vec![240], ..of("a", vec![cost(30, 1.0), cost(60, 1.02)]) });
    assert_eq!((c.at(240), c.left(240), c.uneven.clone()), (None, None, vec![240]));
    c.with(of("a", vec![cost(30, 1.0), cost(240, 0.85)]));
    assert!(c.uneven.is_empty() && c.loss(240).is_some());
    // where the run is five times as slow by now, as on another engine, or the window is another, the older ones say nothing any more
    let slow = |c: Cost| Cost { speed: 0.2 * c.speed, ..c };
    let (mut d, mut e) = (c.clone(), c.clone());
    d.with(of("a", vec![slow(cost(30, 1.0)), slow(cost(240, 0.99))]));
    assert_eq!(d.costs.iter().map(|c| c.fps).collect::<Vec<_>>(), [30, 240]);
    e.with(Costs { on: On { px: (2560, 1440), ..Default::default() }, ..of("a", vec![cost(30, 1.0), cost(500, 0.6)]) });
    assert_eq!(e.costs.len(), 2);
    // of another universe: none of the one before
    c.with(of("b", vec![cost(30, 1.0), cost(240, 0.9)]));
    assert_eq!((c.of.as_str(), c.costs.len()), ("b", 2));
  }
}
