//! Why a visual has nothing to show, in words a person can act on (ui/spec.html, A visual with
//! nothing to show). Every such reason is made here and nowhere else: the fields of [`NoData`] are
//! its own, so a visual cannot be empty without saying of what kind the reason is, what is missing
//! in a few words, and why; and, where something would fill the picture, what does it.
//!
//! The words: what is missing, in at most [`HEAD_MOST`] characters, so that it stands on one line of
//! the smallest panel; then one sentence that adds the why and never says the same again.

use std::borrow::Cow;

use ghl::EngineKind;

use crate::app::values::group;
use crate::vis::VisId;

/// The longest the few words may be, in characters: the smallest panel (288 × 104) has room for them
/// between the two contacts of its line.
pub const HEAD_MOST: usize = 30;

/// Of what kind a reason is: what a person can expect of waiting, and of doing something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
  /// the rule that runs has nothing of the kind: another rule may
  Rule,
  /// another moment, place or engine has it
  Now,
  /// this machine, or its library of patterns, lacks it
  Here,
  /// it is being worked out
  Coming,
}

impl Kind {
  /// The small word over the reason.
  pub fn tag(self) -> &'static str {
    match self {
      Kind::Rule => "not with this rule",
      Kind::Now => "not right now",
      Kind::Here => "not available",
      Kind::Coming => "in progress",
    }
  }
}

/// What would fill the picture, as the control under the words does it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fill {
  /// another pattern, from the library
  Open,
  /// the pattern fitted into the window
  Fit,
  /// the run held on an engine
  SwitchTo(EngineKind),
  /// the run let go of the engine it is held on
  Release,
  /// the run as fast as the frames allow
  Full,
  /// the visual that shows for this rule what this one shows for others
  Show(VisId),
  /// the level the memo's visuals are of, one up
  LevelUp,
  /// that level, the quadtree's root's
  Root(u32),
  /// the cell cursor, on live cells
  Cursor,
  /// the panel's padlock opened
  Unlock,
  /// the run, played
  Play,
  /// a race among the engines
  Race,
  /// each engine timed by run length
  Time,
  /// the live visual in place of the one printed
  Live,
}

impl Fill {
  pub fn label(self) -> &'static str {
    match self {
      Fill::Open => "Open another pattern",
      Fill::Fit => "Fit the pattern",
      Fill::SwitchTo(e) if e.on_gpu() => "Switch to the GPU",
      Fill::SwitchTo(EngineKind::HostCells) => "Switch to plain cells",
      Fill::SwitchTo(_) => "Switch to the recursion",
      Fill::Release => "Release the run",
      Fill::Full => "Full speed",
      Fill::Show(VisId::Events) => "Show Events",
      Fill::Show(_) => "Show Strips",
      Fill::LevelUp => "One level up",
      Fill::Root(_) => "The largest nodes",
      Fill::Cursor => "Cell cursor",
      Fill::Unlock => "Unlock",
      Fill::Play => "Play",
      Fill::Race => "Race now",
      Fill::Time => "Time them",
      Fill::Live => "Show it live",
    }
  }
  /// The item of the key table whose action it is, where a key does just the same.
  pub fn item(self) -> Option<&'static str> {
    match self {
      Fill::Open => Some("file.library"),
      Fill::Fit => Some("view.fit"),
      // (the cursor's own key places it under the pointer, wherever that is)
      Fill::SwitchTo(_) | Fill::Release | Fill::Show(_) | Fill::Root(_) | Fill::Cursor => None,
      Fill::Full => Some("run.max"),
      Fill::LevelUp => Some("vis.level-up"),
      Fill::Unlock => Some("panel.lock"),
      Fill::Play => Some("run.play"),
      Fill::Race => Some("probe.race"),
      Fill::Time => Some("vis.time"),
      Fill::Live => Some("vis.paper"),
    }
  }
  pub fn icon(self) -> &'static str {
    match self {
      Fill::Open => "library",
      Fill::Fit => "scan",
      Fill::SwitchTo(_) | Fill::Release => "pin",
      Fill::Full => "rocket",
      Fill::Show(_) => "chart-network",
      Fill::LevelUp | Fill::Root(_) => "network",
      Fill::Cursor => "crosshair-2-dot",
      Fill::Unlock => "lock-open",
      Fill::Play => "play",
      Fill::Race => "flag",
      Fill::Time => "timer",
      Fill::Live => "file-chart-column",
    }
  }
}

