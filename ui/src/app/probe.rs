//! The probe and the run's instruments (ui/spec.html, Probe and instruments): the cell, the tile
//! and the node under the cursor; the run's numbers; every frame's time and why a late one was
//! late; the engines' memory and kernels. Each reading names its generation, and each can be copied
//! as text with its unit.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use super::*;

/// How long the log keeps a frame, in seconds: the longest a person may have its numbers of.
const KEPT: f64 = STRIP_MOST as f64;
const STRIP_MOST: f32 = 60.0;
/// The seconds the frame strip's numbers can be of.
pub const STRIP_SECS: (f32, f32) = (2.0, STRIP_MOST);
/// How often the probe's reads are asked of the session at the most, in seconds: the tile and the
/// node under the cursor, the engines' memory.
pub const PROBE_EVERY: f64 = 0.25;
const _: () = assert!(PROBE_EVERY < super::rest::ATTENTION);

/// The probe's and the instruments' settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProbeSettings {
  /// the seconds the frame strip's numbers are taken over
  pub strip_secs: f32,
  /// the longest a race the session starts may hold a frame, ms; `None`: the session's own (a frame's
  /// time, 8 ms at the least and 50 at the most)
  pub race_pause_ms: Option<f32>,
  /// the kinds of the engines' records the log leaves out, by name
  pub log_hidden: Vec<String>,
}

impl Default for ProbeSettings {
  fn default() -> Self {
    ProbeSettings { strip_secs: 10.0, race_pause_ms: None, log_hidden: Vec::new() }
  }
}

/// The race pauses offered, ms (`probe.pause`); first, the session's own.
pub const PAUSES: [Option<f32>; 7] = [None, Some(2.0), Some(4.0), Some(8.0), Some(16.0), Some(33.0), Some(50.0)];

/// The lines the log keeps.
pub const LOG_LINES: usize = 2000;
/// The generations of the shortest stride that a race of the engines is held in.
pub const RACED: u64 = 64;

/// The kinds of the engines' records, as the log names them.
pub const KINDS: [ghl::TraceKind; 9] = [
  ghl::TraceKind::Stride,
  ghl::TraceKind::Race,
  ghl::TraceKind::Trial,
  ghl::TraceKind::Flight,
  ghl::TraceKind::Reclaim,
  ghl::TraceKind::Gpu,
  ghl::TraceKind::Slow,
  ghl::TraceKind::LateFrame,
  ghl::TraceKind::Warning,
];

/// When a record was made, in nine signs at the most, which is what its column has room for: a run of hours has fewer decimals.
fn since(s: f64) -> String {
  let decimals = match s {
    s if s < 999.9995 => 3,
    s if s < 9_999.995 => 2,
    s if s < 99_999.95 => 1,
    _ => 0,
  };
  format!("{s:.decimals$} s")
}

pub fn kind_name(k: ghl::TraceKind) -> &'static str {
  match k {
    ghl::TraceKind::Stride => "strides",
    ghl::TraceKind::Race => "races",
    ghl::TraceKind::Trial => "trials",
    ghl::TraceKind::Flight => "the recursion's flight",
    ghl::TraceKind::Reclaim => "reclaims",
    ghl::TraceKind::Gpu => "the GPU",
    ghl::TraceKind::Slow => "slow work",
    ghl::TraceKind::LateFrame => "late frames",
    ghl::TraceKind::Warning => "warnings",
  }
}

/// A record of the log, as a line: its time, its kind, its thread, what it says.
pub fn log_line(r: &ghl::TraceRecord) -> String {
  let took = r.took.map_or(String::new(), |t| format!(" ({:.2} ms)", t.as_secs_f64() * 1e3));
  format!("{:>9.3} s  {:<14} {:<12} {}{took}", r.at.as_secs_f64(), kind_name(r.kind), r.thread, r.text)
}

/// What held a late frame (ui/spec.html, Probe and instruments: why a frame was late).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cause {
  /// the state copied to a second engine so that the two could race
  Copy,
  /// the state moved from one engine's structure to another's after a race was won
  Conversion,
  /// the recursion reclaimed its memo, or went over its nodes for a new step
  Recursion,
  /// the GPU's grid made larger
  Grid,
  /// none of those: the engine's own steps took longer than the frame
  Steps,
  /// the interface's own drawing took more than its share of the frame, or the frames' thread
  /// waited for the window's thread to let go of the app
  Interface,
  /// the display: the swapchain gave its next image late, or took long to take one (the
  /// compositor and the driver)
  Display,
  /// none of the above: the frames' thread was not running (the machine's other work)
  System,
}

impl Cause {
  pub fn words(self) -> &'static str {
    match self {
      Cause::Copy => "a race's copy",
      Cause::Conversion => "a conversion between engines",
      Cause::Recursion => "the recursion's own work",
      Cause::Grid => "the GPU's grid made larger",
      Cause::Steps => "the engine's own steps",
      Cause::Interface => "the interface's drawing",
      Cause::Display => "the display's wait",
      Cause::System => "the machine's other work",
    }
  }
  /// The cause's colour in the strip, sRGB: the engine it belongs to, the warning for the
  /// interface's own.
  /// The cause of a part of a stride's work, as the engine names it (`eng-gap-cause`).
  pub fn of_part(p: ghl::Part) -> Cause {
    match p {
      ghl::Part::Copy => Cause::Copy,
      ghl::Part::Conversion => Cause::Conversion,
      ghl::Part::Reclaim | ghl::Part::StepChange => Cause::Recursion,
      ghl::Part::GridGrowth => Cause::Grid,
    }
  }
  pub fn colour(self) -> [u8; 3] {
    match self {
      Cause::Copy | Cause::Conversion => [0xE6, 0x9F, 0x00],
      Cause::Recursion => [0xCC, 0x79, 0xA7],
      Cause::Grid => [0xD5, 0x5E, 0x00],
      Cause::Steps => [0x8F, 0xA9, 0xC9],
      Cause::Interface => [0xFF, 0x4D, 0x6A],
      Cause::Display => [0xC8, 0xC8, 0xC8],
      Cause::System => [0x7A, 0x7A, 0x7A],
    }
  }
}

