//! What the instruments read as rows (ui/spec.html, Probe and instruments): a name and a value each, of the engines at work, of what is under the
//! cursor, and of the pattern and its run; and the last minute of the figures that go up and down by themselves, for the charts under them.

use std::collections::VecDeque;

use super::{
  probe::{bytes, FrameStats},
  scene::{ReadingScene, RowsScene},
  values, *,
};

/// Whose readings: the panel that has them as rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Whose {
  /// Engines, from its second step
  Engines,
  /// Under the cursor, at its largest
  Cursor,
  /// the readout, at its largest
  Run,
}

impl Whose {
  pub const ALL: [Whose; 3] = [Whose::Engines, Whose::Cursor, Whose::Run];

  /// The panel they are in, and the step from which it has them.
  pub fn panel(self) -> (PanelId, usize) {
    match self {
      Whose::Engines => (PanelId::Engines, 1),
      Whose::Cursor => (PanelId::Probe, 2),
      Whose::Run => (PanelId::Readout, 2),
    }
  }

  /// The rank of the frames shown a second among them: they follow from the frames presented, and are never themselves a reason to draw one
  /// ([`super::scene::Slot::of_frames`]).
  pub fn frames(self) -> Option<u8> {
    matches!(self, Whose::Engines | Whose::Run).then_some(FRAMES_SHOWN)
  }
}

/// A reading: what it is of, its name, its value with its unit; the lower its rank the sooner it is asked after, and no two of a panel have one rank.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
  pub group: &'static str,
  pub name: &'static str,
  pub value: String,
  pub rank: u8,
}

/// The rank of the frames shown a second, where a panel has them.
const FRAMES_SHOWN: u8 = 2;

/// What a minute is kept of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Minute {
  /// the generations a second, from none, each in the colour of the engine that held the state
  Speed,
  /// the frames shown a second, from none
  Frames,
  /// the live cells, from the fewest there were
  Population,
}

/// How many samples are kept: eight minutes and a half, as many as a chart has room for in a panel twice as wide as the display the program is
/// drawn for.
pub const KEPT: usize = 2048;
/// Seconds between two of them.
pub const EVERY: f64 = 0.25;
/// From one of a chart's marks to the next.
pub const PITCH: f32 = 2.5;

/// Before a chart's marks, the room of what stands at its head and at its foot, `letters` long at the most.
pub fn label(letters: usize) -> f32 {
  (letters as f32 * 5.2 + 8.0).max(50.0)
}

/// What a plate has at the two sides of its room (`.k-panel`: 20 and 16).
const PADDED: f32 = 36.0;

/// How many marks a chart `w` wide has room for, whose figures are `letters` long.
pub fn marks_in(w: f32, letters: usize) -> usize {
  ((w - label(letters)) / PITCH).max(0.0) as usize
}

/// What there was at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
  pub rate: f64,
  pub shown: f64,
  pub population: u128,
  pub holder: ghl::EngineKind,
}

/// A minute as it is drawn: how far up each sample stands between the figure at the chart's foot and the one at its head, and its colour where it
/// has one of its own, the newest last.
#[derive(Clone, Debug, PartialEq)]
pub struct MinuteDraw {
  pub of: Minute,
  pub marks: Vec<(f32, Option<[u8; 3]>)>,
  pub head: String,
  pub foot: String,
}

/// What the marks of a chart stand between: the most there was, over none or, of a population, over the fewest there were; and the two in words.
struct Ends {
  top: f64,
  fewest: u128,
  head: String,
  foot: String,
}