/// A name within a sentence, set as one piece: it loses its middle where it is longer than a line.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Name {
  Rule(String),
  File(String),
}

impl Name {
  pub fn text(&self) -> &str {
    match self {
      Name::Rule(t) | Name::File(t) => t,
    }
  }
}

/// A sentence, with the name it is about where it has one: what stands before it and after it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Sentence {
  pub before: String,
  pub name: Option<Name>,
  pub after: String,
}

impl Sentence {
  pub fn text(&self) -> String {
    format!("{}{}{}", self.before, self.name.as_ref().map_or("", Name::text), self.after)
  }
}

/// Why a visual has nothing to show.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NoData {
  kind: Kind,
  head: Cow<'static, str>,
  why: Option<Sentence>,
  fill: Option<Fill>,
}

/// What of the state only one engine keeps, for a visual that is about that engine's part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
  Memo,
  Strips,
  Tiles,
  Events,
  Workgroups,
  Epochs,
  /// what a generation costs on the GPU
  GridCost,
}

/// An engine as the subject of a sentence, with whether it is more than one.
fn engine(e: EngineKind) -> (&'static str, bool) {
  match e {
    EngineKind::Host => ("The recursion", false),
    EngineKind::HostCells => ("Plain cells", true),
    EngineKind::GpuPlain | EngineKind::GpuSharedTile => ("The GPU", false),
    EngineKind::GpuMemoHost | EngineKind::GpuMemo => ("The GPU's memo", false),
    EngineKind::Cycle => ("The cycle found", false),
  }
}

/// The same within a sentence.
fn engine_within(e: EngineKind) -> String {
  let t = engine(e).0;
  let mut c = t.chars();
  c.next().map_or(String::new(), |f| f.to_lowercase().chain(c).collect())
}

/// How a rule is given where it is not compiled to a gate network.
fn run_from(r: &ghl::Rule) -> &'static str {
  match r.source() {
    ghl::rule::Source::Tree => " is run from its decision tree, one cell at a time.",
    _ => " is run from its table, one cell at a time.",
  }
}

/// A square of `2^level` cells a side, a large one by its power (the chrome's faces have no raised digits).
fn side(level: u32) -> String {
  let n = if level > 20 { format!("2^{level}") } else { group(1u64 << level) };
  format!("{n} × {n} cells")
}

fn plain(t: impl Into<String>) -> Option<Sentence> {
  Some(Sentence { before: t.into(), name: None, after: String::new() })
}
fn of_rule(r: &ghl::Rule, after: impl Into<String>) -> Option<Sentence> {
  Some(Sentence { before: String::new(), name: Some(Name::Rule(r.name().to_string())), after: after.into() })
}

impl NoData {
  fn new(kind: Kind, head: impl Into<Cow<'static, str>>, why: Option<Sentence>, fill: Option<Fill>) -> NoData {
    let head = head.into();
    debug_assert!(head.chars().count() <= HEAD_MOST, "{head}: longer than the smallest panel has room for");
    NoData { kind, head, why, fill }
  }