/// A frame presented, as the platform reports it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Presented {
  /// the app's time it was presented at (seconds)
  pub at: f64,
  /// its lateness: from the later of the frame before and the moment there was something new to
  /// draw (ms)
  pub late_ms: f32,
  /// the frames' thread's own work in it (ms)
  pub work_ms: f32,
  /// its waits for the app's lock outside that work, while the window's thread held it (ms)
  pub held_ms: f32,
  /// its waits for the display: the swapchain's next image, and the present (ms)
  pub display_ms: f32,
  /// the generation it showed
  pub generation: u64,
  /// what held it, where it was late, and that part's time (ms)
  pub cause: Option<(Cause, f32)>,
}

/// The frames of the last minute.
#[derive(Clone, Debug, Default)]
pub struct FrameLog {
  pub frames: VecDeque<Presented>,
  /// late frames since the log began, and those of each cause
  pub late_total: u64,
  pub causes: Vec<(Cause, u64)>,
}

/// The frame strip's numbers over its seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameStats {
  pub frames: usize,
  pub late: usize,
  pub median: f32,
  pub p99: f32,
  pub worst: f32,
  /// frames presented a second, over the last second
  pub shown_rate: f64,
}

impl FrameLog {
  pub fn push(&mut self, p: Presented) {
    while self.frames.front().is_some_and(|f| p.at - f.at > KEPT) {
      self.frames.pop_front();
    }
    self.frames.push_back(p);
  }
  /// How many frames were late since the log began, and what they waited for.
  pub fn late_words(&self) -> String {
    if self.late_total == 0 {
      return "none late".into();
    }
    let causes: Vec<String> = self.causes.iter().map(|(c, n)| format!("{} {}", values::group(*n), c.words())).collect();
    format!("{} late{}", values::group(self.late_total), if causes.is_empty() { String::new() } else { format!(": {}", causes.join(", ")) })
  }
  /// The room those words have, in letters: little while no frame was late; then some, and more by twenty, so that what stands about them seldom
  /// moves.
  pub fn late_room(&self) -> usize {
    let long = self.late_words().chars().count();
    if self.late_total == 0 { long } else { long.next_multiple_of(20).max(100) }
  }
  /// The frames of the last `secs` before `now`, and their numbers; `late` beyond `late_ms`.
  pub fn stats(&self, now: f64, secs: f64, late_ms: f32) -> FrameStats {
    let mut v: Vec<f32> = self.frames.iter().rev().take_while(|p| now - p.at <= secs).map(|p| p.late_ms).collect();
    let shown_rate = self.shown_rate(now);
    if v.is_empty() {
      return FrameStats { shown_rate, ..Default::default() };
    }
    let late = v.iter().filter(|&&g| g > late_ms).count();
    // (the two ranks picked, not the whole sorted: thousands of frames at every frame drawn)
    let n = v.len();
    let rank = |q: f32| ((n - 1) as f32 * q).round() as usize;
    let (r50, r99) = (rank(0.5), rank(0.99));
    let worst = v.iter().copied().max_by(f32::total_cmp).unwrap_or(0.0);
    let p99 = *v.select_nth_unstable_by(r99, f32::total_cmp).1;
    // (those under the 99th's rank are no larger than it: the median is among them)
    let median = if r50 < r99 { *v[..r99].select_nth_unstable_by(r50, f32::total_cmp).1 } else { p99 };
    FrameStats { frames: n, late, median, p99, worst, shown_rate }
  }
  /// The frames a second presented in the second before `now`, by the time from the first of them to the last: at a moment between two
  /// of them a count is one short. It falls once the next is overdue. (Alone it costs nothing: the ranks of [`FrameLog::stats`] are of
  /// thousands of frames.)
  pub fn shown_rate(&self, now: f64) -> f64 {
    let mut at = self.frames.iter().rev().map(|p| p.at).take_while(|t| now - t <= 1.0);
    let Some(last) = at.next() else { return 0.0 };
    let (n, first) = at.fold((0u32, last), |(n, _), t| (n + 1, t));
    let secs = last - first;
    if n == 0 || secs <= 0.0 { 1.0 } else { n as f64 / secs.max(now - first - secs / n as f64) }
  }
}

/// The cell under the cursor.
#[derive(Clone, Debug, PartialEq)]
pub struct CellReading {
  pub x: i64,
  pub y: i64,
  pub state: u8,
  pub generation: u64,
}

/// The tile of plain cells under the cursor (64 × 64 cells).
#[derive(Clone, Debug, PartialEq)]
pub struct TileReading {
  pub x: i64,
  pub y: i64,
  pub live: u64,
  /// stepped in the last generation: how many of its sixteen strips were, and how many of those
  /// came out changed; `None`: not stepped, or the tiles do not hold the state
  pub stepped: Option<u32>,
  pub changed: Option<u32>,
  /// on the next generation's list
  pub next: bool,
  /// whether the tiles hold the state
  pub held: bool,
  pub generation: u64,
}

