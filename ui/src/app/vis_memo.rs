//! The recursion's memo as its visuals read it (ui/spec.html, Visuals: the recursion's memo; `vismemo.*`):
//! a step of the recursion window by window, a level's table slot by slot, and one node with its entry.
//!
//! All of it is the engine's own. A step is recorded by the recursion as it takes it
//! (`Universe::record_next_step`): while the universe runs, one a few times a second; while it stands, the
//! next one whenever it is taken, by hand or by playing on. Where the universe stands and no step led to
//! where it stands, the one it would take from there is recorded in its place
//! (`Universe::rehearse_step`), and said to be that. A table is read a stretch at a time
//! (`Universe::memo_part`), as much of it at a frame as its share of the session's thread allows. While
//! another engine than the recursion holds the state nothing is read: what was read last stays, of the
//! generation it says, and which engine holds the state now is said.

use std::{any::Any, collections::HashMap, hash::BuildHasherDefault, sync::Arc, time::Duration};

use ghl::{
  inspect::{Answer, Ask, LevelInfo, Observer, StepLevel, StepRecord, StepSquare, StepWave, Tile},
  live::{Layer, Mark, View},
  EngineKind, Rect, NONE,
};

use super::{values::group, vis_eng::holder_words, vis_table::Short};
use crate::work::Stamp;

/// The least time between two steps recorded while the universe runs: a recorded one takes up to two thirds
/// longer, and one thread.
pub const STEP_EVERY: Duration = Duration::from_millis(300);
/// What the step a standing universe would take may take of the session's thread to be recorded.
pub const REHEARSE: Duration = Duration::from_millis(60);
/// What reading a stretch of a table may take of the session's thread at a frame.
pub const STRETCH: Duration = Duration::from_micros(250);
/// The slots a table's picture has at the most, 1,024 a row: a larger table has several to a point.
pub const SLOTS_MOST: u64 = 1 << 20;
/// The steps Learning, Waves and Floor keep of the run, older ones taken together once there are more.
pub const STEPS_KEPT: usize = 2048;
/// The steps Memo entry keeps of its node.
pub const NODE_KEPT: usize = 512;
/// The squares a step's shares are counted over at the most: a larger one has larger squares.
const AREA_MOST: u64 = 1 << 18;

/// Why there is nothing to show of the memo while `holder` holds the state.
pub fn why_not(holder: EngineKind) -> String {
  format!("the {} holds the state: the recursion, whose memo this is, takes no step", holder_words(holder))
}

// ---- a step --------------------------------------------------------------------------------------------

/// A step as the session's thread has it for the frame: the newest recorded.
#[derive(Clone, Debug, Default)]
pub struct StepSeen {
  /// another step, or another reason for none, another number
  pub seq: u64,
  /// the universe's generation
  pub generation: u64,
  pub why: Option<String>,
  /// the engine that holds the state now, where it is not the recursion: the step is one of before
  pub held: Option<&'static str>,
  pub rec: Option<Arc<StepRecord>>,
  pub states: u32,
  /// the level of the quadtree's root (a step's own root is larger: the empty squares round it with it)
  pub root: u32,
  /// where something lives of what the step's windows lay over, as the universe stood when it was looked at
  pub alive: Arc<Alive>,
  /// it is the step the universe would take from where it stands, and has not taken
  pub rehearsed: bool,
}

impl StepSeen {
  /// The last step a universe's recursion recorded.
  pub fn recorded(u: &ghl::Universe) -> Option<StepSeen> {
    let rec = u.step_record()?;
    let alive = Arc::new(Alive::of(u, &rec));
    Some(StepSeen { seq: 1, generation: u.generation(), why: None, held: None, rec: Some(rec), states: u.rule().states(), root: root_of(u), alive, rehearsed: false })
  }
}

/// The step the memo's visuals show, followed on the session's thread: one for all of them.
#[derive(Debug, Default)]
pub struct StepFetch {
  seen: StepSeen,
  /// when a step was last asked to be recorded
  armed: Option<Stamp>,
  /// the generation from which a step could not be recorded in the time it has
  failed: Option<u64>,
  /// the step the recursion recorded last, looked at once
  taken: Option<Arc<StepRecord>>,
}

impl StepFetch {
  /// The step to show at this frame. Asked several times at one frame, it reads once.
  pub fn turn(&mut self, u: &ghl::Universe, running: bool) -> StepSeen {
    let (g, holder) = (u.generation(), u.holder());
    if holder != EngineKind::Host {
      let held = Some(holder_words(holder));
      let why = self.seen.rec.is_none().then(|| why_not(holder));
      if (self.seen.held, &self.seen.why) != (held, &why) {
        (self.seen.held, self.seen.why) = (held, why);
        self.seen.seq += 1;
      }
      (self.armed, self.failed) = (None, None);
      self.seen.generation = g;
      return self.seen.clone();
    }
    if self.seen.held.take().is_some() {
      self.seen.seq += 1;
    }
    let show = |s: &mut StepSeen, rec: Option<Arc<StepRecord>>, rehearsed: bool, why: Option<String>| {
      let same = match (&s.rec, &rec) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => s.why == why,
        _ => false,
      };
      if !same {
        *s = StepSeen { seq: s.seq + 1, generation: g, why, held: None, rec, states: u.rule().states(), root: root_of(u), alive: Arc::default(), rehearsed };
        if let Some(r) = s.rec.as_ref() {
          s.alive = Arc::new(Alive::of(u, r));
        }
      }
    };
    // the last step the run recorded, once (none after an edit: what was shown is of another course)
    let taken = u.step_record();
    let new = match (&taken, &self.taken) {
      (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
      (a, _) => a.is_some(),
    };
    self.taken = taken.clone();
    if let Some(r) = taken.as_ref().filter(|_| new) {
      // (a step taken as it was rehearsed finds all that the rehearsal made: what it had to compute is
      // what the rehearsal says)
      if self.seen.rehearsed && self.seen.rec.as_ref().is_some_and(|o| (o.generation, o.step) == (r.generation, r.step)) {
        self.seen.rehearsed = false;
        self.seen.seq += 1;
      } else {
        show(&mut self.seen, taken.clone(), false, None);
      }
    }
    if (!running || self.armed.as_ref().is_none_or(|at| at.elapsed() >= STEP_EVERY)) && u.record_next_step() {
      self.armed = Some(Stamp::now());
    }
    if !running && !(taken.is_some() && ends_at(&self.seen, g)) && self.failed != Some(g) {
      match u.rehearse_step(None, REHEARSE) {
        Some(r) => show(&mut self.seen, Some(r), true, None),
        None => {
          self.failed = Some(g);
          if taken.is_none() {
            show(&mut self.seen, None, false, Some(NO_STEP.into()));
          }
        }
      }
    } else if self.seen.rec.is_none() {
      show(&mut self.seen, None, false, Some(NO_STEP.into()));
    }
    self.seen.generation = g;
    self.seen.clone()
  }
}

/// The tiles something lives in, of a rectangle: the smallest of the quadtree's, or larger ones where there are
/// too many.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alive {
  level: u32,
  /// the first tile across and down, how many of each, and whether something lives in each
  tiles: (i64, i64, usize, usize),
  on: Vec<bool>,
}

/// The tiles of [`Alive`] at the most: reading them is some hundred microseconds of the session's thread.
const ALIVE_MOST: usize = 1 << 17;

