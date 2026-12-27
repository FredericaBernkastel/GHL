//! Opening the visuals (ui/spec.html, Visuals, in general): by name from the finder (F F,
//! `vis.open`), by their lamps in the console (`vis.lamps`), a board of them under a digit (F 1 to
//! 9, `vis.boards`), and every one closed (F 0). A visual that cannot be shown for the universe
//! open, or on this machine, says why in its row and at its lamp, and cannot be chosen.

use std::collections::BTreeMap;

use egui::{pos2, Rect};

use super::{overlays::Ov, pages, palette, App, Message, PaletteRow, Refusal};
use crate::{
  board::{vis_board, BoardVis, PanelId, Place, Shown, VisBoard, VIS_BOARDS},
  keys::Group,
  layout::{pack, STRIP},
  vis::VisId,
};

/// A visual as the console's drawing has its lamp: its item, what it shows and its pictogram, and
/// the visual the program draws for it (`None`: none yet).
#[derive(Clone, Debug)]
pub struct Catalogued {
  pub item: &'static str,
  pub vis: Option<VisId>,
  /// the spec's title of it: what it shows
  pub title: &'static str,
  pub svg: &'static str,
}

/// Every visual, in the order the console has their lamps, each once by its own item (the console
/// has a lamp for the rule's network by itself as well, which the network lit by a word draws).
pub fn catalogue() -> Vec<Catalogued> {
  crate::compose::kit::hive()
    .lamps
    .iter()
    .filter(|l| l.of == crate::compose::kit::LampOf::Visual)
    .map(|l| Catalogued { item: &l.key, vis: VisId::of_item(&l.key), title: &l.title, svg: &l.svg })
    .filter(|c| c.vis.is_none_or(|v| v.item() == c.item))
    .collect()
}

/// What the finder's rows say of a visual: its name, and what it shows ("Quadtree: see the
/// universe as the quadtree holds it").
fn row_words(c: &Catalogued) -> String {
  let mut t = c.title.chars();
  let lower = t.next().map_or(String::new(), |f| f.to_lowercase().chain(t).collect());
  match c.vis {
    Some(v) => format!("{}: {lower}", v.name()),
    None => c.title.to_string(),
  }
}

/// How many visuals, in words: "1 visual", "3 visuals".
fn count(n: usize) -> String {
  format!("{n} visual{}", if n == 1 { "" } else { "s" })
}

/// Names as a sentence has them: "Network, Gate rows and Word".
pub(super) fn names(v: &[VisId]) -> String {
  match v {
    [] => String::new(),
    [a] => a.name().to_string(),
    [a @ .., b] => format!("{} and {}", a.iter().map(|v| v.name()).collect::<Vec<_>>().join(", "), b.name()),
  }
}

/// A board as its tile shows it (`vis.boards`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoardTile {
  /// what it is called: one shipped has a name
  pub name: Option<String>,
  /// its visuals by name, and as a sentence has them: nothing under a digit that keeps none
  pub each: Vec<&'static str>,
  pub of: String,
  /// it is the one shown
  pub on: bool,
}

/// The visuals a text names, as an entry of the screensaver's playlist does (`vis.show`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Named {
  /// each once, in the text's order, a board's in the board's own
  pub of: Vec<VisId>,
  /// the text with each name in full
  pub text: String,
  /// the names in it that are none, each with why
  pub unknown: Vec<(String, String)>,
}