/// The quadtree's node under the cursor.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeReading {
  pub level: u32,
  pub x: i64,
  pub y: i64,
  pub id: u32,
  pub population: u128,
  pub children: [u32; 4],
  /// its result for the step in use, memoized: `None` where the step's level is not its own
  pub memoized: Option<bool>,
  pub generation: u64,
}

/// What the engines hold in memory, as last read (`Universe::gauges`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MemoryReading {
  pub host: u64,
  pub host_limit: u64,
  pub cells: u64,
  pub grids: u64,
  pub tables: u64,
  pub tile_store: u64,
  pub atlas: u64,
  pub nodes: u64,
  pub tiles: u64,
  pub reclaims: u64,
  pub generation: u64,
}

/// Where the GPU's kernels came from, as the platform's device says (`GpuContext::kernel_cache`).
#[derive(Clone, Debug, PartialEq)]
pub struct Kernels {
  pub path: String,
  /// bytes loaded from the file when the device was made (0: none, or another driver's)
  pub loaded: u64,
  pub pipelines: u64,
  pub seconds: f64,
}

/// The probe's readings, and the reads in flight.
#[derive(Default)]
pub struct Probe {
  /// the engines' records, the newest last (`probe.log`), and when they were last taken
  pub log_records: VecDeque<ghl::TraceRecord>,
  pub log_taken: f64,
  pub recording: bool,
  pub log: FrameLog,
  pub tile: Option<TileReading>,
  pub node: Option<NodeReading>,
  /// the engine that held the state at the last read, where it was not the quadtree: the node
  /// was not read then (bringing the state into the quadtree for a look would end that engine's
  /// reign)
  pub node_held_by: Option<ghl::EngineKind>,
  pub memory: Option<MemoryReading>,
  pub kernels: Option<Kernels>,
  /// when the probe last asked, for which cell and at which generation
  pub asked: Option<Asked>,
  pub job: Option<crate::work::Job<Result<Read, ghl::live::Stopped>>>,
  /// what an overlay of the quadtree (the nodes, the hits) costs a frame while another engine
  /// holds the state, being measured before it is turned on, and who held the state then
  pub quadtree_cost: Option<(super::overlays::Ov, crate::work::Job<Cost>)>,
  /// the engines a run can be held on, as last read, and the read in flight (`probe.engine`)
  pub engines: Option<Engines>,
  pub engines_job: Option<crate::work::Job<Engines>>,
  /// a race was asked for, and what came of it is not said yet: the number of the universe's last one as the session took the wish (`probe.race`)
  pub race_asked: Option<Arc<std::sync::OnceLock<u64>>>,
  /// the last minute, a sample every quarter of a second, the oldest first, and when it was last sampled ([`super::readings`])
  pub minute: VecDeque<super::readings::Sample>,
  pub sampled_at: f64,
  /// the frame strip's numbers as the panels show them, and when they were worked out
  pub stats: Option<(f64, FrameStats)>,
}

/// The engines a run can be held on, each with why not where it cannot (`Session::engines`).
pub type Engines = Vec<(ghl::EngineKind, Result<(), String>)>;

/// The engines a run can be held on, by name, in the session's order.
pub const HOLDABLE: [ghl::EngineKind; 5] = [ghl::EngineKind::Host, ghl::EngineKind::HostCells, ghl::EngineKind::GpuPlain, ghl::EngineKind::GpuSharedTile, ghl::EngineKind::GpuMemo];

/// When the probe last asked: the app's time, the cell under the cursor, the generation.
pub type Asked = (f64, Option<(i64, i64)>, u64);
/// What a read of the probe brings back: the tile, the node, the engines' memory.
/// What an overlay of the quadtree costs a frame, in ms, and the engine that held the state; or
/// that the session's thread had stopped.
pub type Cost = Result<(f64, ghl::EngineKind), ghl::live::Stopped>;
pub type Read = (Option<TileReading>, NodeRead, MemoryReading);
/// The node under the cursor, or the engine that holds the state where the quadtree does not.
pub type NodeRead = Result<Option<NodeReading>, ghl::EngineKind>;

impl std::fmt::Debug for Probe {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Probe").field("tile", &self.tile).field("node", &self.node).field("memory", &self.memory).finish()
  }
}

/// Bytes, in the unit that reads best.
pub fn bytes(b: u64) -> String {
  const K: f64 = 1024.0;
  let b = b as f64;
  if b >= K * K * K {
    format!("{:.2} GB", b / (K * K * K))
  } else if b >= K * K {
    format!("{:.1} MB", b / (K * K))
  } else if b >= K {
    format!("{:.0} KB", b / K)
  } else {
    format!("{b:.0} B")
  }
}

impl App {
  /// The interval past which a frame is late: two of the display's.
  pub fn late_ms(&self) -> f32 {
    (self.frame_interval.as_secs_f64() * 2e3) as f32
  }

  /// A frame presented, from the platform: into the log, a late one counted with its cause. The
  /// interface's own cause is the frames' thread's work beyond its share (half the display's frame).
  pub fn presented(&mut self, mut p: Presented) {
    self.presents += 1;
    let late = self.late_ms();
    if p.late_ms > late {
      let room = self.probe.log.late_room();
      if p.cause.is_none() {
        p.cause = Some(Self::frames_own_cause(&p, (self.frame_interval.as_secs_f64() * 1e3) as f32));
      }
      self.probe.log.late_total += 1;
      if let Some((c, _)) = p.cause {
        match self.probe.log.causes.iter_mut().find(|x| x.0 == c) {
          Some(x) => x.1 += 1,
          None => self.probe.log.causes.push((c, 1)),
        }
      }
      self.chrome_dirty |= self.probe.log.late_room() != room;
    }
    self.probe.log.push(p);
  }