impl Alive {
  fn of(u: &ghl::Universe, rec: &StepRecord) -> Alive {
    let Some(rect) = ground(rec) else { return Alive::default() };
    let (base, o) = (u.base_tile_log2(), u.observer());
    let mut level = base;
    while (rect.w >> level).saturating_add(2).saturating_mul((rect.h >> level).saturating_add(2)) > ALIVE_MOST as u64 && level < 60 {
      level += 1;
    }
    let (tx, ty, nx, ny) = rect.tiles(level);
    let ids = o.ids(rect, level).poll().unwrap_or_default();
    if ids.len() != nx * ny {
      return Alive::default();
    }
    let empty = empty_node(&o, base, level);
    Alive { level, tiles: (tx, ty, nx, ny), on: ids.iter().map(|&id| id != NONE && Some(id) != empty).collect() }
  }
  /// Whether something lives in the tile a cell is in; where that is not known, so it is taken to be.
  fn at(&self, x: i64, y: i64) -> bool {
    let (tx, ty, nx, ny) = self.tiles;
    let (i, j) = ((x >> self.level) - tx, (y >> self.level) - ty);
    if self.on.is_empty() || i < 0 || j < 0 || i as usize >= nx || j as usize >= ny {
      return true;
    }
    self.on[j as usize * nx + i as usize]
  }
}

/// The part of a window its result lies over: its middle.
fn middle(a: &Ask) -> (i64, i64, i64, i64) {
  let q = 1i64 << (a.level - 2);
  (a.x.saturating_add(q), a.y.saturating_add(q), a.x.saturating_add(3 * q), a.y.saturating_add(3 * q))
}

/// The rectangle a step's results lay in; none where it asked for nothing.
fn ground(rec: &StepRecord) -> Option<Rect> {
  let of = rec.asks.iter().filter(|a| a.answer != Answer::Made).map(middle);
  let (x0, y0, x1, y1) = of.reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))?;
  Some(Rect::from_corners(x0, y0, x1, y1))
}

/// The level of the quadtree's root.
fn root_of(u: &ghl::Universe) -> u32 {
  u.level_infos(Duration::ZERO).last().map_or(0, |l| l.level)
}

/// Why there is no step yet while the recursion holds the state.
const NO_STEP: &str = "no step of the recursion has been recorded yet: the next one is";

/// Whether the step shown is the one that led to generation `g`.
fn ends_at(s: &StepSeen, g: u64) -> bool {
  !s.rehearsed && s.rec.as_ref().is_some_and(|r| r.generation.checked_add(1 << r.step) == Some(g))
}

/// What the thread beside the run works a step's data out of.
pub type StepJob = StepSeen;

/// A step as the visuals draw it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepData {
  pub seq: u64,
  /// the generation the step ended at; of one not taken yet, the one it begins at; with no step, the
  /// universe's
  pub generation: u64,
  pub why: Option<String>,
  /// the engine that holds the state now, where it is not the recursion
  pub held: Option<&'static str>,
  pub rehearsed: bool,
  /// the engine's record (an empty one where there is none), and the rule's states
  pub rec: Arc<StepRecord>,
  pub states: u32,
  pub root: u32,
  /// its waves, from the root down
  pub waves: Vec<StepWave>,
  /// what it did with the squares its windows lay over, and the same as marks over the cells: a run of
  /// squares alike each ([`FOUND`], [`COMPUTED`]), and each window computed at the floor ([`WINDOW`])
  pub area: StepArea,
  pub marks: Vec<Mark>,
  /// what working this out took beside the run (seconds)
  pub took: f64,
}

/// The squares of `2^level` cells a side that a step's windows lay over: those it computed something of, those
/// it found, and those nothing lives on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StepArea {
  pub level: u32,
  pub computed: u64,
  pub found: u64,
  pub empty: u64,
}

impl StepArea {
  /// The squares something lives on before, in or after the step.
  pub fn live(&self) -> u64 {
    self.computed + self.found
  }
}

impl StepData {
  /// The same with what recording it took held at `took` seconds (a test's picture).
  pub fn pinned(&self, took: f64) -> StepData {
    let mut rec = (*self.rec).clone();
    rec.took = Duration::from_secs_f64(took);
    StepData { took, rec: Arc::new(rec), ..self.clone() }
  }
  /// Generations of the step.
  pub fn gens(&self) -> u64 {
    1 << self.rec.step
  }
  /// The windows asked for that something lives in, those found, those made of their parts, those computed
  /// at the floor.
  pub fn totals(&self) -> [u64; 4] {
    self.rec.levels.iter().fold([0; 4], |t, l| [t[0] + l.asked(), t[1] + l.found + l.again, t[2] + l.made, t[3] + l.computed])
  }
  /// The levels the step computed windows of at the floor: twice a base tile's side as a rule, twice that
  /// where the step is shorter than such a window leaps; with none computed, the first of them.
  pub fn floor_levels(&self) -> Vec<StepLevel> {
    let v: Vec<StepLevel> = self.rec.levels.iter().filter(|l| l.computed > 0).copied().collect();
    if !v.is_empty() {
      return v;
    }
    let l = self.rec.tile + 1;
    vec![self.rec.levels.iter().find(|n| n.level == l).copied().unwrap_or(StepLevel { level: l, ..Default::default() })]
  }
  /// The generations a window of a level leaps in this step.
  pub fn leap(&self, level: u32) -> u64 {
    (1u64 << level.saturating_sub(2).min(63)).min(self.gens())
  }
  /// The side of a window of the floor in cells, the largest where there are several, and the generations it is
  /// stepped.
  pub fn floor(&self) -> (u64, u64) {
    let l = self.floor_levels().last().map_or(self.rec.tile + 1, |l| l.level);
    (1 << l, self.leap(l))
  }
  /// The cells stepped at the floor, each generation of each, and those that gave: a quarter of a window.
  pub fn floor_cells(&self) -> (u64, u64) {
    self.floor_levels().iter().fold((0, 0), |(s, g), l| {
      let n = l.computed.saturating_mul(1 << (2 * l.level));
      (s.saturating_add(n.saturating_mul(self.leap(l.level))), g.saturating_add(n / 4))
    })
  }
}

/// A step's data, worked out beside the run.
pub fn work(s: StepJob) -> StepData {
  let t0 = Stamp::now();
  let Some(rec) = s.rec else { return StepData { seq: s.seq, generation: s.generation, why: s.why, held: s.held, ..Default::default() } };
  let generation = if s.rehearsed { rec.generation } else { rec.generation.saturating_add(1 << rec.step) };
  let waves = rec.waves();
  let (area, marks) = area_of(&rec, &s.alive);
  StepData { seq: s.seq, generation, why: None, held: s.held, rehearsed: s.rehearsed, states: s.states, root: s.root, waves, area, marks, took: t0.elapsed().as_secs_f64(), rec }
}

/// A mark over squares the memo held: `value` the level of the smallest window found there.
pub const FOUND: u32 = 0;
/// A mark over squares something was computed of at the floor.
pub const COMPUTED: u32 = 1;
/// The middle of a window computed at the floor, which it gave.
pub const WINDOW: u32 = 2;