  pub fn kind(&self) -> Kind {
    self.kind
  }
  /// What is missing, in a few words.
  pub fn head(&self) -> &str {
    &self.head
  }
  /// Why, in a sentence; none where the few words say it all.
  pub fn why(&self) -> Option<&Sentence> {
    self.why.as_ref()
  }
  pub fn fill(&self) -> Option<Fill> {
    self.fill
  }
  /// The whole of it on a line, where a line is all there is: an overlay's legend, a tip.
  pub fn line(&self) -> String {
    match &self.why {
      Some(w) => format!("{}. {}", self.head, w.text().trim_end_matches('.')),
      None => self.head.to_string(),
    }
  }
  /// The whole of it for a reader of the screen, of what kind it is first.
  pub fn said(&self) -> String {
    let mut tag = self.kind.tag().chars();
    let tag: String = tag.next().into_iter().flat_map(char::to_uppercase).chain(tag).collect();
    format!("{tag}: {}", self.line())
  }
  /// The same reason with nothing to press: the control would do nothing where the visual stands.
  pub fn without_control(mut self) -> NoData {
    self.fill = None;
    self
  }
  /// The same reason with another control in its place.
  pub fn with(mut self, fill: Fill) -> NoData {
    self.fill = Some(fill);
    self
  }

  // ---- the rule ---------------------------------------------------------------------------------------

  pub fn no_network(r: &ghl::Rule) -> NoData {
    NoData::new(Kind::Rule, "No gate network", of_rule(r, run_from(r)), Some(Fill::Open))
  }
  pub fn no_transitions(r: &ghl::Rule) -> NoData {
    let how = match r.source() {
      ghl::rule::Source::LifeLike => " is given by its birth and survival counts.",
      ghl::rule::Source::Tree => " is given as a decision tree.",
      _ => " is not given as a table.",
    };
    NoData::new(Kind::Rule, "No transition table", of_rule(r, how), Some(Fill::Open))
  }
  /// A lookup table no index addresses.
  pub fn table_too_large(r: &ghl::Rule) -> NoData {
    let bits = r.planes() as usize * r.neighbourhood().fields().len();
    NoData::new(Kind::Rule, "Its table is too large", of_rule(r, format!(" would need a table of 2^{bits} entries.")), Some(Fill::Open))
  }
  /// Strips or tiles, of a rule whose plain cells are stepped by events.
  pub fn stepped_by_events(r: &ghl::Rule, part: Part) -> NoData {
    let head = if part == Part::Strips { "No strips" } else { "No tiles" };
    NoData::new(Kind::Rule, head, of_rule(r, " has no gate network, so its cells are stepped one at a time."), Some(Fill::Show(VisId::Events)))
  }
  /// Events, of a rule whose plain cells are stepped by its network.
  pub fn stepped_in_strips(r: &ghl::Rule) -> NoData {
    NoData::new(Kind::Rule, "No events", of_rule(r, " has a gate network, so its cells are stepped in strips."), Some(Fill::Show(VisId::Strips)))
  }

  // ---- the moment and the place ----------------------------------------------------------------------------