  /// What held a late frame that no long stride of the session's explains: the largest of the
  /// frames' thread's own work with its waits for the app (the interface), the display's wait past
  /// one interval (a wait up to one is the display's pacing, in every frame), and what is left of
  /// the lateness, the thread not running (the machine's other work); with that part's time.
  pub fn frames_own_cause(p: &Presented, interval_ms: f32) -> (Cause, f32) {
    let interface = p.work_ms + p.held_ms;
    let display = (p.display_ms - interval_ms).max(0.0);
    let system = (p.late_ms - p.work_ms - p.held_ms - p.display_ms).max(0.0);
    let mut c = (Cause::Interface, interface);
    if display > c.1 {
      c = (Cause::Display, display);
    }
    if system > c.1 {
      c = (Cause::System, system);
    }
    c
  }

  /// What held a late frame, from the session's long strides that ended in its gap
  /// (`Status::long_strides`, `eng-gap-cause`): the longest part of the longest of them, or the
  /// engine's own steps where a stride had no part of those kinds.
  pub fn cause_of(strides: &[&ghl::live::LongStride]) -> Option<(Cause, f32)> {
    let s = strides.iter().max_by_key(|s| s.wall)?;
    Some(match s.parts.first() {
      Some((p, d)) => (Cause::of_part(*p), d.as_secs_f32() * 1e3),
      None => (Cause::Steps, s.wall.as_secs_f32() * 1e3),
    })
  }

  /// The frame strip's numbers now.
  pub fn frame_stats(&self) -> FrameStats {
    self.probe.log.stats(self.now, self.settings.probe.strip_secs as f64, self.late_ms())
  }

  /// The same for the panels, worked out anew sixty times a second at the most: they are ranks of thousands of
  /// frames, which at every frame drawn took a tenth of the frame, and nobody reads them sooner.
  pub(super) fn poll_stats(&mut self, now: f64) {
    if self.probe.stats.is_none_or(|(at, _)| !(0.0..1.0 / 60.0).contains(&(now - at))) {
      self.probe.stats = Some((now, self.frame_stats()));
    }
  }

  /// The frame strip: a bar a frame of the last `n`, each its lateness in ms and its cause.
  pub fn frame_bars(&self, n: usize) -> Vec<(f32, Option<Cause>)> {
    let f = &self.probe.log.frames;
    f.iter().skip(f.len().saturating_sub(n)).map(|p| (p.late_ms, p.cause.map(|c| c.0))).collect()
  }

  /// The probe's reads asked of the session, a few times a second while a panel shows them: the
  /// tile and the node under the cursor, the engines' memory. A read that waits for the recursion
  /// to land, so that the run gives nothing up for it.
  pub(super) fn poll_probe(&mut self, now: f64) {
    if let Some(j) = &mut self.probe.job {
      match j.poll() {
        Some(Ok((tile, node, mem))) => {
          self.probe.tile = tile;
          (self.probe.node, self.probe.node_held_by) = match node {
            Ok(n) => (n, None),
            Err(e) => (None, Some(e)),
          };
          self.probe.memory = Some(mem);
          self.probe.job = None;
        }
        Some(Err(e)) => {
          self.probe.job = None;
          self.session_stopped(&e.0);
        }
        None => {}
      }
      return;
    }
    let shown = |id: PanelId| self.settings.board.panel(id).shown.shows(id);
    // (a session whose thread stopped answers nothing: the readings stay as they last were)
    if !(shown(PanelId::Probe) || shown(PanelId::Engines)) || self.stopped.is_some() {
      return;
    }
    let generation = self.session.frame().generation;
    // (the cell asked about is none while the probe's panel is closed: opened, it is asked at once)
    let probe = shown(PanelId::Probe);
    let cursor = if probe { self.cursor_cell() } else { None };
    let due = match self.probe.asked {
      None => true,
      Some((t, at, g)) => (at != cursor || g != generation) && now - t >= PROBE_EVERY,
    };
    if !due {
      return;
    }
    self.probe.asked = Some((now, cursor, generation));
    let s = self.session.clone();
    let level = self.settings.overlays.nodes_level;
    self.probe.job = Some(crate::work::Job::spawn(&self.visuals.wake, "the probe's readings", move |_| {
      s.try_read_when_home(move |u| {
        let g = u.generation();
        let gauges = u.gauges();
        let mem = MemoryReading {
          host: gauges.memory.host,
          host_limit: u.config().host_memory_limit,
          cells: gauges.cells_bytes,
          grids: gauges.memory.grids,
          tables: gauges.memory.tables,
          tile_store: gauges.memory.tile_store,
          atlas: gauges.memory.atlas,
          nodes: gauges.host_nodes,
          tiles: gauges.host_tiles,
          reclaims: gauges.reclaims,
          generation: g,
        };
        let (tile, node) = match (probe, cursor) {
          (true, Some((x, y))) => (Some(read_tile(u, x, y, g)), read_node(u, x, y, level, g)),
          _ => (None, Ok(None)),
        };
        (tile, node, mem)
      })
    }));
  }