/// The visuals `text` names: names set apart by commas (or "and"), each a visual's, or a board's:
/// `board 3`, `kept` or as shipped, or one as shipped by its own name (`plain cells`). Capitals,
/// spaces and hyphens are as one likes, and as much of a name is enough as no other begins with.
pub fn visuals_named(kept: &BTreeMap<u8, VisBoard>, text: &str) -> Named {
  enum Of {
    Vis(VisId),
    Board(u8, VisBoard),
  }
  // a name by its letters and digits alone, a board's without its article
  let plain = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
  let short = |t: &str| {
    let t = plain(t);
    t.strip_prefix("the").map(str::to_string).unwrap_or(t)
  };
  let visuals = || crate::vis::ALL.iter().map(|i| i.id);
  let boards = || (1..=VIS_BOARDS as u8).filter_map(|d| vis_board(kept, d).map(|b| (d, b)));
  let of = |name: &str| -> Result<Of, String> {
    let (p, s) = (plain(name), short(name));
    if let Some(d) = p.strip_prefix("board").and_then(|d| d.parse::<u8>().ok()) {
      return vis_board(kept, d).map(|b| Of::Board(d, b)).ok_or_else(|| format!("nothing is kept as board {d}"));
    }
    if let Some(v) = visuals().find(|v| plain(v.name()) == p) {
      return Ok(Of::Vis(v));
    }
    let called = |b: &VisBoard| b.name.as_deref().map(short).unwrap_or_default();
    if let Some((d, b)) = boards().find(|(_, b)| called(b) == s) {
      return Ok(Of::Board(d, b));
    }
    let begun: Vec<VisId> = visuals().filter(|v| plain(v.name()).starts_with(&p)).collect();
    match (begun.as_slice(), boards().find(|(_, b)| called(b).starts_with(&s))) {
      ([v], None) => Ok(Of::Vis(*v)),
      ([], Some((d, b))) => Ok(Of::Board(d, b)),
      ([], None) => Err("no visual or board has that name".into()),
      ([v], Some((d, b))) => Err(format!("{} begins so, and board {d}, {}", v.name(), b.name.unwrap_or_default())),
      (v, _) => Err(format!("{} begin so", names(v))),
    }
  };
  let mut out = Named::default();
  let mut full: Vec<String> = Vec::new();
  for part in text.split([',', ';']).flat_map(|p| p.split(" and ")).map(str::trim).filter(|p| !matches!(plain(p).as_str(), "" | "none")) {
    let (name, more) = match of(part) {
      Ok(Of::Vis(v)) => (v.name().to_string(), vec![v]),
      Ok(Of::Board(d, b)) => (format!("board {d}"), b.visuals.iter().map(|v| v.vis).collect()),
      Err(why) => {
        out.unknown.push((part.to_string(), why));
        continue;
      }
    };
    if !full.contains(&name) {
      full.push(name);
    }
    for v in more {
      if !out.of.contains(&v) {
        out.of.push(v);
      }
    }
  }
  out.text = full.join(", ");
  out
}

/// What an overlay or a visual shows can need of the rule or the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
  /// the events: a rule without a gate network
  Events,
  /// the tiles of plain cells: a rule with one
  Tiles,
  /// the GPU's engines
  Gpu,
}

impl Needs {
  /// Why it is not to be had: for a rule with a gate network or without (`net`), with the GPU's
  /// engines as they stand. (Kernels being compiled are to come: nothing is missing.)
  pub fn missing(self, net: bool, gpu: &ghl::live::GpuState) -> Option<String> {
    match self {
      Needs::Events if net => Some("the rule has a gate network, and the events step only rules without one".into()),
      Needs::Tiles if !net => Some("the rule has no gate network: its plain cells are stepped by events, with no tiles".into()),
      Needs::Gpu => match gpu {
        ghl::live::GpuState::Failed(why) => Some(format!("no GPU engines here: {why}")),
        _ => None,
      },
      _ => None,
    }
  }
}

impl App {
  /// Whether a visual is open: its panel on the screen or in a window of its own, or its overlay
  /// on.
  pub fn vis_on(&self, v: VisId) -> bool {
    self.is_open(PanelId::Vis(v))
  }

  /// Whether a panel, a visual's or one of the window's own, is open: on the screen or in a window of its own; or for
  /// a visual drawn over the cells, its overlay on.
  pub fn is_open(&self, id: PanelId) -> bool {
    match Ov::over_cells(id) {
      Some(ov) => self.overlays.on(ov),
      None => self.layout.panel(id).is_some_and(|p| p.shown.on_screen() || p.shown == Shown::Undocked),
    }
  }

  /// The visuals open, in the drawings' order.
  pub fn visuals_on(&self) -> Vec<VisId> {
    crate::vis::ALL.iter().map(|i| i.id).filter(|&v| self.vis_on(v)).collect()
  }

