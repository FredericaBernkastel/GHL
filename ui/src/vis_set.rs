//! The visuals' own settings, declared as data (ui/spec.html, Making it one's own; `vis.settings`):
//! each a key, a name, what it changes, a kind, a range and the shipped value. The settings window's
//! section of a visual, what is kept of it and its drawing are made from these: a drawing asks its pen
//! for the value of a declaration ([`crate::compose::vis::Pen::on`], [`crate::compose::vis::Pen::opt`]).
//! No declaration touches a colour that means something: an engine's, a state's, the focus's.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::vis::VisId;

/// What a setting is about: the heads of a visual's section, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
  Shows,
  Scales,
  Labels,
  Colours,
  Rate,
  Detail,
}

impl Group {
  pub fn name(self) -> &'static str {
    match self {
      Group::Shows => "What it shows",
      Group::Scales => "Scales",
      Group::Labels => "Labels",
      Group::Colours => "Colours",
      Group::Rate => "Rate",
      Group::Detail => "Detail",
    }
  }
}

/// How a setting is given: its value is a whole number, a switch's 0 or 1, a choice's place among
/// its options, or the number itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
  Switch,
  Choice(&'static [&'static str]),
  Number { min: i32, max: i32, unit: &'static str },
}

/// A setting, as its visual declares it.
#[derive(Debug, PartialEq)]
pub struct Decl {
  /// its name in the settings' file: never renamed
  pub key: &'static str,
  pub group: Group,
  pub name: &'static str,
  pub about: &'static str,
  pub kind: Kind,
  pub shipped: i32,
}

impl Decl {
  /// Whether `v` is a value it can have.
  pub fn allows(&self, v: i32) -> bool {
    match self.kind {
      Kind::Switch => (0..=1).contains(&v),
      Kind::Choice(o) => (0..o.len() as i32).contains(&v),
      Kind::Number { min, max, .. } => (min..=max).contains(&v),
    }
  }

  /// A value of it in words.
  pub fn words(&self, v: i32) -> String {
    match self.kind {
      Kind::Switch => if v == 1 { "on" } else { "off" }.to_string(),
      Kind::Choice(o) => o.get(v.max(0) as usize).copied().unwrap_or_default().to_string(),
      Kind::Number { unit, .. } => format!("{v} {unit}"),
    }
  }

  /// Every value it can have.
  pub fn values(&self) -> std::ops::RangeInclusive<i32> {
    match self.kind {
      Kind::Switch => 0..=1,
      Kind::Choice(o) => 0..=o.len() as i32 - 1,
      Kind::Number { min, max, .. } => min..=max,
    }
  }
}

/// What a person changed of one visual's settings, by key: what is not in it is as shipped, and so is
/// what no declaration has or allows (a file of another version, or one written by hand).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Own(BTreeMap<String, i32>);

/// Whether a switch shows something of the run on screen beside what a visual is of: its past, what of it
/// is still to come, its own mark among the paper's. What the paper printed has none of it.
pub fn of_the_run(d: &Decl) -> bool {
  [&PATHS_BEFORE, &LOADS_BEFORE, &T_BEFORE, &C_BEFORE, &TO_COME, &X_HERE, &X_TIMED, &N_BEFORE, &M_RUN].iter().any(|o| std::ptr::eq(*o, d))
}

impl Own {
  pub fn get(&self, d: &Decl) -> i32 {
    self.0.get(d.key).copied().filter(|&v| d.allows(v)).unwrap_or(d.shipped)
  }
  /// Its value set; the shipped one keeps nothing.
  pub fn set(&mut self, d: &Decl, v: i32) {
    if v == d.shipped || !d.allows(v) {
      self.0.remove(d.key);
    } else {
      self.0.insert(d.key.to_string(), v);
    }
  }
  pub fn is_empty(&self) -> bool {
    self.0.is_empty()
  }
  /// Everything in it, by its key.
  pub fn kept(&self) -> impl Iterator<Item = (&str, i32)> {
    self.0.iter().map(|(k, v)| (k.as_str(), *v))
  }
}