  /// The probe's readings as lines, each with its unit; the generation it is of first.
  pub fn probe_lines(&self) -> Vec<(String, String)> {
    let mut v = Vec::new();
    match self.under_cursor {
      Some(((x, y), s)) => {
        let name = self.state_name(s);
        let c = self.colour_of(s);
        v.push(("Cell".into(), format!("({x}, {y}): state {s}{}, colour #{:02X}{:02X}{:02X}", name.map_or(String::new(), |n| format!(" ({n})")), c[0], c[1], c[2])));
      }
      None => v.push(("Cell".into(), "no cursor".into())),
    }
    match &self.probe.tile {
      Some(t) if t.held => v.push((
        "Tile".into(),
        format!(
          "64 × 64 at ({}, {}): {} live; {}{}",
          t.x,
          t.y,
          values::group(t.live),
          t.stepped.map_or("not stepped in the last generation".to_string(), |s| format!("{s} of 16 strips stepped, {} changed", t.changed.unwrap_or(0))),
          if t.next { "; on the next generation's list" } else { "" }
        ),
      )),
      Some(t) => v.push((
        "Tile".into(),
        format!("64 × 64 at ({}, {}): {} live; the tiles do not hold the state, {} does", t.x, t.y, values::group(t.live), self.session.status().holder.name()),
      )),
      None => {}
    }
    match &self.probe.node {
      Some(n) => v.push((
        "Node".into(),
        format!(
          "2^{} at ({}, {}): ID {}, {} live; children {} {} {} {}{}",
          n.level,
          n.x,
          n.y,
          n.id,
          values::group(n.population),
          n.children[0],
          n.children[1],
          n.children[2],
          n.children[3],
          match n.memoized {
            Some(true) => "; its result memoized",
            Some(false) => "; its result not memoized",
            None => "",
          }
        ),
      )),
      None if self.probe.tile.is_some() => v.push((
        "Node".into(),
        match self.probe.node_held_by {
          Some(e) => format!("not read: the quadtree does not hold the state, {} does", e.name()),
          None => "the quadtree has no node there now".into(),
        },
      )),
      None => {}
    }
    v
  }

  /// A state's name, where the rule's file names its states.
  pub fn state_name(&self, s: u8) -> Option<String> {
    self.doc.rule.state_names().and_then(|n| n.get(s as usize)).filter(|n| !n.is_empty()).cloned()
  }

  /// The reading to copy: a visual's mark, while one is read; else the probe's lines, the
  /// instruments' where the probe has no cursor, each with its unit; and the generation they are of.
  pub fn reading_text(&self) -> String {
    if let Some(r) = &self.marks.read {
      let g = self.shown_of(r.vis).0.and_then(|g| super::visuals::generation_of(r.vis, g));
      let of = g.map_or(String::new(), |g| format!("\nat generation {}", values::group(g)));
      return format!("{}: {}{of}", r.vis.name(), r.mark.reading.text());
    }
    let g = self.session.frame().generation;
    let lines = if self.under_cursor.is_some() { self.probe_lines() } else { self.readings(super::readings::Whose::Engines).into_iter().map(|r| (r.name.to_string(), r.value)).collect() };
    let mut t: Vec<String> = lines.into_iter().map(|(k, v)| format!("{k}: {v}")).collect();
    t.push(format!("at generation {}", values::group(g)));
    t.join("\n")
  }

  pub(super) fn probe_action(&mut self, a: &str) -> bool {
    match a {
      "probe.hud" => {
        self.toggle_panel(PanelId::Engines);
        true
      }
      "probe.frames" => {
        self.toggle_panel(PanelId::Frames);
        true
      }
      "probe.dial" => {
        self.toggle_panel(PanelId::Dial);
        true
      }
      "probe.log" => {
        self.toggle_panel(PanelId::Log);
        true
      }
      "probe.engine" => {
        // the engines read on a thread of their own (the session answers between two strides):
        // the palette lists them once they are in
        let s = self.session.clone();
        self.probe.engines_job = Some(crate::work::Job::spawn(&self.visuals.wake, "the engines a run can be held on", move |_| s.engines()));
        self.ask("probe.engine", palette::Ask::Engine);
        true
      }
      "probe.copy" => {
        self.copy = Some(self.reading_text());
        self.chrome_dirty = true;
        true
      }
      "probe.race" => {
        // (none comes where the universe stands for good, nor so near the end of the count that no stride is long enough)
        let left = self.left();
        let asked = if left == 0 { "Not raced".to_string() } else { format!("Not raced, which takes {RACED} generations") };
        let end = (left < RACED).then_some(Refusal::End { asked, left });
        if let Some(r) = end.or_else(|| self.at_edge().map(|at| Refusal::Edge { asked: "Not raced".into(), at })) {
          self.refuse(r);
          return false;
        }
        if let Err(why) = self.can("probe.race") {
          let next = match self.session.status().held {
            Some(_) => "Release it first: <probe.engine>, in the palette [keys.palette]",
            None => "Take another engine into the race: its breaker on the dial",
          };
          self.refuse(Refusal::Unavailable { asked: "Not raced".into(), why, next: next.into() });
          return false;
        }
        // asked of the session on a thread of its own: the window waits for no stride
        let (s, asked) = (self.session.clone(), Arc::new(std::sync::OnceLock::new()));
        self.probe.race_asked = Some(asked.clone());
        let _ = crate::work::Job::spawn(&self.visuals.wake, "a race asked for", move |_| {
          s.try_with(move |u| {
            let _ = asked.set(u.race_records(None).last().map_or(0, |r| r.seq));
            u.race_again();
          })
        });
        // (a run that fills the frames' time makes a stride long enough for it; one that keeps a pace has the strides of that)
        let words = if self.asked == super::Asked::Max || self.long.is_some() {
          "The next stride is a race of the engines.".to_string()
        } else {
          format!("The next stride of {RACED} generations or more is a race of the engines. At full speed [run.max] it comes at once.")
        };
        self.message = Some(Message::Note(About::Race, words));
        true
      }
      _ => false,
    }
  }