  /// The visuals `text` names ([`visuals_named`]), its boards those kept here.
  pub fn visuals_named(&self, text: &str) -> Named {
    visuals_named(&self.settings.vis.boards, text)
  }

  /// What the settings' page says under an entry's visuals: which take turns, and what of the text
  /// names none (`vis.show`).
  pub(super) fn show_words(&self, text: &str) -> String {
    let n = self.visuals_named(text);
    let mut words = Vec::new();
    if n.of.is_empty() && n.unknown.is_empty() {
      words.push("Those that come and go beside it, one or two at a time: visuals by name, or a board of them (board 3)".to_string());
    }
    // (a visual the program does not draw comes nowhere; what has nothing to show is passed over)
    let (drawn, not): (Vec<VisId>, Vec<VisId>) = n.of.iter().partition(|v| super::visuals::fetches(**v) || v.over_cells());
    if !drawn.is_empty() {
      words.push(format!("Beside it, one or two at a time: {}", names(&drawn)));
    }
    if !not.is_empty() {
      words.push(format!("Not drawn by the program yet: {}", names(&not)));
    }
    if drawn.contains(&VisId::RunLengths) {
      words.push("Run lengths shows only a timing asked for by hand, and is passed over".into());
    }
    words.join(". ")
  }

  /// Which of the visuals `text` names are none, and why.
  pub(super) fn show_wrong(&self, text: &str) -> Option<String> {
    let n = self.visuals_named(text);
    (!n.unknown.is_empty()).then(|| n.unknown.iter().map(|(p, why)| format!("{p}: {why}")).collect::<Vec<_>>().join("; "))
  }

  /// Why a visual cannot be shown for this universe, or on this machine, at all (ui/spec.html,
  /// Overlays: a lamp is disabled where its thing cannot be shown at all; not where it only shows
  /// nothing at this moment, which it says itself).
  pub fn vis_disabled(&self, v: VisId) -> Option<String> {
    if !super::visuals::fetches(v) && !v.over_cells() {
      return Some("the program does not draw it yet".into());
    }
    let needs = match v {
      VisId::Events => Needs::Events,
      VisId::Strips | VisId::Tiles => Needs::Tiles,
      VisId::Epoch | VisId::LightCone | VisId::Lanes => Needs::Gpu,
      _ => return None,
    };
    needs.missing(self.doc.rule.network().is_some(), &self.session.status().gpu)
  }

  /// The finder's rows (F F): every visual by name and what it shows, with its pictogram, those
  /// open named so; the words typed narrow them, a name found before what it shows. One that
  /// cannot be shown says why.
  pub fn visual_rows(&self, text: &str) -> Vec<PaletteRow> {
    let t = text.trim();
    let mut rows: Vec<(u32, usize, PaletteRow)> = Vec::new();
    for (i, c) in catalogue().into_iter().enumerate() {
      // (one that is no visual's: a timing begun, or the one in flight stopped)
      let again = c.item == super::vis_results::AGAIN;
      let name = if again { "As the benchmark" } else { c.vis.map_or("", |v| v.name()) };
      let by_name = if name.is_empty() { None } else { palette::score(t, name) };
      let by_title = palette::score(t, c.title).map(|s| s + 5);
      let Some(s) = by_name.into_iter().chain(by_title).min() else { continue };
      let on = c.vis.is_some_and(|v| self.vis_on(v));
      let enabled = match c.vis {
        // (an open one can always be closed)
        Some(_) if on => Ok(()),
        Some(v) => self.vis_disabled(v).map_or(Ok(()), Err),
        None if again => Ok(()),
        None => Err("the program does not draw it yet".into()),
      };
      let timing = again && self.timing_as_benchmark();
      rows.push((
        if t.is_empty() { 0 } else { s },
        i,
        PaletteRow {
          svg: Some((c.item, c.svg)),
          ..PaletteRow::new(if again { format!("{name}: {}", row_words(&c)) } else { row_words(&c) })
            .tag(if timing { Some("timing: Enter stops it".to_string()) } else { on.then(|| "open".to_string()) })
            .gives(c.item)
            .if_so(enabled)
        },
      ));
    }
    rows.sort_by_key(|(s, i, _)| (*s, *i));
    rows.into_iter().map(|r| r.2).collect()
  }