/// The squares a step's windows lay over, as fine as they can be counted, and their marks. One found where
/// nothing lives is empty, whatever window it was found in: a large one has much of nothing in it.
fn area_of(rec: &StepRecord, alive: &Alive) -> (StepArea, Vec<Mark>) {
  let Some(rect) = ground(rec) else { return Default::default() };
  let mut level = rec.tile.saturating_sub(1);
  while (rect.w >> level).saturating_add(2).saturating_mul((rect.h >> level).saturating_add(2)) > AREA_MOST && level < 60 {
    level += 1;
  }
  let (level, mut map) = rec.map(rect, level);
  let (tx, ty, nx, _) = rect.tiles(level);
  for (i, s) in map.iter_mut().enumerate().filter(|(_, s)| s.answer == Some(Answer::Found)) {
    if !alive.at((tx + (i % nx) as i64) << level, (ty + (i / nx) as i64) << level) {
      s.answer = None;
    }
  }
  let mut a = StepArea { level, ..Default::default() };
  for s in &map {
    match s.answer {
      Some(Answer::Computed) => a.computed += 1,
      Some(_) => a.found += 1,
      None => a.empty += 1,
    }
  }
  let alike = |s: &StepSquare| s.answer.map(|w| (w == Answer::Computed, s.level));
  let mut marks = Vec::new();
  for (j, row) in map.chunks(nx.max(1)).enumerate() {
    let mut i = 0;
    for run in row.chunk_by(|a, b| alike(a) == alike(b)) {
      if let Some((computed, l)) = alike(&run[0]) {
        marks.push(Mark {
          rect: Rect::new((tx + i as i64) << level, (ty + j as i64) << level, (run.len() as u64) << level, 1 << level),
          kind: if computed { COMPUTED } else { FOUND },
          value: l as u64,
        });
      }
      i += run.len();
    }
  }
  // (a window computed at several times of the step is framed once)
  let mut windows: Vec<(i64, i64, i64, i64)> = rec.asks.iter().filter(|a| a.answer == Answer::Computed).map(middle).collect();
  windows.sort_unstable();
  windows.dedup();
  marks.extend(windows.into_iter().map(|(x0, y0, x1, y1)| Mark { rect: Rect::from_corners(x0, y0, x1, y1), kind: WINDOW, value: 0 }));
  (a, marks)
}

/// The marks a frame carries of a step at the most: past them the rest are left out, and the legend says so.
const MARKS_MOST: usize = 120_000;

/// What the last step did, over the cells (`vismemo.computed`, `overlay.outcomes`): the marks in view of the
/// step worked out last, and the step itself for the legend. While another engine holds the state, what the
/// recursion would have to compute now, which brings the state into the quadtree.
pub fn outcomes_layer(u: &mut ghl::Universe, view: &View, d: Option<Arc<StepData>>) -> Layer {
  let rect = view.rect();
  let name = "outcomes".to_string();
  if u.holder() != EngineKind::Host {
    let (level, of) = u.outcome_tiles(rect);
    let (tx, ty, nx, ny) = rect.tiles(level);
    if of.len() != nx * ny {
      return Layer { name, text: vec![format!("{} tiles of {} cells a side in view: too many to mark", group((nx * ny) as u64), side_text(level))], ..Default::default() };
    }
    let mut marks = Vec::new();
    for (i, o) in of.iter().enumerate().filter(|(_, o)| **o != ghl::inspect::Outcome::Empty) {
      let kind = if *o == ghl::inspect::Outcome::Hit { FOUND } else { COMPUTED };
      marks.push(Mark { rect: Rect::new((tx + (i % nx) as i64) << level, (ty + (i / nx) as i64) << level, 1 << level, 1 << level), kind, value: level as u64 });
    }
    let of = |k: u32| group(marks.iter().filter(|m| m.kind == k).count() as u64);
    let text = format!(
      "the {} holds the state; the recursion, taking a step now, would find {} tiles of {} cells a side in view and compute {}",
      holder_words(u.holder()),
      of(FOUND),
      side_text(level),
      of(COMPUTED)
    );
    return Layer { name, marks, text: vec![text], ..Default::default() };
  }
  let Some(d) = d else { return Layer { name, text: vec!["a step is being recorded".into()], ..Default::default() } };
  let meets = |r: &Rect| {
    r.x < rect.x.saturating_add_unsigned(rect.w)
      && rect.x < r.x.saturating_add_unsigned(r.w)
      && r.y < rect.y.saturating_add_unsigned(rect.h)
      && rect.y < r.y.saturating_add_unsigned(r.h)
  };
  let mut marks: Vec<Mark> = d.marks.iter().filter(|m| meets(&m.rect)).copied().collect();
  let mut text = vec![step_words(&d)];
  if marks.len() > MARKS_MOST {
    text.push(format!("{} marks in view left out: zoom in to see each", group((marks.len() - MARKS_MOST) as u64)));
    marks.truncate(MARKS_MOST);
  }
  Layer { name, marks, text, payload: Some(d as Arc<dyn Any + Send + Sync>), ..Default::default() }
}

/// A step in the legend's words: which, and what of the live area it computed and found.
pub fn step_words(d: &StepData) -> String {
  if let Some(why) = &d.why {
    return why.clone();
  }
  let [_, found, _, computed] = d.totals();
  let live = d.area.live();
  format!(
    "{}: {} of the live area computed, {} found in the memo; {} windows of {} cells a side computed at the floor, {} found",
    which_step(d),
    percent(d.area.computed, live),
    percent(d.area.found, live),
    group(computed),
    group(d.floor().0),
    group(found)
  )
}

/// Which step it is: of so many generations, and to where; of one not taken yet, from where.
pub fn which_step(d: &StepData) -> String {
  let gens = match d.gens() {
    1 => "1 generation".to_string(),
    n if n < 1 << 24 => format!("{} generations", group(n)),
    _ => format!("2^{} generations", d.rec.step),
  };
  if d.rehearsed {
    format!("the step of {gens} it would take from generation {}", group(d.generation))
  } else {
    format!("the step of {gens} to generation {}", group(d.generation))
  }
}

/// A share with one decimal; a dash where there is nothing to share.
pub fn percent(a: u64, of: u64) -> String {
  if of == 0 {
    "–".into()
  } else {
    format!("{:.1} %", 100.0 * a as f64 / of as f64)
  }
}

// ---- the universe as the quadtree holds it ---------------------------------------------------------------

/// The IDs a frame had, by which the next tells those that changed.
#[derive(Debug, Default)]
pub struct IdsSeen {
  generation: u64,
  level: u32,
  /// the reclaims the memo had: each numbers the nodes anew
  epoch: u64,
  /// the tiles: the first across and down, how many of each
  tiles: (i64, i64, usize, usize),
  ids: Vec<u32>,
  moved: Vec<bool>,
  /// the generation they are weighed against
  since: Option<u64>,
}

impl IdsSeen {
  fn at(&self, tx: i64, ty: i64) -> Option<usize> {
    let (i, j) = (tx.checked_sub(self.tiles.0)?, ty.checked_sub(self.tiles.1)?);
    ((0..self.tiles.2 as i64).contains(&i) && (0..self.tiles.3 as i64).contains(&j)).then(|| j as usize * self.tiles.2 + i as usize)
  }
}

/// A node's mark: nothing lives in it.
pub const EMPTY: u32 = 0;
/// The bits of a mark of a node that is not empty: it is one; another tile in view has its ID; its ID is
/// another than in the step before; and from [`MANY`] on, how many tiles share it, as a power of two up to 8.
pub const LIVES: u32 = 1;
pub const SHARED: u32 = 2;
pub const MOVED: u32 = 4;
pub const MANY: u32 = 3;