  /// Whether a race asked for would come. While the run is held on one engine, or one is alone in the race, the wish would wait for that to
  /// end, and a race come of it when nobody thinks of it any more.
  pub(super) fn can_race(&self) -> Result<(), String> {
    match self.session.status().held {
      Some(k) => Err(format!("the run is held on {}", k.name())),
      None if self.racers() < 2 => Err("one engine is alone in the race".into()),
      None => Ok(()),
    }
  }

  /// What came of the race that was asked for, once its record is here: said where its promise stood, and over no other message; after the
  /// work that has the row, as a run to a generation does.
  pub(super) fn say_the_race(&mut self) {
    let Some(before) = self.probe.race_asked.as_ref().and_then(|a| a.get().copied()) else { return };
    if self.long.is_some() || matches!(self.message, Some(Message::Work { .. })) {
      return;
    }
    let came = self.visuals.session.races.iter().rev().take_while(|r| r.rec.seq > before).filter(|r| r.asked_for()).last().map(|r| r.went());
    let Some(words) = came else { return };
    self.probe.race_asked = None;
    if matches!(self.message, None | Some(Message::Note(About::Race, _))) {
      self.message = Some(Message::Note(About::Race, words));
      self.chrome_dirty = true;
    }
  }

  /// The instruments' sections of the settings window.
  pub(super) fn instrument_page(&self, p: PanelId, st: &crate::settings::Settings) -> Vec<pages::Setting> {
    use pages::{Field, Setting};
    let ps = &st.probe;
    match p {
      PanelId::Frames => vec![
        Setting::new(
          "The seconds its numbers are of",
          "The median, the 99th percentile, the worst and the late frames are of this many seconds",
          Field::Number { value: ps.strip_secs, min: STRIP_SECS.0, max: STRIP_SECS.1, step: 1.0, unit: "s" },
        ),
        // (with a cap in force a frame's time is counted from when it was due)
        Setting::new(
          format!("A frame is late more than {:.1} ms after {}", self.late_ms(), if self.frame_time() > self.frame_interval { "it was due" } else { "the one before" }),
          "two of the display's intervals",
          Field::Note,
        )
        .icon("activity"),
        Setting::new("Frame rate…", "How many frames a second a run is drawn with, and what they cost it", Field::Button).press("Its page"),
      ],
      PanelId::Engines => vec![
        Setting::new("What it shows", "the session's numbers at the frame's generation, the engines' memory a few times a second", Field::Note).icon("cpu"),
        Setting::new(
          "How long a race may hold a frame",
          "No race the session starts by itself holds a stride up for longer; one asked for [probe.race] is held whatever it takes. The instruments count the races not held",
          Field::Choice {
            index: PAUSES.iter().position(|p| *p == ps.race_pause_ms).unwrap_or(0),
            options: PAUSES.iter().map(|p| p.map_or("a frame's time, from 8 ms to 50 (as shipped)".to_string(), |ms| format!("{ms:.0} ms"))).collect(),
          },
        ),
      ],
      PanelId::Log => KINDS.iter().map(|&k| Setting::new(format!("Show {}", kind_name(k)), "", Field::Switch(!ps.log_hidden.iter().any(|h| h == kind_name(k))))).collect(),
      PanelId::Probe => {
        vec![Setting::new("What it reads", "the cell, the tile and the node under the cursor, a few times a second as the cursor or the generation moves", Field::Note).icon("crosshair-2-dot")]
      }
      PanelId::Console => vec![Setting::new("Each overlay's settings", "under Overlays, each by its name", Field::Note).icon("layers")],
      PanelId::Vis(v) => self.vis_page(v, st),
      PanelId::Dial => vec![Setting::new(
        "The needle glows",
        "Lit past paper white where the display is in HDR, the glow spreading from it; off, it is as white as paper",
        Field::Switch(st.dial.needle_glows),
      )],
      _ => Vec::new(),
    }
  }

  pub fn set_instrument_page(&mut self, p: PanelId, i: usize, v: pages::Value) {
    match (p, i, v) {
      (PanelId::Frames, 0, pages::Value::Num(n)) => self.settings.probe.strip_secs = n.round().clamp(STRIP_SECS.0, STRIP_SECS.1),
      (PanelId::Frames, 2, pages::Value::Press) => self.open_settings(pages::Section::Frames),
      (PanelId::Dial, 0, pages::Value::Bool(on)) => self.settings.dial.needle_glows = on,
      (PanelId::Vis(v), i, value) => self.set_vis_page(v, i, value),
      (PanelId::Engines, 1, pages::Value::Index(k)) => {
        let pause = PAUSES[k.min(PAUSES.len() - 1)];
        self.settings.probe.race_pause_ms = pause;
        self.session.set_race_pause(pause.map(|ms| std::time::Duration::from_micros((ms * 1e3).round() as u64)));
      }
      (PanelId::Log, k, pages::Value::Bool(on)) if k < KINDS.len() => {
        let name = kind_name(KINDS[k]).to_string();
        self.settings.probe.log_hidden.retain(|h| *h != name);
        if !on {
          self.settings.probe.log_hidden.push(name);
        }
      }
      _ => {}
    }
  }