impl Ends {
  fn of(of: Minute, kept: impl Iterator<Item = Sample>) -> Ends {
    // (a population is a count, exact however large: how far it is over the fewest there were, and not itself, is made a share)
    let (mut top, mut fewest, mut most) = (0.0f64, u128::MAX, 0);
    for s in kept {
      match of {
        Minute::Speed => top = top.max(s.rate),
        Minute::Frames => top = top.max(s.shown),
        Minute::Population => (fewest, most) = (fewest.min(s.population), most.max(s.population)),
      }
    }
    let fewest = fewest.min(most);
    match of {
      Minute::Speed => Ends { top, fewest, head: values::rate(top), foot: "0".into() },
      Minute::Frames => Ends { top, fewest, head: format!("{top:.0}"), foot: "0".into() },
      Minute::Population => Ends { top: (most - fewest) as f64, fewest, head: values::group(most), foot: values::group(fewest) },
    }
  }
}

impl MinuteDraw {
  /// How long its figures are, in fours: of the ends of all there are `kept`, so that it is one length for a while.
  fn letters(of: Minute, kept: &VecDeque<Sample>) -> usize {
    let all = Ends::of(of, kept.iter().copied());
    all.head.chars().count().max(all.foot.chars().count()).next_multiple_of(4)
  }

  /// The last `n` samples of those `kept`.
  fn new(of: Minute, kept: &VecDeque<Sample>, n: usize) -> MinuteDraw {
    let last = || kept.iter().copied().skip(kept.len().saturating_sub(n));
    let Ends { top, fewest, head, foot } = Ends::of(of, last());
    let value = |s: &Sample| match of {
      Minute::Speed => s.rate,
      Minute::Frames => s.shown,
      Minute::Population => (s.population - fewest) as f64,
    };
    let colour = |s: &Sample| (of == Minute::Speed).then(|| scene::engine_colour(s.holder));
    // (a population that never changed stands in the middle)
    let share = |v: f64| {
      if top > 0.0 {
        (v / top) as f32
      } else if of == Minute::Population {
        0.5
      } else {
        0.0
      }
    };
    MinuteDraw { of, marks: last().map(|s| (share(value(&s)), colour(&s))).collect(), head, foot }
  }
}

/// Rows being written: the group they are of, then a reading each.
struct Rows {
  group: &'static str,
  v: Vec<Reading>,
}

impl Rows {
  fn of(group: &'static str) -> Rows {
    Rows { group, v: Vec::new() }
  }
  fn group(&mut self, group: &'static str) {
    self.group = group;
  }
  fn put(&mut self, rank: u8, name: &'static str, value: impl Into<String>) {
    self.v.push(Reading { group: self.group, name, value: value.into(), rank });
  }
}

impl App {
  /// The readings of `whose` panel from a status, a generation and the frame strip's numbers the caller has already: the renderer's slots at every
  /// frame drawn.
  pub fn readings_of(&self, whose: Whose, st: &Status, generation: u64, fs: &FrameStats) -> Vec<Reading> {
    match whose {
      Whose::Engines => self.engine_readings(st, generation, fs),
      Whose::Cursor => self.cursor_readings(st),
      Whose::Run => self.run_readings(st, fs),
    }
  }

  /// The same as they are now.
  pub fn readings(&self, whose: Whose) -> Vec<Reading> {
    self.readings_of(whose, &self.session.status(), self.session.frame().generation, &self.frame_stats())
  }