/// The tiles of the level chosen as the quadtree holds them (`vismemo.tree`, `overlay.nodes`): a mark each,
/// `value` its ID; and in words how many different ones there are among those that are not empty.
///
/// `ranked`: a test's picture. An ID is the number a node was given as it was first met, which with threads and
/// strides cut by the clock is another in every run: in its place stands which one of the tiles in view it is,
/// the first of its content.
pub fn nodes_layer(u: &mut ghl::Universe, view: &View, level: u32, was: &mut IdsSeen, ranked: bool) -> Layer {
  let level = level.max(u.base_tile_log2());
  let rect = view.rect();
  let (tx, ty, nx, ny) = rect.tiles(level);
  let name = "nodes".to_string();
  let ids = u.node_ids(rect, level);
  if ids.len() != nx.saturating_mul(ny) {
    return Layer {
      name,
      text: vec![format!("{} nodes of {} cells a side in view: too many to mark; a level up has fewer (F =)", group(nx.saturating_mul(ny) as u64), side_text(level))],
      ..Default::default()
    };
  }
  let (generation, epoch) = (u.generation(), epoch_of(u, level));
  let empty = empty_node(&u.observer(), u.base_tile_log2(), level);
  let mut count: HashMap<u32, u32, BuildHasherDefault<Short>> = HashMap::default();
  for &id in ids.iter().filter(|&&id| id != NONE && Some(id) != empty) {
    *count.entry(id).or_default() += 1;
  }
  let comparable = (was.level, was.epoch) == (level, epoch) && was.generation <= generation && !was.ids.is_empty();
  let since = if was.generation == generation { was.since } else { Some(was.generation) }.filter(|_| comparable);
  let mut moved = vec![false; ids.len()];
  if comparable {
    for (i, m) in moved.iter_mut().enumerate() {
      let k = was.at(tx + (i % nx) as i64, ty + (i / nx) as i64);
      *m = k.is_some_and(|k| if was.generation == generation { was.moved[k] } else { was.ids[k] != ids[i] });
    }
  }
  let mut marks = Vec::with_capacity(ids.len());
  let mut changed = 0u64;
  for (i, &id) in ids.iter().enumerate().filter(|(_, &id)| id != NONE) {
    let n = count.get(&id).copied().unwrap_or(0);
    let kind = if n == 0 { EMPTY } else { LIVES | if n > 1 { SHARED } else { 0 } | n.ilog2().min(3) << MANY } | if moved[i] { MOVED } else { 0 };
    changed += moved[i] as u64;
    marks.push(Mark { rect: Rect::new((tx + (i % nx) as i64) << level, (ty + (i / nx) as i64) << level, 1 << level, 1 << level), kind, value: id as u64 });
  }
  let placed: u64 = count.values().map(|&n| n as u64).sum();
  let mut text = format!(
    "level {level}: {} distinct among the {} nodes of {} cells a side in view that are not empty, {}",
    group(count.len() as u64),
    group(placed),
    side_text(level),
    percent(count.len() as u64, placed)
  );
  if let Some(g) = since {
    text += &format!("; {} changed since generation {}", group(changed), group(g));
  }
  if ranked {
    let mut rank: HashMap<u64, u64, BuildHasherDefault<Short>> = HashMap::default();
    for m in &mut marks {
      let next = rank.len() as u64;
      m.value = *rank.entry(m.value).or_insert(next);
    }
  }
  *was = IdsSeen { generation, level, epoch, tiles: (tx, ty, nx, ny), ids, moved, since };
  Layer { name, marks, text: vec![text], ..Default::default() }
}

/// The ID of the empty node of a level, from the empty base tile up.
fn empty_node(o: &Observer, base: u32, level: u32) -> Option<u32> {
  (base + 1..=level).try_fold(0, |below, l| o.memo_lookup(l, [below; 4]).poll().flatten().map(|e| e.id))
}

// ---- the run, step by step -------------------------------------------------------------------------------

/// One level in the steps of a [`StepWas`]: the windows of it asked for, those the memo did not hold, and those
/// computed at the floor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asked {
  pub level: u32,
  pub asked: u64,
  pub missed: u64,
  pub computed: u64,
}

/// A step recorded, or several taken together once the log is long: the last one's end, how many, and what
/// they asked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepWas {
  /// the generation the first of them began at, and the one the last ended at
  pub from: u64,
  pub generation: u64,
  pub steps: u32,
  pub waves: u32,
  pub levels: Vec<Asked>,
}

impl StepWas {
  pub fn of(d: &StepData) -> StepWas {
    let levels = d.rec.levels.iter().filter(|l| l.asked() > 0).map(|l| Asked { level: l.level, asked: l.asked(), missed: l.missed(), computed: l.computed }).collect();
    StepWas { from: d.rec.generation, generation: d.generation, steps: 1, waves: d.waves.len() as u32, levels }
  }
  pub fn sum(&self) -> Asked {
    self.levels.iter().fold(Asked::default(), |t, l| Asked { level: 0, asked: t.asked + l.asked, missed: t.missed + l.missed, computed: t.computed + l.computed })
  }
  pub fn level(&self, level: u32) -> Option<&Asked> {
    self.levels.iter().find(|l| l.level == level)
  }
  /// This one and the one after it as one.
  fn with(&self, next: &StepWas) -> StepWas {
    let mut levels = self.levels.clone();
    for n in &next.levels {
      match levels.iter_mut().find(|l| l.level == n.level) {
        Some(l) => (l.asked, l.missed, l.computed) = (l.asked + n.asked, l.missed + n.missed, l.computed + n.computed),
        None => levels.push(*n),
      }
    }
    levels.sort_by_key(|l| l.level);
    StepWas { from: self.from, generation: next.generation, steps: self.steps + next.steps, waves: next.waves, levels }
  }
}

/// The steps recorded along the run, the oldest first, from the first after a visual of them was opened.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepLog {
  pub steps: Vec<StepWas>,
}

impl StepLog {
  /// A step noted: one the run took. A run gone back begins the log again.
  pub fn note(&mut self, d: &StepData) {
    if d.why.is_some() || d.rehearsed {
      return;
    }
    if self.steps.last().is_some_and(|l| l.generation >= d.generation) {
      if self.steps.last().is_some_and(|l| l.generation == d.generation) {
        return;
      }
      self.steps.clear();
    }
    self.steps.push(StepWas::of(d));
    if self.steps.len() > STEPS_KEPT {
      // (the older half taken two by two: how they went stays, and their counts are exact)
      let half = self.steps.len() / 2 / 2 * 2;
      let late = self.steps.split_off(half);
      let old: Vec<StepWas> = self.steps.chunks(2).map(|p| p[0].with(&p[1])).collect();
      self.steps = old;
      self.steps.extend(late);
    }
  }
  /// The windows asked for, not found and computed in all the steps kept, and how many those are.
  pub fn sum(&self) -> (Asked, u64) {
    self.steps.iter().fold(Default::default(), |(t, n), s| {
      let a = s.sum();
      (Asked { level: 0, asked: t.asked + a.asked, missed: t.missed + a.missed, computed: t.computed + a.computed }, n + s.steps as u64)
    })
  }
  /// The generation the first step kept began at.
  pub fn from(&self) -> u64 {
    self.steps.first().map_or(0, |s| s.from)
  }
  /// The levels asked for in any of them, the smallest windows first.
  pub fn levels(&self) -> Vec<u32> {
    let mut v: Vec<u32> = self.steps.iter().flat_map(|s| s.levels.iter().map(|l| l.level)).collect();
    v.sort_unstable();
    v.dedup();
    v
  }
}