  /// The engines' records taken from the session, four times a second while the log is shown; the
  /// keeping of them stopped while it is not (`probe.log`).
  pub(super) fn poll_log(&mut self, now: f64) {
    let shown = self.settings.board.panel(PanelId::Log).shown.shows(PanelId::Log);
    if !shown {
      if self.probe.recording {
        ghl::stop_records();
        self.probe.recording = false;
      }
      return;
    }
    if self.probe.recording && now - self.probe.log_taken < 0.25 {
      return;
    }
    self.probe.recording = true;
    self.probe.log_taken = now;
    let new = self.session.trace();
    if new.is_empty() {
      return;
    }
    for r in new {
      if self.probe.log_records.len() >= LOG_LINES {
        self.probe.log_records.pop_front();
      }
      self.probe.log_records.push_back(r);
    }
    self.chrome_dirty = true;
  }

  /// The log's lines as shown: the kinds not left out, the newest last, `n` at the most.
  pub fn log_lines(&self, n: usize) -> Vec<(ghl::TraceKind, String)> {
    let hidden = &self.settings.probe.log_hidden;
    let v: Vec<&ghl::TraceRecord> = self.probe.log_records.iter().filter(|r| !hidden.iter().any(|h| h == kind_name(r.kind))).collect();
    v[v.len().saturating_sub(n)..].iter().map(|r| (r.kind, log_line(r))).collect()
  }

  /// The same as they are drawn.
  pub(super) fn log_scene(&self, n: usize) -> Vec<super::scene::RecordScene> {
    let hidden = &self.settings.probe.log_hidden;
    let v: Vec<&ghl::TraceRecord> = self.probe.log_records.iter().filter(|r| !hidden.iter().any(|h| h == kind_name(r.kind))).collect();
    let of = |r: &&ghl::TraceRecord| super::scene::RecordScene {
      kind: r.kind,
      when: since(r.at.as_secs_f64()),
      words: r.text.to_string(),
      took: r.took.map(|t| t.as_secs_f32() * 1e3),
    };
    v[v.len().saturating_sub(n)..].iter().map(of).collect()
  }
}

/// The 64 × 64 tile of plain cells at `(x, y)`.
fn read_tile(u: &ghl::Universe, x: i64, y: i64, g: u64) -> TileReading {
  let (tx, ty) = (x.div_euclid(64) * 64, y.div_euclid(64) * 64);
  let rect = ghl::Rect::new(tx, ty, 64, 64);
  let mut cells = vec![0u8; 64 * 64];
  u.read_region(rect, &mut cells);
  let live = cells.iter().filter(|&&c| c != 0).count() as u64;
  let tiles = u.cell_tiles(rect);
  let t = tiles.iter().find(|t| t.x == tx && t.y == ty);
  let held = u.holder() == ghl::EngineKind::HostCells;
  // (the engine's strips are masks: a bit a strip)
  let stepped = t.and_then(|t| t.stepped.map(|s| (s.0 & 0xffff).count_ones()));
  let changed = t.and_then(|t| t.stepped.map(|s| s.1.count_ones()));
  TileReading { x: tx, y: ty, live, stepped, changed, next: t.is_some_and(|t| t.active), held, generation: g }
}

/// The node of side `2^level` at `(x, y)`, from the quadtree; or, where another engine holds the
/// state, that engine, and nothing read. An observer brings the state into the quadtree, and a
/// look four times a second would end the reign of the plain cells or the GPU at each; and while
/// it lives the recursion stays home, so it lives for this read only.
fn read_node(u: &ghl::Universe, x: i64, y: i64, level: u32, g: u64) -> NodeRead {
  let holder = u.holder();
  if holder != ghl::EngineKind::Host {
    return Err(holder);
  }
  Ok(node_of(u, x, y, level, g))
}

fn node_of(u: &ghl::Universe, x: i64, y: i64, level: u32, g: u64) -> Option<NodeReading> {
  let level = level.max(u.base_tile_log2());
  let side = 1i64 << level;
  let (nx, ny) = (x.div_euclid(side) * side, y.div_euclid(side) * side);
  let rect = ghl::Rect::new(nx, ny, side as u64, side as u64);
  // its ID, its children and its population from the quadtree, and whether the memo has its
  // result: the universe is home, so the observer answers at once
  let o = u.observer();
  let wait = std::time::Duration::from_millis(50);
  let id = *o.ids(rect, level).wait_timeout(wait)?.first()?;
  if id == ghl::NONE {
    return None;
  }
  let (children, population) = match o.tile(level, id).wait_timeout(wait).flatten() {
    Some(ghl::inspect::Tile::Node { children, population, .. }) => (children, population),
    Some(ghl::inspect::Tile::Cells { cells, .. }) => ([ghl::NONE; 4], cells.iter().filter(|&&c| c != 0).count() as u128),
    None => ([ghl::NONE; 4], 0),
  };
  let memoized = (children[0] != ghl::NONE).then(|| o.memo_lookup(level, children).wait_timeout(wait).flatten().is_some_and(|e| e.result.is_some()));
  Some(NodeReading { level, x: nx, y: ny, id, population, children, memoized, generation: g })
}

impl App {
  /// The engines' read, once it is in.
  pub(super) fn poll_engines(&mut self) {
    if let Some(j) = &mut self.probe.engines_job {
      if let Some(v) = j.poll() {
        self.probe.engines = Some(v);
        self.probe.engines_job = None;
        self.chrome_dirty = true;
      } else if j.lost() {
        // (the session stopped before it answered)
        self.probe.engines_job = None;
      }
    }
  }