  /// A visual opened, or closed where it is open (the finder's Enter, a lamp's click): one that
  /// cannot be shown is refused with why, and one that another covers is shown.
  pub fn toggle_visual(&mut self, v: VisId) -> bool {
    self.chrome_dirty = true;
    if self.vis_on(v) && !self.hidden(PanelId::Vis(v)) {
      self.close_panel(PanelId::Vis(v));
      return true;
    }
    if let Some(why) = self.vis_disabled(v) {
      self.refuse_visual(Some(v), why);
      return false;
    }
    self.open_panel(PanelId::Vis(v));
    true
  }

  /// A visual not opened, with why, and what to do instead (`None`: one the program does not draw).
  pub(super) fn refuse_visual(&mut self, v: Option<VisId>, why: String) {
    let next = match v {
      Some(VisId::Events) => "Open a pattern of a rule without a gate network (a turmite, a loop)",
      Some(VisId::Strips | VisId::Tiles) => "Events shows what such a rule's plain cells step",
      _ => "The finder [vis.find] lists every visual",
    };
    let asked = format!("Not opened: {}", v.map_or("the visual", |v| v.name()));
    self.refuse(Refusal::Unavailable { asked, why, next: next.into() });
  }

  /// Every visual closed, those drawn over the cells turned off (F 0).
  pub(super) fn close_visuals(&mut self) -> bool {
    let on = self.visuals_on();
    for &v in &on {
      self.close_panel(PanelId::Vis(v));
    }
    self.message = Some(Message::Note(super::About::Visuals, match on.len() {
      0 => "No visual is open.".into(),
      n => format!("{} closed: {}.", count(n), names(&on)),
    }));
    true
  }

  /// F and a digit: the board under it brought back, its visuals in their places and the rest
  /// closed; under a digit with no board, the visuals open are kept there.
  pub fn show_board(&mut self, d: u8) -> bool {
    let Some(b) = vis_board(&self.settings.vis.boards, d) else {
      let on = self.visuals_on();
      if on.is_empty() {
        self.refuse(Refusal::Unavailable {
          asked: format!("Board {d} not shown"),
          why: "nothing is kept under it, and no visual is open to keep".into(),
          next: format!("Open some [vis.find], then {} keeps them there", Group::Visuals.digit(d.into())),
        });
        return false;
      }
      self.keep_board(d);
      self.message = Some(Message::Note(super::About::Kept, format!("Kept as board {d}: {}. {} brings them back.", names(&on), Group::Visuals.digit(d.into()))));
      return true;
    };
    let named = b.name.clone().map_or(String::new(), |n| format!(", {n}"));
    if b.visuals.is_empty() {
      self.refuse(Refusal::Unavailable {
        asked: format!("Board {d}{named} not shown"),
        why: "the program does not draw its visuals yet".into(),
        next: "The finder [vis.find] lists every visual".into(),
      });
      return false;
    }
    let on_board = |v: VisId| b.visuals.iter().any(|e| e.vis == v);
    self.board_last = Some(d);
    // (a board is of visuals in their places: none has the middle)
    self.settings.board.middle = None;
    for v in self.visuals_on() {
      if !on_board(v) {
        self.close_panel(PanelId::Vis(v));
      }
    }
    let (mut shown, mut left) = (Vec::new(), Vec::new());
    // what stands beside them: the panels that are no visuals, and those of the board with a place
    let mut taken: Vec<Rect> = self.layout.panels.iter().filter(|p| p.shown.in_place() && !matches!(p.id, PanelId::Vis(_))).map(|p| p.rect).collect();
    let mut packed = Vec::new();
    for e in &b.visuals {
      if !self.vis_on(e.vis) {
        if let Some(why) = self.vis_disabled(e.vis) {
          left.push((e.vis, why));
          continue;
        }
      }
      shown.push(e.vis);
      if let Some(ov) = Ov::over_cells(PanelId::Vis(e.vis)) {
        self.overlay_on(ov);
        continue;
      }
      match e.place {
        Some(p) => {
          self.settings.board.panel_mut(PanelId::Vis(e.vis)).place = p;
          taken.push(p.rect(self.size));
        }
        None => packed.push(e.vis),
      }
    }
    let area = Rect::from_min_max(pos2(0.0, STRIP), pos2(self.size.x, self.size.y));
    let sizes: Vec<_> = packed.iter().map(|v| vec![v.info().steps[1], v.info().steps[0]]).collect();
    for (v, r) in packed.iter().zip(pack(area, &taken, &sizes)) {
      let id = PanelId::Vis(*v);
      // (with no room beside them, where a visual opened by name stands)
      let r = r.unwrap_or_else(|| id.shipped().rect(self.size));
      self.settings.board.panel_mut(id).place = Place::of(r, self.size);
    }
    for e in b.visuals.iter().filter(|e| shown.contains(&e.vis) && !e.vis.over_cells()) {
      let id = PanelId::Vis(e.vis);
      self.settings.board.open(id);
      let p = self.settings.board.panel_mut(id);
      p.shown = if e.max { Shown::Max } else { Shown::Open };
      // (a board kept says what each was locked on, and which followed; one as shipped does not)
      if e.place.is_some() {
        (p.lock, p.paper) = (e.lock, e.paper);
      }
    }
    // (over a small window one panel is open at a time)
    self.settings.board.called = shown.iter().copied().find(|v| !v.over_cells()).map(PanelId::Vis);
    self.relayout();
    self.keep_touching_links();
    let mut words = format!("Board {d}{named}: {}.", if shown.is_empty() { "none of its visuals".to_string() } else { names(&shown) });
    for (v, why) in &left {
      words += &format!(" Not {}: {why}.", v.name());
    }
    self.message = Some(Message::Note(super::About::Visuals, words));
    self.chrome_dirty = true;
    true
  }