// ---- a table ---------------------------------------------------------------------------------------------

/// What a point of a table's picture says, a byte: a slot's, or several slots' of a table larger than the
/// picture. How far from its home the farthest node in it lies ([`HOME`] in it, then a slot, two, three or
/// more), nothing where it is empty; how many of its slots are taken, in fifteenths; and [`FRESH`], a node made
/// in the last step recorded.
pub type SlotPoint = u8;
pub const HOME: SlotPoint = 1;
pub const FRESH: SlotPoint = 0x80;

/// How far off home a point's farthest node lies: 0 home, 1, 2, 3 or more; none where it is empty.
pub fn off_home(p: SlotPoint) -> Option<u8> {
  (p & 7).checked_sub(HOME)
}
/// The share of a point's slots taken.
pub fn load_of(p: SlotPoint) -> f32 {
  (p >> 3 & 15) as f32 / 15.0
}
pub fn point(taken: u32, per: u32, far: u32, fresh: bool) -> SlotPoint {
  if taken == 0 {
    return 0;
  }
  let load = (15 * taken).div_ceil(per).min(15) as u8;
  (far.min(3) as u8 + HOME) | load << 3 | if fresh { FRESH } else { 0 }
}

/// The distances from home counted one by one; the last is of so many slots and more.
pub const FAR: usize = 32;

/// A level's table as it was read through.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableData {
  /// the generation it was read at, last
  pub generation: u64,
  pub why: Option<String>,
  /// the engine that holds the state now, where it is not the recursion
  pub held: Option<&'static str>,
  pub level: u32,
  pub slots: u64,
  pub nodes: u64,
  pub bytes: u64,
  /// the slots a point has, the points, and where a point is a slot the node in it: its ID and one, nothing
  /// where it is empty
  pub per: u32,
  pub points: Arc<Vec<SlotPoint>>,
  pub ids: Arc<Vec<u32>>,
  /// the nodes by their distance from their home slot, the last of so many slots and more; the nodes that have
  /// a result, and those entered in the step `step`
  pub far: Vec<u64>,
  /// the slots all of them together lie from home, where the distances are not all counted one by one
  pub further: Option<u64>,
  pub results: u64,
  pub fresh: u64,
  /// the last step recorded whose nodes are marked: from which generation, and its generations
  pub step: Option<(u64, u64, bool)>,
  /// every level's table: its level, its slots, its nodes, its bytes, the distinct tiles of the universe
  /// it has, where they were counted
  pub levels: Vec<LevelTable>,
}

/// A level's table in the list of them all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LevelTable {
  pub level: u32,
  pub slots: u64,
  pub nodes: u64,
  pub bytes: u64,
  /// the tiles of the universe not empty at that level, and how many different ones; counted as far as the
  /// time for it goes
  pub placed: Option<(u64, u64)>,
}

impl TableData {
  /// The node in slot `i`, where the picture has a point for it.
  pub fn node_in(&self, i: usize) -> Option<u32> {
    self.ids.get(i).and_then(|v| v.checked_sub(1))
  }
  /// The slots a lookup reads before it finds a node, on the mean: one, and one for each its node lies from
  /// home.
  pub fn probes(&self) -> f64 {
    let n: u64 = self.far.iter().sum();
    if n == 0 {
      return 0.0;
    }
    let further = self.further.map_or_else(|| self.far.iter().enumerate().map(|(d, &c)| d as f64 * c as f64).sum(), |f| f as f64);
    1.0 + further / n as f64
  }
  /// How far the farthest lies.
  pub fn farthest(&self) -> usize {
    self.far.iter().rposition(|&c| c > 0).unwrap_or(0)
  }
}

/// The table along the run, a reading each: of one level, from when it was first looked at.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableLog {
  level: u32,
  pub reads: Vec<TableWas>,
}

/// A table as it was read once: its generation, its nodes and slots, and the nodes the step before entered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableWas {
  pub generation: u64,
  pub nodes: u64,
  pub slots: u64,
  pub entered: u64,
}

impl TableLog {
  /// A reading noted, one a generation; begun again where the level is another, or the run went back.
  pub fn note(&mut self, d: &TableData) {
    if d.why.is_some() || d.held.is_some() || d.step.is_none_or(|s| s.2) {
      return;
    }
    if self.level != d.level || self.reads.last().is_some_and(|l| l.generation > d.generation) {
      *self = TableLog { level: d.level, reads: Vec::new() };
    }
    if self.reads.last().is_some_and(|l| l.generation == d.generation) {
      self.reads.pop();
    }
    self.reads.push(TableWas { generation: d.generation, nodes: d.nodes, slots: d.slots, entered: d.fresh });
    if self.reads.len() > NODE_KEPT {
      self.reads.remove(0);
    }
  }
}

/// A table being read a stretch at a time.
#[derive(Debug, Default)]
pub struct TableFetch {
  now: TableData,
  points: Vec<SlotPoint>,
  ids: Vec<u32>,
  /// the first slot not read yet, and the reclaims the table had when its first was read
  at: u64,
  epoch: u64,
  /// the point being read: its slots taken, its farthest node, and whether one is new
  here: (u32, u32, bool),
  /// the table read last
  last: Option<Arc<TableData>>,
}

impl TableFetch {
  /// The next stretch of the table of `level` read; the whole table, where that was its last. Begun again
  /// where the table was laid out anew (it grew, or its nodes were numbered anew) or the level is another.
  pub fn turn(&mut self, u: &ghl::Universe, level: u32, seen: &StepSeen, within: Duration) -> Option<TableData> {
    if u.holder() != EngineKind::Host {
      self.at = 0;
      return Some(TableData { generation: u.generation(), why: Some(why_not(u.holder())), level, ..Default::default() });
    }
    let Some(part) = u.memo_part(level, self.at..self.at + SLOTS_MOST * 4, within) else {
      self.at = 0;
      return Some(TableData { generation: u.generation(), why: Some(no_table(u, level)), level, levels: tables(u, within), ..Default::default() });
    };
    if self.at > 0 && (part.epoch, part.slots, part.level) != (self.epoch, self.now.slots, self.now.level) {
      self.at = 0;
      return self.turn(u, level, seen, within);
    }
    if self.at == 0 {
      let per = part.slots.div_ceil(SLOTS_MOST).max(1).next_power_of_two();
      let n = part.slots.div_ceil(per) as usize;
      (self.epoch, self.here) = (part.epoch, (0, 0, false));
      self.now = TableData { level, slots: part.slots, per: per as u32, far: vec![0; FAR], ..Default::default() };
      (self.points, self.ids) = (vec![0; n], if per == 1 { vec![0; n] } else { Vec::new() });
    }
    let fresh = seen.rec.as_ref().filter(|r| r.epoch == part.epoch).and_then(|r| r.levels.iter().find(|l| l.level == level).map(|l| (l.first_new..l.nodes, r)));
    let d = &mut self.now;
    d.step = fresh.as_ref().map(|(_, r)| (r.generation, 1 << r.step, seen.rehearsed));
    let per = d.per as u64;
    for (slot, s) in (part.first..).zip(&part.part) {
      if s.id != NONE {
        let new = fresh.as_ref().is_some_and(|(ids, _)| ids.contains(&s.id));
        self.here = (self.here.0 + 1, self.here.1.max(s.displacement), self.here.2 | new);
        if per == 1 {
          self.ids[slot as usize] = s.id + 1;
        }
        d.far[(s.displacement as usize).min(FAR - 1)] += 1;
        d.results += (s.result != NONE) as u64;
        d.fresh += new as u64;
      }
      if (slot + 1) % per == 0 {
        let (taken, far, new) = std::mem::take(&mut self.here);
        self.points[(slot / per) as usize] = point(taken, d.per, far, new);
      }
    }
    self.at += part.part.len() as u64;
    (d.generation, d.nodes, d.bytes) = (part.generation, part.entries, part.bytes);
    if self.at < d.slots {
      return None;
    }
    self.at = 0;
    d.levels = tables(u, within);
    (d.points, d.ids) = (Arc::new(std::mem::take(&mut self.points)), Arc::new(std::mem::take(&mut self.ids)));
    Some(std::mem::take(&mut self.now))
  }
  /// The table read last; `held`: as it was, where another engine holds the state now. And whether that is
  /// another than was handed on before.
  pub fn last(&mut self, held: Option<&'static str>) -> Option<(Arc<TableData>, bool)> {
    let d = self.last.as_ref().filter(|d| d.why.is_none())?;
    let new = d.held != held;
    if new {
      self.at = 0;
      self.last = Some(Arc::new(TableData { held, ..(**d).clone() }));
    }
    self.last.clone().map(|d| (d, new))
  }
  pub fn keep(&mut self, d: TableData) -> Arc<TableData> {
    let d = Arc::new(d);
    self.last = Some(d.clone());
    d
  }
  /// Whether it is in the middle of a table.
  pub fn begun(&self) -> bool {
    self.at > 0
  }
}