  /// The run's instruments: each reading with its unit, from the session's status at the frame's generation (`probe.hud`).
  fn engine_readings(&self, st: &Status, generation: u64, fs: &FrameStats) -> Vec<Reading> {
    let cells = self.bbox.and_then(|b| b.0).map_or(0.0, |b| b.w as f64 * b.h as f64);
    let mut r = Rows::of("speed");
    r.put(1, "Generations a second", values::rate(st.rate));
    r.put(4, "Cell-updates a second", values::rate(st.rate * cells));
    r.put(3, "The last stride", format!("{} {} in {:.2} ms", values::group(st.stride.0), if st.stride.0 == 1 { "gen" } else { "gens" }, st.stride.1.as_secs_f64() * 1e3));
    r.put(FRAMES_SHOWN, "Frames a second", format!("{:.0}", fs.shown_rate));
    // (the session goes on saying what it last had while it does not run)
    r.put(15, "Frames published", format!("{:.0}", if st.running { st.frame_rate } else { 0.0 }));
    r.put(5, "At generation", values::group(generation));
    r.group("engines");
    r.put(0, "Holds the state", st.holder.name());
    if let Some(e) = st.engine.filter(|e| *e != st.holder) {
      r.put(6, "Ran the last stride", e.name());
    }
    r.put(7, "Races held", values::group(st.races.held));
    r.put(8, "Won by another", values::group(st.races.changed));
    r.put(9, "Brought back from the GPU", values::group(st.races.from_gpu));
    let pause = self.settings.probe.race_pause_ms.map_or(String::new(), |ms| format!(", of {ms:.0} ms at the most"));
    r.put(10, "Not held for their pause", format!("{}{pause}", values::group(st.races.not_held)));
    r.put(11, "Strides cut short", values::group(st.interrupts));
    let gpu = match &st.gpu {
      ghl::live::GpuState::None => "not used".into(),
      ghl::live::GpuState::Compiling => "their kernels being compiled".into(),
      ghl::live::GpuState::Ready { seconds } => format!("ready in {seconds:.2} s"),
      ghl::live::GpuState::Failed(why) => format!("not used: {why}"),
    };
    r.put(12, "The GPU's engines", gpu);
    if let Some(m) = &self.probe.memory {
      r.group("memory");
      r.put(13, "The recursion's memo", bytes(m.host));
      r.put(14, "Its limit", bytes(m.host_limit));
      r.put(16, "Its nodes", values::group(m.nodes));
      r.put(17, "Its tiles", values::group(m.tiles));
      r.put(18, "Reclaims", values::group(m.reclaims));
      r.put(19, "Plain cells", bytes(m.cells));
      r.put(20, "The GPU's grids", bytes(m.grids));
      r.put(21, "The GPU's tables", bytes(m.tables));
      r.put(22, "The GPU's tile store", bytes(m.tile_store));
      r.put(23, "The GPU's atlas", bytes(m.atlas));
    }
    if let Some(k) = &self.probe.kernels {
      r.group("the GPU's kernels");
      r.put(24, "Where they came from", if k.loaded > 0 { format!("loaded, {}", bytes(k.loaded)) } else { "compiled".to_string() });
      r.put(25, "Pipelines", format!("{} in {:.2} s", k.pipelines, k.seconds));
      r.put(26, "Kept in", k.path.to_string());
    }
    r.v
  }