  /// The digit of the board that is shown: of those whose visuals are all open, but for any that cannot be shown for this universe, the one of the
  /// most visuals, and of several as large the one asked for last.
  pub fn board_shown(&self) -> Option<u8> {
    let on = self.visuals_on();
    let all_of = |d: u8| {
      let b = vis_board(&self.settings.vis.boards, d)?;
      let can: Vec<VisId> = b.visuals.iter().map(|e| e.vis).filter(|v| on.contains(v) || self.vis_disabled(*v).is_none()).collect();
      (!can.is_empty() && can.iter().all(|v| on.contains(v))).then_some(can.len())
    };
    (1..=VIS_BOARDS as u8).filter_map(|d| Some((all_of(d)?, self.board_last == Some(d), std::cmp::Reverse(d)))).max().map(|m| m.2 .0)
  }

  /// The boards as their panel shows them, a tile a digit.
  pub(super) fn board_tiles(&self) -> Vec<BoardTile> {
    let shown = self.board_shown();
    let tile = |d: u8| {
      let b = vis_board(&self.settings.vis.boards, d).unwrap_or(VisBoard { name: None, visuals: Vec::new() });
      let of: Vec<VisId> = b.visuals.iter().map(|e| e.vis).collect();
      BoardTile { name: b.name, each: of.iter().map(|v| v.name()).collect(), of: names(&of), on: shown == Some(d) }
    };
    (1..=VIS_BOARDS as u8).map(tile).collect()
  }

  /// The visuals open kept as the board under `d`, in place of what it held, each where it stands.
  pub fn keep_board(&mut self, d: u8) {
    if !(1..=VIS_BOARDS as u8).contains(&d) {
      return;
    }
    let visuals = self
      .visuals_on()
      .into_iter()
      .map(|v| {
        let id = PanelId::Vis(v);
        let p = self.settings.board.panel(id);
        BoardVis { vis: v, place: (!v.over_cells()).then_some(p.place), max: p.shown == Shown::Max, lock: self.lock_of(v), paper: p.paper }
      })
      .collect();
    self.board_last = Some(d);
    self.settings.vis.boards.insert(d, VisBoard { name: None, visuals });
    self.chrome_dirty = true;
  }