  pub fn none_in_view() -> NoData {
    NoData::new(Kind::Now, "No live cells in view", plain("The pattern lies outside the window."), Some(Fill::Fit))
  }
  pub fn nothing_alive() -> NoData {
    NoData::new(Kind::Now, "Nothing is alive", None, Some(Fill::Open))
  }
  /// `part` is kept by one engine, and `holder`, another, holds the state.
  pub fn held_by(holder: EngineKind, part: Part) -> NoData {
    let (who, many) = engine(holder);
    let head = format!("{who} {} the state", if many { "hold" } else { "holds" });
    // (the GPU keeps a memo of its own, which none of the visuals shows, and steps nodes with it)
    let memo = matches!(holder, EngineKind::GpuMemoHost | EngineKind::GpuMemo);
    let (why, to) = match part {
      Part::Memo if memo => ("The memo shown here is that of the recursion on the processor.", EngineKind::Host),
      Part::Memo => ("Only the recursion keeps a memo.", EngineKind::Host),
      Part::Strips => ("Only plain cells are stepped in strips.", EngineKind::HostCells),
      Part::Tiles => ("The tiles shown here are those of plain cells.", EngineKind::HostCells),
      Part::Events => ("Only plain cells are stepped by events.", EngineKind::HostCells),
      Part::Workgroups => ("Only the GPU's grid is stepped by workgroups.", EngineKind::GpuSharedTile),
      Part::Epochs => ("Only the GPU's grid is stepped in epochs.", EngineKind::GpuSharedTile),
      Part::GridCost if memo => ("It steps the nodes of a quadtree, and no grid.", EngineKind::GpuSharedTile),
      Part::GridCost => ("The GPU steps nothing now.", EngineKind::GpuSharedTile),
    };
    NoData::new(Kind::Now, head, plain(why), Some(Fill::SwitchTo(to)))
  }
  /// The GPU holds the state and has not stepped it yet.
  pub fn no_epoch() -> NoData {
    NoData::new(Kind::Now, "No epoch yet", plain("The GPU has not stepped this universe yet."), Some(Fill::Play))
  }
  /// The last epoch ran without tiles: `whole` for an epoch of single generations.
  pub fn epoch_without_tiles(whole: bool) -> NoData {
    let why = if whole { "The GPU stepped its whole grid, one generation at a time." } else { "It was shorter than one dispatch of tiles." };
    NoData::new(Kind::Now, "No tiles in the last epoch", plain(why), None)
  }
  /// A panel locked on cells the GPU's grid does not reach.
  pub fn outside_grid() -> NoData {
    NoData::new(Kind::Now, "Outside the GPU's grid", plain("Nothing lives where this panel is locked."), Some(Fill::Unlock))
  }
  /// The recursion holds the state, and has no step to show: its steps are recorded only while a visual shows
  /// them, and the next could not be tried in the time a frame leaves for it.
  pub fn no_step() -> NoData {
    NoData::new(Kind::Now, "No step recorded yet", plain("The next one the recursion takes is recorded."), Some(Fill::Play))
  }
  /// A step that found every window it asked for.
  pub fn none_at_floor() -> NoData {
    NoData::new(Kind::Now, "Nothing was computed", plain("Every window the step asked for was in the memo already."), None)
  }
  /// The base tiles' level, whose nodes the memo keeps no results for.
  pub fn base_level(level: u32) -> NoData {
    NoData::new(Kind::Now, "No results at this level", plain(format!("Nodes of {} are the smallest, and the memo keeps no results for them.", side(level))), Some(Fill::LevelUp))
  }
  /// A level above the quadtree's root, which is of level `root`.
  pub fn above_root(level: u32, root: u32) -> NoData {
    NoData::new(Kind::Now, "No nodes this large", plain(format!("The whole quadtree is smaller than {}.", side(level))), Some(Fill::Root(root)))
  }
  pub fn no_node(level: u32) -> NoData {
    NoData::new(Kind::Now, "No node here", plain(format!("Nothing has lived in these {}. Point at live cells.", side(level))), Some(Fill::Cursor))
  }
  /// A node the memo let go of.
  pub fn node_gone(id: u32) -> NoData {
    NoData::new(Kind::Now, "This node is gone", plain(format!("The memo let go of node {}: the universe no longer holds it.", group(id as u64))), Some(Fill::Cursor))
  }
  pub fn nothing_selected() -> NoData {
    NoData::new(Kind::Now, "Nothing selected", plain("Point at live cells to see their tile."), Some(Fill::Cursor))
  }
  /// A selection of more cells than are read at every frame.
  pub fn selection_too_large(w: u64, h: u64) -> NoData {
    NoData::new(Kind::Now, "Too large to read", plain(format!("The selection is {} × {} cells.", group(w), group(h))), None)
  }
  /// The film's first picture, at generation `2^from`.
  pub fn no_pictures(from: u32) -> NoData {
    NoData::new(Kind::Now, "No pictures yet", plain(format!("One is kept at every power of two, from generation {} on.", group(1u64 << from))), Some(Fill::Play))
  }
  pub fn no_race() -> NoData {
    NoData::new(Kind::Now, "No race yet", plain("The engines race in strides of 64 generations or more."), Some(Fill::Race))
  }
  /// The run is held on an engine, and there was no race before.
  pub fn no_race_while_held(on: EngineKind) -> NoData {
    NoData::new(Kind::Now, "No race while the run is held", plain(format!("Every stride goes to {} until it is released.", engine_within(on))), Some(Fill::Release))
  }
  pub fn not_timed() -> NoData {
    NoData::new(Kind::Now, "Not timed yet", plain("Every engine, and the race, can be timed on a copy of this universe."), Some(Fill::Time))
  }