  /// The engines the run can be held on, each dimmed with why where the rule or the machine has
  /// it not, and the release first while a hold is in force (`probe.engine`).
  pub fn engine_rows(&self, text: &str) -> Vec<super::PaletteRow> {
    let st = self.session.status();
    let mut v = Vec::new();
    if let Some(h) = st.held {
      v.push(super::PaletteRow::new(format!("Release the run from {}: the engines race again", h.name())).icon("flag").gives("release"));
    }
    let Some(engines) = self.probe.engines.clone() else {
      v.push(super::PaletteRow::new("Reading the engines…").icon("pin").if_so(Err("the session answers between two strides".into())));
      return v;
    };
    for (k, ok) in engines {
      let label = format!("Hold the run on {}", k.name());
      if palette::score(text, &label).is_none() && !text.trim().is_empty() {
        continue;
      }
      let enabled = match (&ok, st.held == Some(k)) {
        (_, true) => Err("it is held on it now".to_string()),
        (Ok(()), _) => Ok(()),
        (Err(why), _) => Err(why.clone()),
      };
      v.push(super::PaletteRow::new(label).icon("pin").gives(k.name()).if_so(enabled));
    }
    v
  }

  /// The dial's circuit clicked: a switch holds the run on its engine (the closed one, or the race's
  /// source, lets it go); a breaker leaves its engine out of the race or takes it back, the last one
  /// that can run here staying in (`probe.hold-switch`, `probe.race-among`).
  pub(super) fn circuit(&mut self, c: super::CircuitCmd) {
    self.stop_measuring();
    match c {
      super::CircuitCmd::Hold(None) => {
        let _ = self.hold_value("release");
      }
      super::CircuitCmd::Hold(Some(k)) => {
        if let Err(why) = self.hold_value(k.name()) {
          self.refuse(Refusal::not_held(k.name(), why));
        }
      }
      super::CircuitCmd::Breaker(k) => {
        let st = self.session.status();
        let c = self.dial_circuit(&st);
        let mut set: Vec<ghl::EngineKind> = c.engines.iter().filter(|e| e.member).map(|e| e.kind).collect();
        if let Some(i) = set.iter().position(|e| *e == k) {
          set.remove(i);
          if !c.engines.iter().any(|e| e.off.is_none() && set.contains(&e.kind)) {
            let why = "the last engine that can run here stays in the race".into();
            self.refuse(Refusal::NotDone { tag: "Not left out", what: k.name().into(), why, next: "Close another's breaker first".into() });
            return;
          }
        } else {
          set.push(k);
          set.sort_by_key(|e| crate::app::scene::Circuit::index(*e));
        }
        self.session.race_among(&set);
      }
    }
    self.chrome_dirty = true;
  }

  /// Hold the run on the engine named, or release it.
  pub(super) fn hold_value(&mut self, text: &str) -> Result<(), String> {
    let t = text.trim();
    if t.eq_ignore_ascii_case("release") || t.is_empty() {
      self.session.hold(None);
      self.message = Some(Message::Note(About::Race, "The run is released: the engines race again.".into()));
      return Ok(());
    }
    let Some(k) = HOLDABLE.iter().find(|k| k.name().eq_ignore_ascii_case(t)).copied() else {
      return Err(format!("no engine is called {t}"));
    };
    // as last read; where they are not read, the session refuses what the universe cannot do and
    // the state line says why (`Status::hold_refused`)
    if let Some((_, Err(why))) = self.probe.engines.as_ref().and_then(|v| v.iter().find(|(e, _)| *e == k)) {
      return Err(why.clone());
    }
    self.session.hold(Some(k));
    self.message = Some(Message::Note(About::Held, format!("The run is held on {}: every stride goes to it until it is released, from the same command of the palette.", k.name())));
    Ok(())
  }
}

impl App {
  /// What the panel "Under the cursor" has large (`Slot::Probe`): 0 the cursor, 1 the state, 2 the tile, in tiles, 3 its strips in words; a dash where
  /// there is none; and the state's colour for its swatch.
  pub fn probe_slots(&self) -> (Vec<(super::scene::Slot, String)>, Option<[u8; 3]>) {
    use super::scene::Slot::Probe;
    let dash = || "–".to_string();
    let c = |n: i64| values::near_power(n as i128, '-').unwrap_or_else(|| values::group_signed(n));
    let (at, state, swatch) = self.under_cursor.map_or((dash(), dash(), None), |((x, y), st)| {
      (format!("{}, {}", c(x), c(y)), st.to_string(), Some(self.colour_of(st)))
    });
    let (tile, strips) = self.probe.tile.as_ref().map_or((dash(), String::new()), |t| {
      let strips = match (t.held, t.stepped) {
        (true, Some(n)) => format!("{n} of 16 strips stepped · {} changed", t.changed.unwrap_or(0)),
        (true, None) => "asleep: none of 16 strips stepped".to_string(),
        (false, _) => format!("{} live cells", values::group(t.live)),
      };
      (format!("{}, {}", t.x.div_euclid(64), t.y.div_euclid(64)), strips)
    });
    (vec![(Probe(0), at), (Probe(1), state), (Probe(2), tile), (Probe(3), strips)], swatch)
  }
}

#[cfg(test)]
mod tests {
  use super::since;

  #[test]
  fn a_records_time_is_of_nine_signs_at_the_most() {
    let of = [
      (0.0, "0.000 s"),
      (65.5664, "65.566 s"),
      (999.9994, "999.999 s"),
      (999.9996, "1000.00 s"),
      (9_999.994, "9999.99 s"),
      (9_999.996, "10000.0 s"),
      (99_999.94, "99999.9 s"),
      (123_456.7, "123457 s"),
    ];
    for (s, said) in of {
      assert_eq!(since(s), said);
      assert!(since(s).len() <= 9);
    }
  }
}