macro_rules! switch {
  ($(#[$m:meta])* $n:ident, $key:literal, $g:ident, $name:literal, $about:literal, $on:literal) => {
    $(#[$m])*
    pub static $n: Decl = Decl { key: $key, group: Group::$g, name: $name, about: $about, kind: Kind::Switch, shipped: $on };
  };
}
macro_rules! choice {
  ($(#[$m:meta])* $n:ident, $key:literal, $g:ident, $name:literal, $about:literal, $options:expr, $at:literal) => {
    $(#[$m])*
    pub static $n: Decl = Decl { key: $key, group: Group::$g, name: $name, about: $about, kind: Kind::Choice(&$options), shipped: $at };
  };
}

// ---- what every visual has ---------------------------------------------------------------------------

choice!(
  /// How often its data are fetched, at the most: 60 times a second as shipped.
  RATE, "rate", Rate, "How often its data are fetched",
  "At the most: all the visuals together have 0.3 ms of the session's thread a frame, and dear data come less often. Visuals that read the same data have them as often as the one that asks most.",
  ["60 a second", "30 a second", "10 a second", "2 a second", "1 a second"], 0
);
/// The seconds between two fetches each choice of [`RATE`] asks for.
pub const RATES: [f64; 5] = [1.0 / 60.0, 1.0 / 30.0, 0.1, 0.5, 1.0];
choice!(
  /// The same of the visuals of the session itself, whose status is read 20 times a second.
  RATE_SESSION, "rate", Rate, "How often its data are read",
  "At the most: the session's own numbers cost the engines nothing. The visuals of the session have them as often as the one that asks most.",
  ["20 a second", "10 a second", "2 a second", "1 a second"], 0
);
pub const RATES_SESSION: [f64; 4] = [0.05, 0.1, 0.5, 1.0];
choice!(
  /// The step of detail it is held at, whatever its panel's size: none as shipped.
  DETAIL, "detail", Detail, "Its step of detail",
  "Held, a larger panel draws the same step larger; a panel too small for it draws the step that fits.",
  ["follows its size", "held at the first: one reading", "held at the second", "held at the third"], 0
);
switch!(COST, "cost", Labels, "What its data cost, in its foot", "How often they are fetched and what a fetch takes; the generation they are of is always there.", 1);
switch!(KEYS, "keys", Labels, "Its keys", "What its colours and its lines stand for, beside the drawing.", 1);
switch!(
  TERMS,
  "terms",
  Labels,
  "Its terms, maximized",
  "The column at the right that defines them; without it the drawing has the room. A term still gives its definition where it stands.",
  1
);

const LOG_LINEAR: [&str; 2] = ["logarithmic", "linear"];
const LINEAR_LOG: [&str; 2] = ["linear", "logarithmic"];
const FAINT_HIDDEN: [&str; 2] = ["faint", "hidden"];
/// The colours a mark whose colour carries no meaning may have (`compose::vis::free_colour`).
const FREE: [&str; 4] = ["warm", "white", "teal", "blue"];

/// Whether a choice's options are those colours, each drawn in its own.
pub fn are_colours(options: &[String]) -> bool {
  options.iter().map(String::as_str).eq(FREE)
}

// ---- the rule as a circuit ---------------------------------------------------------------------------

choice!(
  ROWS,
  "rows",
  Shows,
  "Rows above and below the word",
  "As shipped each step of detail has its drawing's: none, one, one, and five or more maximized. Rows a panel has no room for are left out.",
  ["as the step has them", "none", "1", "2", "3", "5", "8", "12"],
  0
);
/// The rows each choice of [`ROWS`] asks for.
pub const ROWS_OF: [Option<usize>; 8] = [None, Some(0), Some(1), Some(2), Some(3), Some(5), Some(8), Some(12)];
switch!(NEXT, "next", Shows, "The next generation", "The same cells one generation on, the ones that change framed.", 1);
switch!(HISTORY, "history", Shows, "The word at the generations before", "A row a generation fetched, under the drawing where its panel has the height.", 1);
choice!(
  LEGEND,
  "legend",
  Labels,
  "The states beside the cells",
  "Each state's icon and number.",
  ["every state, those among these cells lit", "those among these cells", "none"],
  0
);
choice!(ZERO_BIT, "zero", Colours, "A bit at zero", "How a bit that is zero is drawn.", FAINT_HIDDEN, 0);
switch!(HEX, "hex", Labels, "The words in hexadecimal", "Each word beside its bits, as the engine holds it.", 1);
choice!(ZERO_WIRE, "zero", Colours, "A wire at zero", "How a wire that carries a one for no cell is drawn.", FAINT_HIDDEN, 0);
choice!(GATES, "gates", Colours, "The gates' colour", "It carries no meaning: a gate's kind is its shape, and how many cells it is one for its strength.", FREE, 0);
choice!(
  GLOW,
  "glow",
  Colours,
  "The wires that glow",
  "Lit past paper white where the display is in HDR.",
  ["those whose share has just moved", "those that carry a one for more than half of the cells", "none"],
  0
);
choice!(OTHERS, "others", Shows, "The other cells", "The cells for which the gate is not one.", ["dimmed", "hidden"], 0);
choice!(ONES, "ones", Colours, "The cells it is one for", "Their colour carries no meaning.", FREE, 0);
switch!(PATHS_BEFORE, "history", Shows, "The paths at the generations before", "A bar a generation, and which paths it took, under the tree where there is room.", 1);
choice!(IDLE, "idle", Shows, "The paths no cell takes", "How they are drawn.", FAINT_HIDDEN, 0);
switch!(LOADS_BEFORE, "history", Shows, "The loads at the generations before", "Under the table where its panel has the height.", 1);
switch!(T_COUNTS, "counts", Shows, "The cells in view, counted", "A bar a row: how many of them take it.", 1);
choice!(T_BARS, "x", Scales, "The cells that take a row", "How long the bars are.", LOG_LINEAR, 0);
switch!(
  T_BEFORE,
  "history",
  Shows,
  "The cell at the generations before",
  "Its state and those round it, a line a generation fetched, under the table where its panel has the height.",
  1
);
switch!(IN_VIEW, "view", Shows, "The entries the cells in view address", "Brighter where more cells do.", 1);

// ---- the recursion's memo ------------------------------------------------------------------------------

switch!(N_BEFORE, "history", Shows, "The node in the steps before", "A bar a step recorded: whether it was asked for, and found or made.", 1);
switch!(N_AROUND, "around", Shows, "The tiles round it", "The IDs of the tiles of half its side, its own four among them, from its third step of detail on.", 1);
switch!(M_FRESH, "fresh", Shows, "The nodes the last step entered", "Each marked white in its slot.", 1);
switch!(M_FAR, "far", Shows, "The nodes by their distance from home", "Bars, and maximized a table.", 1);
switch!(M_RUN, "history", Shows, "The table along the run", "The nodes each step entered, under the picture where its panel has the height.", 1);
switch!(L_NOW, "now", Shows, "The last step alone", "A dot in each lane, beside the line of the run.", 1);
choice!(W_ROWS, "rows", Shows, "A row for each", "Where a step has more waves than there is room for, a row is a level in any case.", ["wave", "level"], 0);
choice!(W_X, "x", Scales, "Windows", "How long the bars are.", LOG_LINEAR, 0);
switch!(F_MIDDLE, "middle", Shows, "Each window's middle", "Framed: the cells it gives some generations on.", 1);
switch!(F_RESULTS, "results", Shows, "What each window gave", "Its middle some generations on, at its right, maximized.", 1);

// ---- the engines at work -----------------------------------------------------------------------------

switch!(S_STEPPED, "stepped", Shows, "Strips stepped", "The line in the engine's colour.", 1);
switch!(S_CHANGED, "changed", Shows, "Strips changed", "The line of the strips that changed.", 1);
switch!(S_TILES, "tiles", Shows, "Tiles stepped", "The line of the tiles with a strip stepped.", 1);
switch!(CEILING, "ceiling", Shows, "Every strip held", "The dashed line of the most a generation can step.", 1);
choice!(X_RUN, "x", Scales, "Generations run", "The axis along.", LOG_LINEAR, 0);
choice!(Y_STRIPS, "y", Scales, "Strips a generation", "The axis up.", LOG_LINEAR, 0);
switch!(FIBRES, "fibres", Shows, "The fibres", "A line from each tile to the root of its kind, stepped or asleep.", 1);
switch!(ASLEEP, "asleep", Shows, "The tiles asleep", "Those none of whose strips had to be stepped.", 1);
choice!(X_LIVE, "x", Scales, "Live cells across", "How far the axis goes.", ["to a tile's 4,096", "to the fullest tile drawn"], 0);
switch!(SEL_STRIPS, "strips", Shows, "Its strips' marks", "Beside the cells: the strips the last generation stepped, and those that changed.", 1);
switch!(SEL_EDGES, "edges", Shows, "The tiles' edges", "The lines between the tiles the rectangle lies on, and between their strips.", 1);
switch!(SEL_WHERE, "where", Shows, "Where it lies", "The universe about it, small, with the rectangle framed.", 1);
switch!(GRID_CELLS, "grid", Shows, "The cells of the grid", "The line of how many the events' grid holds.", 1);
choice!(Y_CELLS, "y", Scales, "Cells", "The axis up.", LOG_LINEAR, 0);
/// The least of [`SPEED`].
pub const SPEED_LEAST: i32 = 1;
/// The generations a second Lanes plays a dispatch at.
pub static SPEED: Decl = Decl {
  key: "speed",
  group: Group::Rate,
  name: "Generations a second",
  about: "How fast the dispatch it read is played; the next is read once it has played.",
  kind: Kind::Number { min: SPEED_LEAST, max: 30, unit: "a second" },
  shipped: 6,
};
switch!(TINT, "tint", Colours, "The lanes that ran, tinted", "Over the cells, in the GPU's colour.", 1);
choice!(SPAN, "span", Scales, "The time along", "How far back it goes.", ["60 seconds; 90 maximized", "10 seconds", "20 seconds", "30 seconds"], 0);
/// The seconds each choice of [`SPAN`] asks for.
pub const SPANS: [Option<f64>; 4] = [None, Some(10.0), Some(20.0), Some(30.0)];
choice!(Y_RATE, "y", Scales, "Generations a second", "The axis up.", LINEAR_LOG, 0);
switch!(RACE_TICKS, "races", Shows, "The races", "A tick each under the band of holders, with who took the state.", 1);
switch!(CONTENDERS, "contenders", Shows, "The contenders", "The last races' engines side by side, from its third step of detail on.", 1);
switch!(TO_COME, "to-come", Shows, "The run lengths to come", "An empty place each for those the run has not passed.", 1);
switch!(L_CELLS, "cells", Shows, "Plain cells", "Their line. What is timed does not change.", 1);
switch!(L_GPU, "gpu", Shows, "The GPU's grid", "Its line.", 1);
switch!(L_HOST, "host", Shows, "The recursion", "Its line.", 1);
switch!(L_RACE, "race", Shows, "The race", "Its dashed line.", 1);
switch!(C_BEFORE, "before", Shows, "The epochs before", "A point each: the grid's side and a generation's time as the run went on.", 1);

// ---- the paper's logs ----------------------------------------------------------------------------------

choice!(PLATFORM, "on", Shows, "Drawn alone", "What a panel too small for both draws.", ["the GPU", "one CPU core"], 0);
switch!(P_RUN, "run", Shows, "The optimisation run", "JvN29's network as it grew smaller, against the seconds it took.", 1);
switch!(P_WAYS, "ways", Shows, "The ways it was built", "A bar each: the nodes of the network each way of building it gave.", 1);
switch!(U_SOUPS, "soups", Shows, "The soups", "The random soups of the suite, beside its patterns.", 1);
switch!(F_BOTH, "every", Shows, "The windows below the floor", "Those whose hits save less than a probe costs.", 1);
choice!(
  SUITE_ORDER,
  "order",
  Shows,
  "The cases in the order",
  "By the rule each group stands together; else the slowest against Golly first.",
  ["of their rules, then how many times faster", "of how many times faster"],
  0
);
switch!(R_CPU, "cpu", Shows, "With the CPU alone", "The rings.", 1);
switch!(R_GPU, "gpu", Shows, "With the GPU in the race", "The dots.", 1);
switch!(K_LIFE, "life-like", Shows, "Life-like rules", "Their cases, round.", 1);
switch!(K_NEUMANN, "von-neumann", Shows, "Von Neumann's family", "Their cases, square.", 1);
switch!(K_TABLES, "tables", Shows, "Other rule tables", "Their cases, triangles.", 1);
switch!(K_TREES, "trees", Shows, "Rule trees", "Their cases, on their corners.", 1);
switch!(E_HOST, "recursion", Shows, "The recursion finished first", "The runs it did.", 1);
switch!(E_TILES, "cpu-tiles", Shows, "CPU tiles finished first", "The runs they did.", 1);
switch!(E_EVENTS, "events", Shows, "Events finished first", "The runs they did.", 1);
switch!(E_GPU, "gpu-tiles", Shows, "GPU tiles finished first", "The runs they did.", 1);
switch!(X_HERE, "here", Shows, "This run", "The universe on screen among the cases, and the way it came.", 1);
switch!(X_TIMED, "timed", Shows, "What was timed here", "The patterns timed on this machine as the benchmark times them.", 1);

/// The setting that shows or hides a kind of rule, an engine, and one of the two ways a case was run.
pub fn kind_switch(k: crate::results::Kind) -> &'static Decl {
  use crate::results::Kind;
  match k {
    Kind::LifeLike => &K_LIFE,
    Kind::VonNeumann => &K_NEUMANN,
    Kind::Table => &K_TABLES,
    Kind::Tree => &K_TREES,
  }
}
pub fn first_switch(e: crate::results::First) -> &'static Decl {
  use crate::results::First;
  match e {
    First::Recursion => &E_HOST,
    First::Tiles => &E_TILES,
    First::Events => &E_EVENTS,
    First::Gpu => &E_GPU,
  }
}
pub fn with_switch(w: crate::results::With) -> &'static Decl {
  match w {
    crate::results::With::Cpu => &R_CPU,
    crate::results::With::Gpu => &R_GPU,
  }
}

/// A visual's settings, a group's together, in the order its section has them; none for a visual that
/// is an overlay, whose own section holds them.
pub fn of(v: VisId) -> Vec<&'static Decl> {
  let mut d: Vec<&'static Decl> = match v {
    VisId::Word => vec![&ROWS, &NEXT, &HISTORY, &LEGEND],
    VisId::GateRows => vec![&ZERO_BIT, &KEYS],
    VisId::BitPlanes => vec![&HISTORY, &HEX, &ZERO_BIT],
    VisId::Network => vec![&KEYS, &ZERO_WIRE, &GATES, &GLOW],
    VisId::WireShare => vec![&KEYS, &ZERO_WIRE, &GATES],
    VisId::Gate => vec![&OTHERS, &KEYS, &ONES],
    VisId::Paths => vec![&PATHS_BEFORE, &IDLE, &KEYS],
    VisId::TableLoads => vec![&LOADS_BEFORE, &IN_VIEW, &KEYS],
    VisId::Transitions => vec![&T_COUNTS, &T_BEFORE, &T_BARS, &KEYS],
    VisId::Strips => vec![&S_STEPPED, &S_CHANGED, &S_TILES, &CEILING, &X_RUN, &Y_STRIPS, &KEYS],
    VisId::Tiles => vec![&FIBRES, &ASLEEP, &X_LIVE, &KEYS],
    VisId::Selection => vec![&SEL_STRIPS, &SEL_EDGES, &SEL_WHERE, &KEYS],
    VisId::Events => vec![&GRID_CELLS, &X_RUN, &Y_CELLS, &KEYS],
    VisId::Lanes => vec![&KEYS, &TINT, &SPEED],
    VisId::Holder => vec![&RACE_TICKS, &SPAN, &Y_RATE, &KEYS],
    VisId::Races => vec![&CONTENDERS],
    VisId::Film => vec![&TO_COME],
    VisId::RunLengths => vec![&L_CELLS, &L_GPU, &L_HOST, &L_RACE, &KEYS],
    VisId::Cost => vec![&PLATFORM, &KEYS],
    VisId::GpuCost => vec![&C_BEFORE, &KEYS],
    VisId::MemoEntry => vec![&N_BEFORE, &N_AROUND, &KEYS],
    VisId::MemoTable => vec![&M_FRESH, &M_FAR, &M_RUN, &KEYS],
    VisId::Learning => vec![&L_NOW, &X_RUN, &KEYS],
    VisId::Waves => vec![&W_ROWS, &W_X, &KEYS],
    VisId::Floor => vec![&F_MIDDLE, &F_RESULTS],
    VisId::Compilation => vec![&P_WAYS, &P_RUN, &KEYS],
    VisId::Universes => vec![&U_SOUPS],
    VisId::WhyFloor => vec![&F_BOTH, &KEYS],
    VisId::Suite => vec![&R_CPU, &R_GPU, &SUITE_ORDER, &KEYS],
    VisId::XlRatio => vec![&R_CPU, &R_GPU, &K_LIFE, &K_NEUMANN, &K_TABLES, &K_TREES, &E_HOST, &E_TILES, &E_EVENTS, &E_GPU, &X_TIMED, &KEYS],
    VisId::XlRate => vec![&X_HERE, &X_TIMED, &R_CPU, &R_GPU, &K_LIFE, &K_NEUMANN, &K_TABLES, &K_TREES, &E_HOST, &E_TILES, &E_EVENTS, &E_GPU, &KEYS],
    _ => return Vec::new(),
  };
  d.extend([&COST, &TERMS, &DETAIL]);
  // (Lanes' data come as it has played them; Run lengths' as they are timed; the paper's are there)
  match v {
    VisId::Lanes | VisId::RunLengths | VisId::Compilation | VisId::Universes | VisId::Suite | VisId::XlRatio | VisId::WhyFloor => {}
    VisId::Holder | VisId::Races | VisId::Film | VisId::XlRate => d.push(&RATE_SESSION),
    _ => d.push(&RATE),
  }
  d.sort_by_key(|d| d.group);
  d
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn every_visual_in_a_panel_declares_settings_each_key_once_with_its_shipped_value_in_range() {
    for i in &crate::vis::ALL {
      let d = of(i.id);
      if !crate::app::visuals::fetches(i.id) {
        continue;
      }
      assert!(d.len() >= 4, "{}: {}", i.name, d.len());
      for (k, s) in d.iter().enumerate() {
        assert!(s.allows(s.shipped), "{}: {}", i.name, s.name);
        assert!(!d[..k].iter().any(|o| o.key == s.key || o.name == s.name), "{}: {} twice", i.name, s.key);
        assert!(!s.name.ends_with('.') && s.about.ends_with('.'), "{}: \"{}\"", i.name, s.about);
      }
      assert!(d.windows(2).all(|w| w[0].group <= w[1].group), "{}", i.name);
    }
  }

  #[test]
  fn what_is_kept_is_what_was_changed_and_what_no_setting_allows_is_as_shipped() {
    let mut o = Own::default();
    assert_eq!(o.get(&ROWS), 0);
    o.set(&ROWS, 3);
    o.set(&NEXT, 0);
    assert_eq!((o.get(&ROWS), o.get(&NEXT), o.get(&HISTORY)), (3, 0, 1));
    assert_eq!(serde_json::to_string(&o).unwrap(), r#"{"next":0,"rows":3}"#);
    o.set(&ROWS, 0);
    o.set(&NEXT, 7);
    assert!(o.is_empty(), "the shipped value, and one it cannot have, are not kept: {o:?}");
    let o: Own = serde_json::from_str(r#"{"rows":99,"next":0,"gone":4}"#).unwrap();
    assert_eq!((o.get(&ROWS), o.get(&NEXT)), (0, 0));
    assert_eq!(SPEED.words(12), "12 a second");
    assert_eq!((KEYS.words(1), DETAIL.words(0)), ("on".to_string(), "follows its size".to_string()));
  }
}