  // ---- the machine and its files ----------------------------------------------------------------------------

  /// The GPU's engines did not come up, or were lost; `why` in the library's words.
  pub fn no_gpu(why: &str) -> NoData {
    let why = why.trim().trim_start_matches("gpu: ").trim_end_matches('.');
    let mut c = why.chars();
    let why = c.next().map(|f| f.to_uppercase().chain(c).collect::<String>() + ".");
    NoData::new(Kind::Here, "No GPU engines here", why.and_then(plain), None)
  }
  /// The engines' thread stopped on a fault: nothing more comes of this universe.
  pub fn engines_stopped() -> NoData {
    NoData::new(Kind::Here, "The engines stopped", plain("A pattern opened starts them again."), Some(Fill::Open))
  }
  /// A pattern the paper's figure is made from is not in the library.
  pub fn pattern_missing(file: &str) -> NoData {
    let why = Sentence { before: String::new(), name: Some(Name::File(file.to_string())), after: " is not in the library.".into() };
    NoData::new(Kind::Here, "Pattern file missing", Some(why), Some(Fill::Live))
  }

  // ---- on their way -----------------------------------------------------------------------------------------

  pub fn waiting() -> NoData {
    NoData::new(Kind::Coming, "Waiting for the first data", None, None)
  }
  /// A figure of the paper's being made again from its own universe; how far, in hundredths.
  pub fn making(figure: &str, done: Option<u32>) -> NoData {
    let head = done.map_or(Cow::Borrowed("Computing"), |p| Cow::Owned(format!("Computing: {} %", p.min(100))));
    NoData::new(Kind::Coming, head, plain(format!("The paper's own universe is run again for {figure}.")), None)
  }
}