/// Why a level has no table.
fn no_table(u: &ghl::Universe, level: u32) -> String {
  if level <= u.base_tile_log2() {
    format!("nodes of {} cells a side are the base tiles, whose content is their cells: the memo keeps no results for them. A level up it does (F =)", side_words(level))
  } else {
    format!("the memo has no table of nodes of {} cells a side: the quadtree's root is smaller (F - goes a level down)", side_words(level))
  }
}

/// What walking the quadtree for its levels' tiles may take of the session's thread while the universe runs.
const WALK: Duration = Duration::from_micros(500);

/// Every level's table, and the tiles it has in the universe as far as they are counted in time: `within`, or
/// a moment where that is less. (Over a universe that stands there is time to count them all.)
fn tables(u: &ghl::Universe, within: Duration) -> Vec<LevelTable> {
  let of = |l: &LevelInfo| {
    let t = u.memo_part(l.level, 0..1, Duration::ZERO);
    LevelTable {
      level: l.level,
      slots: t.as_ref().map_or(0, |t| t.slots),
      nodes: l.entries,
      bytes: t.as_ref().map_or(0, |t| t.bytes),
      placed: l.counted.then_some((l.nonempty, l.distinct)),
    }
  };
  u.level_infos(within.max(WALK)).iter().map(of).collect()
}

/// A level's side in cells: `16`, `1,024`, `2⁴⁰` where it is long.
pub fn side_words(level: u32) -> String {
  if level < 24 {
    group(1u64 << level)
  } else {
    format!("2{}", crate::compose::vis::plot::raised(level as i32))
  }
}

/// The same in the chrome's words, whose face has no raised digits: `2^40`.
pub fn side_text(level: u32) -> String {
  if level < 24 {
    group(1u64 << level)
  } else {
    format!("2^{level}")
  }
}

// ---- a node ------------------------------------------------------------------------------------------------

/// The side of a node drawn cell by cell at the most; a larger one is drawn as so many squares a side.
pub const NODE_CELLS: u32 = 6;
/// The tiles in view a node is looked for among at the most, and the places of it that are kept.
const LOOK_MOST: usize = 1 << 17;
const PLACES_MOST: usize = 1024;

/// A square of the universe as it is drawn: a cell each, or, of a node too large for that, the live cells in
/// each of the squares it is made of.
#[derive(Clone, Debug, PartialEq)]
pub enum Square {
  Cells(Vec<u8>),
  /// the cells a side of each, and how many live in each, row by row
  Live(u64, Vec<u64>),
}

impl Default for Square {
  fn default() -> Square {
    Square::Cells(Vec::new())
  }
}

impl Square {
  /// The squares a side.
  pub fn side(&self) -> usize {
    match self {
      Square::Cells(c) => c.len().isqrt(),
      Square::Live(_, v) => v.len().isqrt(),
    }
  }
  pub fn is_empty(&self) -> bool {
    self.side() == 0
  }
}

/// Where the tiles in view with a node's content lie.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places {
  /// how many there are; none where the view has too many tiles to look through
  pub n: Option<u64>,
  /// their first cells, the first [`PLACES_MOST`] of them
  pub at: Vec<(i64, i64)>,
}

/// One node of the quadtree with its entry of the memo: the window a step asked for whose result lay over the
/// cell looked at, or, where the step asked for none of that side there, the tile the cell lies in; or a node
/// picked by its ID. (The recursion's windows lie a quarter of their side off the quadtree's own squares: the
/// middle of each is what it gives, and the middles together are the squares.)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NodeData {
  /// the generation the step it is of ended at (of one not taken, begins at); of a tile, or a node picked, the
  /// one it was read at
  pub generation: u64,
  pub why: Option<String>,
  /// the engine that holds the state now, where it is not the recursion
  pub held: Option<&'static str>,
  pub level: u32,
  /// the cell looked at, and the first cell of the square (none for one looked at by its ID)
  pub cell: Option<(i64, i64)>,
  pub at: Option<(i64, i64)>,
  /// the generation its cells are of, where a step asked for it there
  pub asked: Option<u64>,
  pub id: u32,
  pub empty: bool,
  /// its four quarters' IDs, north-west, north-east, south-west, south-east: the key it is found by. None for
  /// a base tile, whose content is its cells
  pub key: Option<[u32; 4]>,
  /// the node its middle is some generations on, where the memo holds it, and how many
  pub result: Option<u32>,
  pub gens: u64,
  pub population: u128,
  /// it, and its middle as the result has it
  pub now: Square,
  pub after: Square,
  /// where in view its content lies
  pub places: Places,
  /// the squares of half its side round it, four a row, its own quarters in the middle: none where no window
  /// the step asked for at the same moment has one, or the quadtree none
  pub around: Vec<u32>,
  /// what the last step recorded had for it
  pub step: Option<NodeStep>,
  /// the rule's states, and the level of the quadtree's root
  pub states: u32,
  pub root: u32,
}

/// A node in a step of the recursion: from which generation the step went and how far, whether it was not taken
/// yet, what it had for the node (none: it was not asked for) and how many times it was asked for, and where it
/// was not, the level of the smallest window over it that was found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NodeStep {
  pub generation: u64,
  pub gens: u64,
  pub rehearsed: bool,
  pub answer: Option<Answer>,
  pub times: u32,
  pub within: Option<u32>,
}

/// The node looked at: the one read last, and the place of it where no cell cursor names one. It is kept
/// until another is picked, whatever the pointer does.
#[derive(Debug, Default)]
pub struct NodeFetch {
  last: Option<Arc<NodeData>>,
  kept: Option<(i64, i64)>,
}