  /// The visuals' section of the settings: the boards under the digits, each kept over what it
  /// holds with a press, and all put back as shipped.
  pub fn boards_page(&self) -> Vec<pages::Setting> {
    use pages::{Field, Setting};
    let kept = &self.settings.vis.boards;
    let open = !self.visuals_on().is_empty();
    let mut v = Vec::new();
    for d in 1..=VIS_BOARDS as u8 {
      let own = kept.contains_key(&d);
      let key = Group::Visuals.digit(d.into());
      let about = match vis_board(kept, d) {
        Some(b) => {
          let of: Vec<VisId> = b.visuals.iter().map(|e| e.vis).collect();
          let what = match (&b.name, of.is_empty()) {
            (Some(n), true) => format!("{n}: its visuals come later"),
            (Some(n), false) => format!("{n}: {}", names(&of)),
            (None, _) => names(&of),
          };
          format!("{what}. {key} brings it back; pressed, it holds the visuals open now{}", if own { "" } else { " (as shipped)" })
        }
        None => format!("Nothing yet. Pressed, it holds the visuals open now; {key} brings them back"),
      };
      v.push(Setting::new(format!("Board {d}"), about, Field::Button).press("Keep those open").unless((!open).then_some("no visual is open to keep")));
    }
    let any = !kept.is_empty();
    v.push(
      Setting::new("The boards as shipped", "Every board kept in place of a shipped one, or under an empty digit, given up", Field::Button)
        .press("Put them back")
        .unless((!any).then_some("they are as shipped")),
    );
    v
  }

  /// A row of the visuals' section pressed.
  pub fn set_boards_page(&mut self, i: usize, v: pages::Value) {
    if v != pages::Value::Press {
      return;
    }
    if i < VIS_BOARDS {
      self.keep_board(i as u8 + 1);
    } else {
      self.settings.vis.boards.clear();
    }
    self.chrome_dirty = true;
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_catalogue_has_every_visual_the_program_draws_once_and_what_each_shows() {
    let c = catalogue();
    for i in &crate::vis::ALL {
      assert_eq!(c.iter().filter(|e| e.vis == Some(i.id)).count(), 1, "{} once", i.item);
    }
    for e in &c {
      assert!(!e.title.is_empty() && e.svg.starts_with("<svg"), "{}: what it shows, with its pictogram", e.item);
    }
    let q = c.iter().find(|e| e.vis == Some(VisId::Quadtree)).expect("the quadtree");
    assert_eq!(row_words(q), "Quadtree: see the universe as the quadtree holds it");
  }

  #[test]
  fn what_a_visual_needs_is_said_where_it_is_missing_and_only_there() {
    use ghl::live::GpuState;
    let ready = GpuState::Ready { seconds: 1.0 };
    // the events step the rules without a network, the tiles those with one
    assert!(Needs::Events.missing(true, &ready).is_some_and(|w| w.contains("gate network")) && Needs::Events.missing(false, &ready).is_none());
    assert!(Needs::Tiles.missing(false, &ready).is_some_and(|w| w.contains("no gate network")) && Needs::Tiles.missing(true, &ready).is_none());
    // the GPU's engines: missing once they failed, with their reason; while their kernels are
    // compiled they are to come
    let failed = GpuState::Failed("no adapter".into());
    assert_eq!(Needs::Gpu.missing(true, &failed).as_deref(), Some("no GPU engines here: no adapter"));
    for g in [GpuState::None, GpuState::Compiling, ready] {
      assert_eq!(Needs::Gpu.missing(true, &g), None, "{g:?}");
    }
    // and a failed GPU takes nothing from the processor's own
    assert!(Needs::Tiles.missing(true, &failed).is_none() && Needs::Events.missing(false, &failed).is_none());
  }

  #[test]
  fn names_read_as_a_sentence() {
    assert_eq!(names(&[VisId::Lanes]), "Lanes");
    assert_eq!(names(&[VisId::Network, VisId::GateRows, VisId::Word]), "Network, Gate rows and Word");
    assert_eq!((count(1), count(4)), ("1 visual".to_string(), "4 visuals".to_string()));
  }
}