/// One of each reason, with a turmite's name and the numbers of a large universe: for the tests that
/// go through them all, and for the drawings.
pub fn every(turmite: &ghl::Rule, life: &ghl::Rule) -> Vec<NoData> {
  let engines = [EngineKind::Host, EngineKind::HostCells, EngineKind::GpuSharedTile, EngineKind::GpuMemo];
  let parts = [Part::Memo, Part::Strips, Part::Tiles, Part::Events, Part::Workgroups, Part::Epochs, Part::GridCost];
  let mut v = vec![
    NoData::no_network(turmite),
    NoData::no_transitions(life),
    NoData::no_transitions(turmite),
    NoData::table_too_large(turmite),
    NoData::stepped_by_events(turmite, Part::Strips),
    NoData::stepped_by_events(turmite, Part::Tiles),
    NoData::stepped_in_strips(life),
    NoData::none_in_view(),
    NoData::nothing_alive(),
    NoData::no_epoch(),
    NoData::epoch_without_tiles(true),
    NoData::epoch_without_tiles(false),
    NoData::outside_grid(),
    NoData::no_step(),
    NoData::none_at_floor(),
    NoData::base_level(4),
    NoData::above_root(60, 14),
    NoData::no_node(60),
    NoData::node_gone(4_294_967_290),
    NoData::nothing_selected(),
    NoData::selection_too_large(1 << 40, 1 << 40),
    NoData::no_pictures(10),
    NoData::no_race(),
    NoData::no_race_while_held(EngineKind::HostCells),
    NoData::not_timed(),
    NoData::no_gpu("only a software adapter: Microsoft Basic Render Driver"),
    NoData::engines_stopped(),
    NoData::pattern_missing("Turmites/Highway2074575.rle"),
    NoData::waiting(),
    NoData::making("Fig. 1 (3)", Some(37)),
  ];
  v.extend(engines.into_iter().flat_map(|e| parts.into_iter().map(move |p| NoData::held_by(e, p))));
  v
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn every_reason_is_said_in_few_words_and_then_in_one_sentence_that_adds_to_them() {
    let life = ghl::Rule::named("B3/S23").expect("Life");
    for d in every(&life, &life) {
      let head = d.head().to_string();
      assert!(head.chars().count() <= HEAD_MOST, "{head}: {} characters", head.chars().count());
      assert!(head.starts_with(char::is_uppercase) && !head.ends_with('.'), "{head}: a head, not a sentence");
      let Some(w) = d.why() else { continue };
      let t = w.text();
      assert!(t.ends_with('.') && t.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit()), "{head}: {t}");
      let of_its_own = t.len() - w.name.as_ref().map_or(0, |n| n.text().len());
      assert!(of_its_own <= 85, "{head}: {t} ({of_its_own})");
      // (what the library says of a GPU is its own)
      assert!(!t.contains(&head) && (!t.contains(':') || d == NoData::node_gone(4_294_967_290) || d.kind() == Kind::Here), "{head}: says itself again, or more than one thing: {t}");
      assert_eq!(d.line(), format!("{head}. {}", t.trim_end_matches('.')));
      assert_eq!(d.said().to_lowercase(), format!("{}: {}", d.kind().tag(), d.line()).to_lowercase());
    }
    assert_eq!(NoData::nothing_alive().said(), "Not right now: Nothing is alive");
  }

  /// The words themselves, and the control under them.
  #[test]
  fn every_reason_in_its_words() {
    let life = ghl::Rule::named("B3/S23").expect("Life");
    let said: Vec<String> = every(&life, &life)[..30].iter().map(|d| format!("{} [{}]", d.said(), d.fill().map_or("", Fill::label))).collect();
    let words = [
      "Not with this rule: No gate network. B3/S23 is run from its table, one cell at a time [Open another pattern]",
      "Not with this rule: No transition table. B3/S23 is given by its birth and survival counts [Open another pattern]",
      "Not with this rule: No transition table. B3/S23 is given by its birth and survival counts [Open another pattern]",
      "Not with this rule: Its table is too large. B3/S23 would need a table of 2^9 entries [Open another pattern]",
      "Not with this rule: No strips. B3/S23 has no gate network, so its cells are stepped one at a time [Show Events]",
      "Not with this rule: No tiles. B3/S23 has no gate network, so its cells are stepped one at a time [Show Events]",
      "Not with this rule: No events. B3/S23 has a gate network, so its cells are stepped in strips [Show Strips]",
      "Not right now: No live cells in view. The pattern lies outside the window [Fit the pattern]",
      "Not right now: Nothing is alive [Open another pattern]",
      "Not right now: No epoch yet. The GPU has not stepped this universe yet [Play]",
      "Not right now: No tiles in the last epoch. The GPU stepped its whole grid, one generation at a time []",
      "Not right now: No tiles in the last epoch. It was shorter than one dispatch of tiles []",
      "Not right now: Outside the GPU's grid. Nothing lives where this panel is locked [Unlock]",
      "Not right now: No step recorded yet. The next one the recursion takes is recorded [Play]",
      "Not right now: Nothing was computed. Every window the step asked for was in the memo already []",
      "Not right now: No results at this level. Nodes of 16 × 16 cells are the smallest, and the memo keeps no results for them [One level up]",
      "Not right now: No nodes this large. The whole quadtree is smaller than 2^60 × 2^60 cells [The largest nodes]",
      "Not right now: No node here. Nothing has lived in these 2^60 × 2^60 cells. Point at live cells [Cell cursor]",
      "Not right now: This node is gone. The memo let go of node 4,294,967,290: the universe no longer holds it [Cell cursor]",
      "Not right now: Nothing selected. Point at live cells to see their tile [Cell cursor]",
      "Not right now: Too large to read. The selection is 1,099,511,627,776 × 1,099,511,627,776 cells []",
      "Not right now: No pictures yet. One is kept at every power of two, from generation 1,024 on [Play]",
      "Not right now: No race yet. The engines race in strides of 64 generations or more [Race now]",
      "Not right now: No race while the run is held. Every stride goes to plain cells until it is released [Release the run]",
      "Not right now: Not timed yet. Every engine, and the race, can be timed on a copy of this universe [Time them]",
      "Not available: No GPU engines here. Only a software adapter: Microsoft Basic Render Driver []",
      "Not available: The engines stopped. A pattern opened starts them again [Open another pattern]",
      "Not available: Pattern file missing. Turmites/Highway2074575.rle is not in the library [Show it live]",
      "In progress: Waiting for the first data []",
      "In progress: Computing: 37 %. The paper's own universe is run again for Fig. 1 (3) []",
    ];
    assert_eq!(said, words);
  }

  /// Each part is said to be the engine's that keeps it, and the control leads to that one.
  #[test]
  fn each_part_is_said_to_be_the_engines_that_keeps_it_and_the_control_leads_there() {
    use EngineKind::{GpuSharedTile, Host, HostCells};
    for (part, why, keeps) in [
      (Part::Memo, "Only the recursion keeps a memo.", Host),
      (Part::Strips, "Only plain cells are stepped in strips.", HostCells),
      (Part::Tiles, "The tiles shown here are those of plain cells.", HostCells),
      (Part::Events, "Only plain cells are stepped by events.", HostCells),
      (Part::Workgroups, "Only the GPU's grid is stepped by workgroups.", GpuSharedTile),
      (Part::Epochs, "Only the GPU's grid is stepped in epochs.", GpuSharedTile),
      (Part::GridCost, "The GPU steps nothing now.", GpuSharedTile),
    ] {
      let (holder, head) = if keeps == Host { (HostCells, "Plain cells hold the state") } else { (Host, "The recursion holds the state") };
      let d = NoData::held_by(holder, part);
      assert_eq!((d.head(), d.why().expect("why").text().as_str(), d.fill()), (head, why, Some(Fill::SwitchTo(keeps))));
    }
  }

  /// The GPU's own memo holds the state: that it keeps none, or that it steps nothing, would be untrue.
  #[test]
  fn what_is_said_while_the_gpus_memo_holds_the_state_is_true_of_it() {
    for e in [EngineKind::GpuMemo, EngineKind::GpuMemoHost] {
      assert_eq!(NoData::held_by(e, Part::Memo).line(), "The GPU's memo holds the state. The memo shown here is that of the recursion on the processor");
      assert_eq!(NoData::held_by(e, Part::GridCost).line(), "The GPU's memo holds the state. It steps the nodes of a quadtree, and no grid");
    }
    assert_eq!(NoData::held_by(EngineKind::Host, Part::GridCost).line(), "The recursion holds the state. The GPU steps nothing now");
    assert_eq!(NoData::no_race_while_held(EngineKind::GpuSharedTile).line(), "No race while the run is held. Every stride goes to the GPU until it is released");
  }

  #[test]
  fn what_the_library_says_of_a_gpu_is_a_sentence_of_the_program() {
    let d = NoData::no_gpu("gpu: only a software adapter: Microsoft Basic Render Driver");
    assert_eq!(d.why().expect("why").text(), "Only a software adapter: Microsoft Basic Render Driver.");
    assert!(d.kind() == Kind::Here && d.fill().is_none(), "nothing to press brings a GPU");
    assert_eq!(NoData::no_gpu("").why(), None);
  }
}