  /// What is under the cursor beside its place and its state, which have readouts of their own: the cell, its tile, its node (`probe.cell`,
  /// `probe.tile`, `probe.node`), a tile's strips while plain cells hold the state and a node while the quadtree does; none while the cursor is over
  /// no cell.
  fn cursor_readings(&self, st: &Status) -> Vec<Reading> {
    let mut r = Rows::of("cell");
    let Some((_, s)) = self.under_cursor else { return r.v };
    if let Some(n) = self.state_name(s) {
      r.put(0, "Its state", n);
    }
    let c = super::palette_of(&self.doc.rule)[s as usize];
    r.put(8, "Its colour", format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]));
    r.put(5, "Held by", st.holder.name());
    let Some(t) = &self.probe.tile else { return r.v };
    r.put(9, "At generation", values::group(t.generation));
    r.group("tile");
    r.put(3, "In tiles", format!("{}, {}", t.x.div_euclid(64), t.y.div_euclid(64)));
    let far = |n: i64| values::near_power(n as i128, '-').unwrap_or_else(|| values::group_signed(n));
    r.put(10, "From cell", format!("{}, {}", far(t.x), far(t.y)));
    r.put(4, "Live cells", values::group(t.live));
    if t.held {
      r.put(1, "Strips stepped", t.stepped.map_or("none".to_string(), |s| format!("{s} of 16")));
      r.put(2, "Strips changed", t.changed.unwrap_or(0).to_string());
      r.put(11, "Next generation", if t.next { "stepped" } else { "asleep" });
    }
    if let Some(n) = &self.probe.node {
      r.group("node");
      r.put(6, "Its ID", values::group(n.id as u64));
      r.put(12, "Cells a side", if n.level < 20 { values::group(1u64 << n.level) } else { format!("2^{}", n.level) });
      r.put(7, "Live cells in it", values::group(n.population));
      if let Some(m) = n.memoized {
        r.put(13, "Its result", if m { "memoized" } else { "not memoized" });
      }
      if !n.children.contains(&ghl::NONE) {
        r.put(14, "Its children", n.children.map(|c| c.to_string()).join(" "));
      }
    }
    r.v
  }

  /// The pattern and the run so far, for the readout at its largest.
  fn run_readings(&self, st: &Status, fs: &FrameStats) -> Vec<Reading> {
    let d = &self.doc;
    let mut r = Rows::of("pattern");
    r.put(0, "File", d.name.clone());
    r.put(5, "Size", format!("{} × {} cells", values::group(d.size.0), values::group(d.size.1)));
    r.put(4, "Rule", format!("{}, {} states", d.rule.name(), d.rule.states()));
    if self.settings.readout.population {
      r.put(3, "Population", values::group(st.population));
    }
    r.put(9, "Scale", self.scale_words());
    if let Some(((w, h), seed)) = d.soup {
      r.put(12, "Soup", if w == h { format!("{w} a side, seed {seed}") } else { format!("{w} × {h}, seed {seed}") });
    }
    r.group("run");
    r.put(1, "Generations a second", values::rate(st.rate));
    // (below one a second, as the wait between two)
    let asked = match self.asked {
      Asked::PerSecond(e) => values::every(e).unwrap_or_else(|| values::per_second(e)),
      Asked::Max => "max".into(),
      Asked::Stride(k) => format!("2^{k} a frame"),
    };
    r.put(6, "Asked", asked);
    r.put(FRAMES_SHOWN, "Frames a second", format!("{:.0}", fs.shown_rate));
    r.put(7, "Holds the state", st.holder.name());
    r.put(8, "Played", format!("{:.1} s", self.played));
    r.put(10, "CPU", self.forms[0].clone());
    r.put(11, "GPU", self.forms[1].clone());
    r.v
  }

  /// The panels on view that have rows at the step they have.
  pub(super) fn with_rows(&self) -> impl Iterator<Item = Whose> + '_ {
    Whose::ALL.into_iter().filter(|w| {
      let (id, step) = w.panel();
      self.on_view(id).is_some_and(|b| b.step >= step)
    })
  }

  /// The rows on view and the charts under them, without their figures: which there are, and about how long each figure is, in fours, so that a digit
  /// more or less is no other row; and as long as it has been with this pattern, so that one that goes up and down moves no row under it. That of the
  /// frames shown is never one for having been drawn.
  pub fn rows(&self, st: &Status) -> Vec<RowsScene> {
    let was = |w: Whose, rank: u8| self.rows_were.iter().filter(|x| x.whose == w).flat_map(|x| &x.rows).find(|r| r.rank == rank).map_or(0, |r| r.room);
    let row = |w: Whose, r: Reading| {
      let letters = if w.frames() == Some(r.rank) { 4 } else { r.value.chars().count() };
      ReadingScene { group: r.group, name: r.name, rank: r.rank, room: letters.next_multiple_of(4).max(was(w, r.rank)) }
    };
    // (the frames' numbers as they were worked out last: sixty times a second for all who show them)
    let fs = self.probe.stats.map_or_else(|| self.frame_stats(), |s| s.1);
    let of = |w: Whose| self.readings_of(w, st, self.session.frame().generation, &fs).into_iter().map(|r| row(w, r)).collect();
    let charts = |w: Whose| App::minutes_of(w).iter().map(|&m| (m, MinuteDraw::letters(m, &self.probe.minute))).collect();
    self.with_rows().map(|whose| RowsScene { whose, rows: of(whose), charts: charts(whose) }).collect()
  }

  /// Another moment of the last minutes, four times a second; but not of a universe that stands: its charts end at none, and go on from there.
  pub(super) fn note_minute(&mut self, st: &Status, now: f64) {
    // (a session that has drawn no frame yet has counted nothing either)
    if now - self.probe.sampled_at < EVERY || self.stood() || st.frames == 0 {
      return;
    }
    self.probe.sampled_at = now;
    let shown = self.probe.log.shown_rate(now);
    self.probe.minute.push_back(Sample { rate: st.rate, shown, population: st.population, holder: st.holder });
    if self.probe.minute.len() > KEPT {
      self.probe.minute.pop_front();
    }
  }

  /// The charts of the last minute that `whose` panel has under its rows.
  pub fn minutes_of(whose: Whose) -> &'static [Minute] {
    match whose {
      Whose::Engines => &[Minute::Speed, Minute::Frames],
      Whose::Cursor => &[],
      Whose::Run => &[Minute::Population],
    }
  }
  /// A chart as it is drawn now, in a panel `w` wide.
  pub fn minute_draw(&self, of: Minute, w: f32) -> MinuteDraw {
    MinuteDraw::new(of, &self.probe.minute, marks_in(w - PADDED, MinuteDraw::letters(of, &self.probe.minute)))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn minute(of: impl IntoIterator<Item = (f64, u128)>) -> VecDeque<Sample> {
    of.into_iter().map(|(rate, population)| Sample { rate, shown: rate / 100.0, population, holder: ghl::EngineKind::HostCells }).collect()
  }

  #[test]
  fn a_minute_stands_between_the_figures_at_its_foot_and_its_head() {
    let k = minute([(0.0, 940), (50_000.0, 1000), (100_000.0, 970)]);
    let up = |of| MinuteDraw::new(of, &k, 9).marks.iter().map(|m| m.0).collect::<Vec<_>>();
    assert_eq!(up(Minute::Speed), [0.0, 0.5, 1.0]);
    assert_eq!(up(Minute::Population), [0.0, 1.0, 0.5], "from the fewest there were");
    let d = MinuteDraw::new(Minute::Population, &k, 9);
    assert_eq!((d.foot.as_str(), d.head.as_str()), ("940", "1,000"));
    let d = MinuteDraw::new(Minute::Speed, &k, 9);
    assert_eq!((d.foot.as_str(), d.head.as_str()), ("0", "100,000"));
    let last = MinuteDraw::new(Minute::Population, &k, 2);
    assert_eq!((last.foot.as_str(), last.head.as_str(), last.marks.len()), ("970", "1,000", 2), "of those there is room for");
    assert!(d.marks.iter().all(|m| m.1.is_some()) && MinuteDraw::new(Minute::Frames, &k, 9).marks.iter().all(|m| m.1.is_none()), "the engine's colour is the speed's alone");
    // (their figures have room, however long: a population past what 64 bits count too)
    assert_eq!([MinuteDraw::letters(Minute::Speed, &k), MinuteDraw::letters(Minute::Population, &minute([(0.0, 1 << 70)]))], [8, 32]);
    assert!(label(8) == 50.0 && label(32) > 170.0 && marks_in(100.0, 32) == 0 && marks_in(424.0, 8) == 149);
    // none yet, and one that never changed
    assert_eq!(MinuteDraw::new(Minute::Speed, &VecDeque::new(), 9).marks, []);
    let flat = minute([(0.0, 7), (0.0, 7)]);
    assert_eq!(MinuteDraw::new(Minute::Population, &flat, 9).marks.iter().map(|m| m.0).collect::<Vec<_>>(), [0.5, 0.5]);
    assert_eq!(MinuteDraw::new(Minute::Speed, &flat, 9).marks.iter().map(|m| m.0).collect::<Vec<_>>(), [0.0, 0.0]);
  }
}