impl NodeFetch {
  /// The cell whose node is looked at while no cell cursor is placed: the one kept; another, by `pick`, before
  /// the first, and where nothing lives any more in the node of the one kept.
  pub fn cell(&mut self, pick: impl FnOnce() -> (i64, i64)) -> (i64, i64) {
    if self.last.as_ref().is_some_and(|d| d.empty && d.held.is_none()) {
      self.kept = None;
    }
    *self.kept.get_or_insert_with(pick)
  }
  /// Whether the node read last is one a step asked for.
  pub fn of_step(&self) -> bool {
    self.last.as_ref().is_some_and(|d| d.asked.is_some())
  }
  /// Another place named: by the cell cursor.
  pub fn placed(&mut self, at: (i64, i64)) {
    self.kept = Some(at);
  }
  /// The node read last ([`TableFetch::last`]).
  pub fn last(&mut self, held: Option<&'static str>) -> Option<(Arc<NodeData>, bool)> {
    let d = self.last.as_ref().filter(|d| d.why.is_none())?;
    let new = d.held != held;
    if new {
      self.last = Some(Arc::new(NodeData { held, ..(**d).clone() }));
    }
    self.last.clone().map(|d| (d, new))
  }
  pub fn keep(&mut self, d: NodeData) -> Arc<NodeData> {
    let d = Arc::new(d);
    self.last = Some(d.clone());
    d
  }
}

/// A node by its place, or one picked by its ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeAt {
  /// the node of the level chosen over this cell
  Cell(i64, i64),
  Id(u32, u32),
}

/// Whether a window's result, its middle, lies over a cell.
fn over(a: &Ask, (x, y): (i64, i64)) -> bool {
  let q = 1i128 << (a.level - 2);
  let holds = |from: i64, p: i64| (from as i128 + q..from as i128 + 3 * q).contains(&(p as i128));
  holds(a.x, x) && holds(a.y, y)
}

/// A node read, with its entry and what the last step had for it.
pub fn node(u: &ghl::Universe, view: &View, level: u32, at: NodeAt, seen: &StepSeen) -> NodeData {
  let g = u.generation();
  if u.holder() != EngineKind::Host {
    return NodeData { generation: g, level, why: Some(why_not(u.holder())), id: NONE, ..Default::default() };
  }
  let o = u.observer();
  // (the record's IDs are of the nodes as they were numbered since the last reclaim)
  let epoch = epoch_of(u, level);
  let rec = seen.rec.as_ref().filter(|r| r.epoch == epoch);
  let cell = match at {
    NodeAt::Cell(x, y) => Some((x, y)),
    NodeAt::Id(..) => None,
  };
  // the windows of that side whose results lay over the cell: the last of the step's moments
  let ask = rec.zip(cell).and_then(|(r, c)| r.asks.iter().filter(|a| a.level as u32 == level && over(a, c)).max_by_key(|a| a.t));
  let (level, id, place) = match (at, ask) {
    (NodeAt::Id(l, id), _) => (l, id, None),
    (_, Some(a)) => (level, a.id, Some((a.x, a.y))),
    (NodeAt::Cell(x, y), None) => {
      let (x0, y0) = ((x >> level) << level, (y >> level) << level);
      let id = o.ids(Rect::new(x0, y0, 1 << level, 1 << level), level).poll().and_then(|v| v.first().copied()).unwrap_or(NONE);
      (level, id, Some((x0, y0)))
    }
  };
  let end = |r: &StepRecord| if seen.rehearsed { r.generation } else { r.generation.saturating_add(1 << r.step) };
  let mut d = NodeData {
    generation: ask.and(rec).map_or(g, |r| end(r)),
    level,
    cell,
    at: place,
    asked: ask.zip(rec).map(|(a, r)| r.generation.saturating_add(a.t)),
    id,
    states: u.rule().states(),
    root: root_of(u),
    empty: id == NONE,
    ..Default::default()
  };
  d.step = seen.rec.as_ref().map(|r| {
    let mut s = NodeStep { generation: r.generation, gens: 1 << r.step, rehearsed: seen.rehearsed, ..Default::default() };
    if rec.is_some() {
      let mut mine = r.asks.iter().filter(|a| a.level as u32 == level && a.id == id);
      // (one of the place: what the step had there; one by its ID: what it had the first time)
      s.answer = ask.or(mine.clone().next()).map(|a| a.answer);
      s.times = mine.by_ref().count() as u32;
      s.within = cell.filter(|_| ask.is_none()).and_then(|c| r.asks.iter().filter(|a| a.answer != Answer::Made && over(a, c)).map(|a| a.level as u32).min());
    }
    s
  });
  if id == NONE {
    // (outside the root's square, or in a part of it no node was made for)
    d.why = Some(format!("the quadtree has no node of {} cells a side there: nothing has lived there", side_words(level)));
    return d;
  }
  match o.tile(level, id).poll().flatten() {
    Some(Tile::Node { children, population, .. }) => {
      let e = o.memo_lookup(level, children).poll().flatten();
      (d.key, d.population) = (Some(children), population);
      d.result = e.and_then(|e| e.result);
    }
    Some(Tile::Cells { cells, .. }) => d.population = cells.iter().filter(|&&c| c != 0).count() as u128,
    None => {
      d.why = Some(format!("node {} of {} cells a side is no more: the memo was cleared of what the universe does not hold", group(id as u64), side_words(level)));
      return d;
    }
  }
  d.empty = d.population == 0;
  // (a node's result is a quarter of its side of generations on, or the whole step where that is shorter)
  d.gens = 1 << (level.saturating_sub(2)).min(seen.rec.as_ref().map_or(0, |r| r.step));
  let per = level.saturating_sub(NODE_CELLS);
  let square = |level: u32, id: u32| if per == 0 { Square::Cells(cells_of(&o, level, id)) } else { Square::Live(1 << per, live_of(&o, level, id, per)) };
  d.now = square(level, id);
  if let Some(r) = d.result {
    d.after = square(level - 1, r);
  }
  d.places = places(&o, view, level, id);
  if let (Some((x, y)), Some(own)) = (place, d.key) {
    let half = 1i64 << (level - 1);
    d.around = match (ask, rec) {
      // (the windows asked for beside it at the same moment lie half a side apart: their quarters are these)
      (Some(ask), Some(r)) => {
        let mut v = vec![NONE; 16];
        let mut put = |i: i64, j: i64, key: [u32; 4]| {
          for (k, id) in key.into_iter().enumerate() {
            v[((j + k as i64 / 2) * 4 + i + k as i64 % 2) as usize] = id;
          }
        };
        for a in r.asks.iter().filter(|a| a.level == ask.level && a.t == ask.t) {
          let (dx, dy) = (a.x.saturating_sub(x), a.y.saturating_sub(y));
          if dx.abs() <= half && dy.abs() <= half && dx % half == 0 && dy % half == 0 {
            if let Some(Tile::Node { children, .. }) = o.tile(level, a.id).poll().flatten() {
              put(dx / half + 1, dy / half + 1, children);
            }
          }
        }
        put(1, 1, own);
        v
      }
      _ => o.ids(Rect::new(x.saturating_sub(half), y.saturating_sub(half), 4 * half as u64, 4 * half as u64), level - 1).poll().unwrap_or_default(),
    };
  }
  d
}

/// Where the tiles in view of a node's level that have its ID lie.
fn places(o: &Observer, view: &View, level: u32, id: u32) -> Places {
  let rect = view.rect();
  let (tx, ty, nx, ny) = rect.tiles(level);
  if nx.saturating_mul(ny) > LOOK_MOST {
    return Places::default();
  }
  let ids = o.ids(rect, level).poll().unwrap_or_default();
  let mut p = Places { n: Some(0), at: Vec::new() };
  for (i, _) in ids.iter().enumerate().filter(|(_, &v)| v == id) {
    p.n = p.n.map(|n| n + 1);
    if p.at.len() < PLACES_MOST {
      p.at.push(((tx + (i % nx) as i64) << level, (ty + (i / nx) as i64) << level));
    }
  }
  p
}

/// The live cells in every square of `2^per` cells a side of a node, row by row, read through its quarters.
fn live_of(o: &Observer, level: u32, id: u32, per: u32) -> Vec<u64> {
  let side = 1usize << (level - per);
  let mut out = vec![0; side * side];
  // (equal content is one node: what was read of one is what every other of it has)
  let mut seen: HashMap<u32, u64, BuildHasherDefault<Short>> = HashMap::default();
  put_live(o, (level, id), (0, 0), side, per, &mut seen, &mut out);
  out
}

fn put_live(o: &Observer, (level, id): (u32, u32), (x, y): (usize, usize), row: usize, per: u32, seen: &mut HashMap<u32, u64, BuildHasherDefault<Short>>, out: &mut [u64]) {
  let tile = || o.tile(level, id).poll().flatten();
  if level == per {
    out[y * row + x] = *seen.entry(id).or_insert_with(|| match tile() {
      Some(Tile::Node { population, .. }) => population.min(u64::MAX as u128) as u64,
      Some(Tile::Cells { cells, .. }) => cells.iter().filter(|&&c| c != 0).count() as u64,
      None => 0,
    });
    return;
  }
  if let Some(Tile::Node { children, population, .. }) = tile() {
    if population > 0 {
      let h = 1usize << (level - per - 1);
      for (c, (dx, dy)) in children.into_iter().zip([(0, 0), (h, 0), (0, h), (h, h)]) {
        put_live(o, (level - 1, c), (x + dx, y + dy), row, per, seen, out);
      }
    }
  }
}

/// The reclaims the memo had: an ID is of the nodes as they were numbered since the last.
fn epoch_of(u: &ghl::Universe, level: u32) -> u64 {
  u.memo_part(level, 0..1, Duration::ZERO).map_or(0, |p| p.epoch)
}

/// The cells of a node, row by row, read through its quarters.
fn cells_of(o: &Observer, level: u32, id: u32) -> Vec<u8> {
  let side = 1usize << level;
  let mut out = vec![0; side * side];
  put(o, level, id, (0, 0), side, &mut out);
  out
}

fn put(o: &Observer, level: u32, id: u32, (x, y): (usize, usize), row: usize, out: &mut [u8]) {
  match o.tile(level, id).poll().flatten() {
    Some(Tile::Cells { side, cells }) => {
      for (j, c) in cells.chunks_exact(side as usize).enumerate() {
        out[(y + j) * row + x..][..side as usize].copy_from_slice(c);
      }
    }
    Some(Tile::Node { children, .. }) if level > 0 => {
      let h = 1usize << (level - 1);
      for (c, (dx, dy)) in children.into_iter().zip([(0, 0), (h, 0), (0, h), (h, h)]) {
        put(o, level - 1, c, (x + dx, y + dy), row, out);
      }
    }
    _ => {}
  }
}

/// A node along the steps recorded since it was looked at.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NodeLog {
  /// the level and the cell, or the ID, it is of
  of: Option<(u32, Option<(i64, i64)>, u32)>,
  pub steps: Vec<NodeWas>,
}

/// The node at a place as a step recorded had it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodeWas {
  pub step: NodeStep,
  pub level: u32,
  pub id: u32,
  pub key: Option<[u32; 4]>,
  pub result: Option<u32>,
}

impl NodeLog {
  /// The node noted once a step; begun again where another place, level or node is looked at, or the run went
  /// back.
  pub fn note(&mut self, d: &NodeData) {
    // (a place's node changes along the run; one looked at by its ID is that one)
    let of = Some((d.level, d.cell, if d.cell.is_some() { 0 } else { d.id }));
    if self.of != of {
      *self = NodeLog { of, steps: Vec::new() };
    }
    let Some(step) = d.step.filter(|s| !s.rehearsed) else { return };
    if self.steps.last().is_some_and(|l| l.step.generation > step.generation) {
      self.steps.clear();
    }
    let was = NodeWas { step, level: d.level, id: d.id, key: d.key, result: d.result };
    match self.steps.last_mut() {
      Some(l) if l.step.generation == step.generation => *l = was,
      _ => self.steps.push(was),
    }
    if self.steps.len() > NODE_KEPT {
      self.steps.remove(0);
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn step(generation: u64, asked: u64, missed: u64) -> StepData {
    let l = ghl::inspect::StepLevel { level: 4, found: asked - missed, computed: missed, ..Default::default() };
    let mut rec = StepRecord::default();
    (rec.levels, rec.tile) = (vec![l], 3);
    StepData { generation, rec: Arc::new(rec), ..Default::default() }
  }

  #[test]
  fn the_log_keeps_every_count_as_it_takes_older_steps_together_and_begins_again_with_the_run() {
    let mut l = StepLog::default();
    for k in 1..=5000u64 {
      l.note(&step(8 * k, 10 + k % 7, k % 5));
    }
    assert!(l.steps.len() <= STEPS_KEPT, "{}", l.steps.len());
    let (a, n) = l.sum();
    assert_eq!((n, a.asked, a.missed), (5000, (1..=5000).map(|k| 10 + k % 7).sum(), (1..=5000).map(|k| k % 5).sum()));
    assert!(l.steps.windows(2).all(|w| w[0].generation < w[1].generation && w[0].steps >= w[1].steps), "the oldest the most taken together");
    assert_eq!(l.steps.last().unwrap().steps, 1);
    // the same step again, one not taken, none: nothing new
    let was = l.clone();
    l.note(&step(40_000, 3, 1));
    l.note(&StepData { rehearsed: true, ..step(40_008, 3, 1) });
    l.note(&StepData { why: Some("no".into()), ..step(40_008, 3, 1) });
    assert_eq!(l, was);
    // the run back at its start
    l.note(&step(8, 3, 1));
    assert_eq!((l.steps.len(), l.sum().0.asked), (1, 3));
  }

  #[test]
  fn a_point_says_how_far_the_farthest_lies_how_many_are_taken_and_whether_one_is_new() {
    assert_eq!((off_home(0), load_of(0)), (None, 0.0));
    for (taken, per, far, fresh) in [(1, 1, 0, false), (1, 1, 2, true), (3, 4, 9, false), (1, 64, 1, true), (64, 64, 3, false)] {
      let p = point(taken, per, far, fresh);
      assert_eq!((off_home(p), p & FRESH != 0), (Some(far.min(3) as u8), fresh));
      assert!((load_of(p) - taken as f32 / per as f32).abs() <= 1.0 / 15.0 && load_of(p) > 0.0, "{taken} of {per}: {}", load_of(p));
    }
  }

  #[test]
  fn a_side_is_written_in_full_up_to_millions_of_cells() {
    assert_eq!([3, 4, 10, 20, 40].map(side_words), ["8", "16", "1,024", "1,048,576", "2⁴⁰"].map(String::from));
  }
}
