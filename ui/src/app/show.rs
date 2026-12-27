//! The screensaver's visuals (ui/spec.html, Fullscreen and screensaver: `vis.show`). Those the
//! playing entry names come in turn, one or two at a time, each beside the universe where it
//! covers the fewest live cells, and go again; a pattern fitted into the window is fitted into what
//! they leave of it. One is taken up a few seconds before its turn, so that it comes with its
//! data, and is passed over where it has nothing to show. While one is there it moves a pixel now
//! and then: nothing the interface draws stays on the same pixels.

use egui::{pos2, vec2, Rect, Vec2};
use ghl::live::Pixels;

use super::{
  overlays::Ov,
  saver::SETTLE,
  view::ViewState,
  vis_eng::{CellsData, EventsData},
  vis_epoch::{EpochRecord, EPOCH_LAYER},
  vis_lanes::LanesData,
  vis_race::SesData,
  App,
};
use crate::{
  layout::{PanelBox, PanelId, Shown},
  settings::EntryView,
  vis::{LutData, ViewData, VisId, WordData},
};

/// When the first visual of an entry comes, in seconds from the entry's beginning: its name has
/// gone by then.
pub const FIRST: f64 = 8.0;
/// How long after one came the next comes.
pub const EVERY: f64 = 20.0;
/// How long one is there: for most of the time two are.
pub const STAYS: f64 = 38.0;
/// How long one takes to come, and to go.
pub const FADE: f64 = 1.0;
/// How long before its turn one is taken up: its data are asked for, and nothing of it is drawn.
const WINGS: f64 = 3.0;
/// How long one taken up may have nothing to show before it is passed over.
const WAITS: f64 = 5.0;
/// How long one that is there may have nothing to show before it goes: longer than the word the
/// visuals follow may stand still before another is picked ([`super::lively::STILL_FOR`]).
const LOST: f64 = 3.0;
/// How long the only one named stays away between two of its turns.
const PAUSE: f64 = 12.0;
/// None comes where the entry would end sooner than this after it.
const LEAST: f64 = 8.0;
/// None is taken up while the universe has shown nothing new for this long: its entry may end.
const QUIET: f64 = 2.0;
/// How many are there at a time.
const AT_ONCE: usize = 2;
/// How long one stands on the same pixels: it moves one of them along either axis in this time, the
/// two at different moments.
const DRIFT: f64 = 10.0;
/// The room between a visual and the pattern fitted beside it, and between two visuals.
const GAP: f32 = 24.0;
/// The largest share of the window's width, and of its height, that a band kept free for the
/// visuals beside a fitted pattern takes with the visual in it.
const BAND: Vec2 = vec2(0.26, 0.28);
/// The least a pattern fitted beside the visuals may be, of the size it has alone in the window.
const FITS: f64 = 0.6;
/// The side, in device pixels, of the squares the window is looked at in for live cells.
const SQUARE: usize = 8;

/// Where one may stand: the corners of the window and the middles of its sides, as shares of the
/// room there is, in the order they are taken where nothing else tells them apart.
const PLACES: [(f32, f32); 8] = [(1.0, 0.0), (0.0, 1.0), (0.0, 0.0), (1.0, 1.0), (0.0, 0.5), (1.0, 0.5), (0.5, 0.0), (0.5, 1.0)];

/// Where a visual stands: at which step of detail, and which of the [`PLACES`].
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stand {
  step: usize,
  place: usize,
  rect: Rect,
}

/// A visual's turn.
#[derive(Clone, Debug)]
pub struct Turn {
  pub vis: VisId,
  /// where it stands (`None`: it is drawn over the cells it is about, and has no place)
  stand: Option<Stand>,
  /// when it was taken up, and when it came (`None`: not yet)
  since: f64,
  pub came: Option<f64>,
  /// until when it is there
  until: f64,
  /// how far it has come, from 0 to 1
  there: f32,
  /// since when it has had nothing to show
  lost: Option<f64>,
}

impl Turn {
  /// How much of it is drawn: slowly begun and slowly ended.
  pub fn alpha(&self) -> f32 {
    self.there * self.there * (3.0 - 2.0 * self.there)
  }

  /// Its panel's rectangle at `now`: where it came, moved a device pixel at a time away from the
  /// window's edge.
  pub fn rect(&self, now: f64, scale: f32) -> Option<Rect> {
    let s = self.stand?;
    let t = self.came.map_or(0.0, |c| (now - c).max(0.0));
    let (px, py) = PLACES[s.place];
    let away = |share: f32| if share > 0.5 { -1.0 } else { 1.0 };
    let steps = |t: f64| (t / DRIFT).floor() as f32 / scale;
    Some(s.rect.translate(vec2(away(px) * steps(t + DRIFT / 2.0), away(py) * steps(t))))
  }
}

/// The visuals of the entry that plays.
#[derive(Clone, Debug, Default)]
pub struct Show {
  /// those the entry names, in its order
  pub names: Vec<VisId>,
  /// the cells the entry's view was fitted to, where it was
  fit: Option<ghl::Rect>,
  /// which of `names` is next, and when it comes
  next: usize,
  due: f64,
  /// how many have been passed over since the last that came
  passed: usize,
  pub turns: Vec<Turn>,
  /// the places of the last two, the newest first
  last: [Option<usize>; 2],
}

/// Where the window shows live cells.
enum Live {
  /// looked at in squares of [`SQUARE`] device pixels: how many of those above and left of each
  /// corner of theirs have one (`cols + 1` a row)
  Squares { cols: usize, rows: usize, sums: Vec<u32> },
  /// known only as the box of them all, in device pixels
  Box(Option<Rect>),
}

impl Live {
  /// The share of a rectangle, in device pixels, that live cells are in.
  fn share(&self, r: Rect) -> f32 {
    match self {
      Live::Squares { cols, rows, sums } => {
        let at = |v: f32, most: usize| ((v / SQUARE as f32).round().max(0.0) as usize).min(most);
        let (x0, x1, y0, y1) = (at(r.min.x, *cols), at(r.max.x, *cols), at(r.min.y, *rows), at(r.max.y, *rows));
        let of = |x: usize, y: usize| sums[y * (cols + 1) + x] as i64;
        let n = of(x1, y1) + of(x0, y0) - of(x1, y0) - of(x0, y1);
        n as f32 / ((x1 - x0) * (y1 - y0)).max(1) as f32
      }
      Live::Box(None) => 0.0,
      Live::Box(Some(b)) => {
        let i = b.intersect(r);
        if i.is_positive() {
          i.area() / r.area().max(1.0)
        } else {
          0.0
        }
      }
    }
  }
}

impl App {
  /// How much of a visual is drawn: all of it, but for one of the screensaver's that comes or goes.
  pub fn vis_alpha(&self, v: VisId) -> f32 {
    self.saver.as_ref().and_then(|s| s.show.turns.iter().find(|t| t.vis == v)).map_or(1.0, |t| t.alpha())
  }

  /// The panels of the screensaver's visuals, those taken up and not yet drawn among them.
  pub(super) fn show_boxes(&self) -> Vec<PanelBox> {
    let Some(s) = &self.saver else { return Vec::new() };
    let boxes = s.show.turns.iter().filter_map(|t| Some((t, t.stand?, t.rect(self.now, self.scale)?)));
    boxes.enumerate().map(|(z, (t, s, rect))| PanelBox { id: PanelId::Vis(t.vis), rect, shown: Shown::Open, step: s.step.min(self.held_step(t.vis)), z, middle: false }).collect()
  }

  /// The screensaver's visuals as they are drawn, from back to front, each with how much of it is.
  pub(super) fn show_drawn(&self) -> Vec<(PanelId, f32)> {
    self.show_boxes().iter().map(|p| (p.id, self.box_alpha(p))).filter(|p| p.1 > 0.0).collect()
  }

  fn box_alpha(&self, p: &PanelBox) -> f32 {
    match p.id {
      PanelId::Vis(v) => self.vis_alpha(v),
      _ => 1.0,
    }
  }

  /// How much of an overlay is drawn: all of it, but for one that is a visual of the screensaver's.
  pub(super) fn overlay_alpha(&self, ov: Ov) -> f32 {
    match ov {
      Ov::Nodes => self.vis_alpha(VisId::Quadtree),
      Ov::Outcomes => self.vis_alpha(VisId::Computed),
      Ov::Epoch => self.vis_alpha(VisId::Epoch),
      Ov::Cone => self.vis_alpha(VisId::LightCone),
      _ => 1.0,
    }
  }

  /// Where the chrome is that the instruments' glow comes from (no glow comes from cells): in the
  /// clean view, the screensaver's visuals.
  pub fn glow_rects(&self) -> Vec<Rect> {
    if !self.clean {
      return self.layout.chrome();
    }
    self.layout.there().iter().filter(|p| p.shown == Shown::Open && self.box_alpha(p) > 0.0).map(|p| p.rect).collect()
  }

  // ---- beside the universe --------------------------------------------------------------------------

  /// The room between the window's edge and a visual.
  fn show_margin(&self) -> f32 {
    (self.size.min_elem() / 30.0).clamp(16.0, 48.0).round()
  }

  /// The steps of detail a visual may have here, the largest first: none that takes more than a
  /// seventh of the window, or more than half of it either way.
  fn show_steps(&self, v: VisId) -> Vec<usize> {
    let w = self.size;
    let sizes = v.info().steps;
    (0..sizes.len()).rev().filter(|&i| sizes[i].x <= w.x / 2.0 && sizes[i].y <= w.y / 2.0 && sizes[i].x * sizes[i].y <= w.x * w.y / 7.0).collect()
  }

  /// What the screensaver's visuals leave of the window for the pattern its entry is fitted to: a
  /// band free at either side, or above and below, whichever leaves the pattern larger, as wide as
  /// the entry's visuals need; narrower for smaller steps of theirs where the pattern would be too
  /// small beside them. `None`: all of it, where they would leave too little in any case.
  pub(super) fn show_free(&self) -> Option<Rect> {
    let show = &self.saver.as_ref()?.show;
    let b = show.fit?;
    let named: Vec<VisId> = show.names.iter().copied().filter(|&v| !v.over_cells() && self.vis_disabled(v).is_none()).collect();
    let all = Rect::from_min_size(egui::Pos2::ZERO, self.size);
    let ((w, h), s) = (self.window_px(), self.scale as f64);
    let cells_a_px =
      |r: Rect| ViewState::fitting(b.x, b.y, b.w, b.h, w, h, (r.min.x as f64 * s, r.min.y as f64 * s, r.width() as f64 * s, r.height() as f64 * s)).scale.cells_per_px();
    let alone = cells_a_px(all);
    let beside = self.show_margin() + GAP;
    (0..crate::vis::STEPS).rev().find_map(|most| {
      // the room the visuals need along an axis, each at its largest step that a band may hold
      let need = |along: fn(Vec2) -> f32, limit: f32| -> Option<f32> {
        let of = |v: &VisId| self.show_steps(*v).into_iter().filter(|&i| i <= most).map(|i| along(v.info().steps[i])).find(|&d| d <= limit);
        named.iter().filter_map(of).reduce(f32::max)
      };
      let sides = need(|s| s.x, self.size.x * BAND.x).map(|d| all.shrink2(vec2(d + beside, 0.0)));
      let ends = need(|s| s.y, self.size.y * BAND.y).map(|d| all.shrink2(vec2(0.0, d + beside)));
      let best = [sides, ends].into_iter().flatten().map(|r| (cells_a_px(r), r)).reduce(|a, b| if b.0 < a.0 { b } else { a })?;
      (alone / best.0 >= FITS).then_some(best.1)
    })
  }

  /// Where the window shows live cells, in the frame it has.
  fn live_cells(&self) -> Live {
    let (frame, placed) = (self.session.frame(), self.placed());
    let ((w, h), v) = (self.window_px(), frame.view);
    let alive: Option<Box<dyn Fn(usize) -> bool + '_>> = match &frame.pixels {
      Pixels::Cells(c) if !c.is_empty() => Some(Box::new(|i| c.get(i).is_some_and(|&s| s != 0))),
      Pixels::Counts(c) | Pixels::Colours { live: c, .. } if !c.is_empty() => Some(Box::new(|i| c.get(i).is_some_and(|&n| n != 0))),
      _ => None,
    };
    let Some(alive) = alive.filter(|_| v.level == placed.view.level) else {
      // (a frame on the GPU, or one of another scale: the box of the live cells)
      let b = self.bbox.and_then(|b| b.0).map(|b| {
        let c = 1.0 / self.view.scale.cells_per_px();
        let (x0, y0) = self.view.pixel_of(w, h, b.x, b.y);
        let (x0, y0) = (x0 - c / 2.0, y0 - c / 2.0);
        Rect::from_min_max(pos2(x0 as f32, y0 as f32), pos2((x0 + b.w as f64 * c) as f32, (y0 + b.h as f64 * c) as f32))
      });
      return Live::Box(b);
    };
    let (cols, rows) = (w as usize / SQUARE, h as usize / SQUARE);
    let mut sums = vec![0u32; (cols + 1) * (rows + 1)];
    let from = |a: i64, b: i64| (a as i128 - b as i128).clamp(-(1 << 40), 1 << 40) as f64;
    let (dx, dy) = (from(placed.view.x, v.x), from(placed.view.y, v.y));
    for r in 0..rows {
      let mut row = 0;
      for c in 0..cols {
        // (one pixel of each square, another in each of its neighbours: a line of cells is met
        // whichever row of pixels it lies on)
        let (px, py) = (c * SQUARE + (r * 3) % SQUARE, r * SQUARE + (c * 5) % SQUARE);
        let x = ((px as f64 + 0.5 - placed.px0) / placed.cell_px).floor() + dx;
        let y = ((py as f64 + 0.5 - placed.py0) / placed.cell_px).floor() + dy;
        let inside = x >= 0.0 && y >= 0.0 && x < v.w as f64 && y < v.h as f64;
        row += (inside && alive(y as usize * v.w as usize + x as usize)) as u32;
        sums[(r + 1) * (cols + 1) + c + 1] = sums[r * (cols + 1) + c + 1] + row;
      }
    }
    Live::Squares { cols, rows, sums }
  }

  /// Where a visual stands best at one of `steps` (the largest first), beside `others`: over the
  /// fewest live cells, told apart in four levels; of places alike in that, at the larger step; and
  /// then not where one of the last two stood (`last`).
  fn show_stand(&self, v: VisId, steps: &[usize], others: &[Rect], last: &[Option<usize>; 2], live: &Live) -> Option<Stand> {
    let (m, s) = (self.show_margin(), self.scale);
    // (the least is the best: the level of live cells under it, the step's rank, how lately one stood
    // there, the share of live cells, the place)
    type Fit = (usize, usize, usize, f32, usize);
    let mut best: Option<(Fit, Stand)> = None;
    for (rank, &step) in steps.iter().enumerate() {
      let size = v.info().steps[step];
      let room = self.size - size - Vec2::splat(2.0 * m);
      if room.x < 0.0 || room.y < 0.0 {
        continue;
      }
      for (place, (px, py)) in PLACES.into_iter().enumerate() {
        // (on whole device pixels)
        let on = |v: f32| (v * s).round() / s;
        let rect = Rect::from_min_size(pos2(on(m + px * room.x), on(m + py * room.y)), size);
        if others.iter().any(|o| o.expand(GAP).intersects(rect)) {
          continue;
        }
        let over = live.share(Rect::from_min_max(pos2(rect.min.x * s, rect.min.y * s), pos2(rect.max.x * s, rect.max.y * s)));
        let level = [0.0, 0.01, 0.05].iter().filter(|&&l| over > l).count();
        let lately = last.iter().rev().position(|&l| l == Some(place)).map_or(0, |i| i + 1);
        let key: Fit = (level, rank, lately, over, place);
        if best.as_ref().is_none_or(|b| key < b.0) {
          best = Some((key, Stand { step, place, rect }));
        }
      }
    }
    best.map(|b| b.1)
  }

  // ---- the turns ------------------------------------------------------------------------------------

  /// Whether a visual has something to show now: its data are in, and hold more than the reason why
  /// there is nothing (another engine holds the state, the rule has no network, no race was run).
  pub fn shows_something(&self, v: VisId) -> bool {
    if v.over_cells() {
      let f = self.session.frame();
      let rec = f.layers.iter().find(|l| l.name == EPOCH_LAYER).and_then(|l| l.data::<EpochRecord>());
      return rec.is_some_and(|r| r.why.is_none() && r.recorded() > 0);
    }
    let (Some(got), also) = self.shown_of(v) else { return false };
    let d = &got.data;
    let word = || d.downcast_ref::<WordData>().is_some_and(|d| d.why.is_none() && d.now.iter().any(|&s| s != 0));
    let session = |holds: fn(&SesData) -> bool| d.downcast_ref::<SesData>().is_some_and(holds);
    match v {
      VisId::Network | VisId::GateRows | VisId::Word | VisId::BitPlanes | VisId::Paths => word(),
      VisId::Transitions => word() && self.visuals.taken.as_ref().is_some_and(|t| t.table.is_some()),
      VisId::TableLoads => word() && also.and_then(|g| g.data.downcast_ref::<LutData>()).is_some_and(|d| d.why.is_none()),
      VisId::Gate | VisId::WireShare => d.downcast_ref::<ViewData>().is_some_and(|d| d.why.is_none()),
      VisId::Strips | VisId::Tiles => d.downcast_ref::<CellsData>().is_some_and(|d| d.why.is_none() && !d.tiles.is_empty()),
      VisId::Selection => d.downcast_ref::<CellsData>().is_some_and(|d| d.sel.is_some()),
      VisId::Events => d.downcast_ref::<EventsData>().is_some_and(|d| d.why.is_none()),
      VisId::Lanes => d.downcast_ref::<LanesData>().is_some_and(|d| d.why.is_none()),
      VisId::Holder => session(|d| d.log.points.len() > 1),
      VisId::Races => session(|d| !d.log.races.is_empty()),
      VisId::Film => session(|d| d.film.newest().is_some()),
      // (a timing asked for by hand)
      VisId::RunLengths => session(|d| d.lengths.is_some()),
      VisId::Cost => d.downcast_ref::<LutData>().is_some_and(|d| d.why.is_none()),
      VisId::GpuCost => d.downcast_ref::<super::vis_results::EpochCost>().is_some_and(|d| d.why.is_none()),
      // (the paper's measurements, there whatever runs)
      VisId::Compilation | VisId::Universes | VisId::WhyFloor | VisId::Suite | VisId::XlRatio | VisId::XlRate => true,
      // drawn over the cells (above), or not drawn yet
      VisId::Quadtree | VisId::Computed | VisId::Epoch | VisId::LightCone | VisId::Machine => false,
      VisId::MemoEntry => d.downcast_ref::<super::vis_memo::NodeData>().is_some_and(|d| d.why.is_none() && !d.empty),
      VisId::MemoTable => d.downcast_ref::<super::vis_memo::TableData>().is_some_and(|d| d.why.is_none()),
      VisId::Learning | VisId::Waves => d.downcast_ref::<super::vis_memo::StepData>().is_some_and(|d| d.why.is_none()),
      // (its windows are what the step computed)
      VisId::Floor => d.downcast_ref::<super::vis_memo::StepData>().is_some_and(|d| d.why.is_none() && d.totals()[3] > 0),
    }
  }

  /// The next one named that could come: not there already, drawn for this rule on this machine, and
  /// with a place; one drawn over the cells, where its overlay is not on as it is.
  fn show_next(&self, show: &Show) -> Option<(usize, Turn)> {
    let others: Vec<Rect> = show.turns.iter().filter_map(|t| t.rect(self.now, self.scale)).collect();
    let mut live = None;
    (0..show.names.len()).map(|k| (show.next + k) % show.names.len()).find_map(|i| {
      let vis = show.names[i];
      if show.turns.iter().any(|t| t.vis == vis) || self.vis_disabled(vis).is_some() {
        return None;
      }
      let stand = match Ov::over_cells(PanelId::Vis(vis)) {
        Some(ov) if self.overlays.on(ov) => return None,
        Some(_) => None,
        None => Some(self.show_stand(vis, &self.show_steps(vis), &others, &show.last, live.get_or_insert_with(|| self.live_cells()))?),
      };
      Some((i, Turn { vis, stand, since: self.now, came: None, until: f64::INFINITY, there: 0.0, lost: None }))
    })
  }

  /// The visuals of an entry begun: those it names, the first a while after its name has gone. Its
  /// view is fitted to `fit` (`None`: a view kept), beside them.
  pub(super) fn show_begun(&mut self, names: Vec<VisId>, fit: Option<ghl::Rect>) {
    self.show_over();
    if let Some(s) = &mut self.saver {
      s.show = Show { names, fit, due: self.now + FIRST, ..Default::default() };
    }
    self.relayout();
  }

  /// Nothing more of the screensaver's visuals, at once: the entry is over, or a person sends them
  /// away.
  pub(super) fn show_over(&mut self) {
    let Some(show) = self.saver.as_mut().map(|s| std::mem::take(&mut s.show)) else { return };
    self.show_taken_off(&show.turns);
    self.relayout();
  }

  /// The overlays of turns that are over, off again.
  pub(super) fn show_taken_off(&mut self, turns: &[Turn]) {
    for t in turns {
      if let Some(ov) = Ov::over_cells(PanelId::Vis(t.vis)) {
        self.overlay_off(ov);
      }
    }
  }

  /// The window was sized while the screensaver plays: its pattern fitted anew, and its visuals
  /// placed anew beside it.
  pub(super) fn show_resized(&mut self) {
    let Some(s) = self.saver.as_ref().filter(|s| s.applied) else { return };
    if let Some(b) = s.show.fit {
      let now = self.bbox.and_then(|b| b.0).filter(|_| s.entry().view == EntryView::Following);
      self.fit_now(Some(now.unwrap_or(b)));
    }
    let Some(mut show) = self.saver.as_mut().map(|s| std::mem::take(&mut s.show)) else { return };
    let live = self.live_cells();
    let mut others = Vec::new();
    show.turns.retain_mut(|t| {
      if t.stand.is_none() {
        return true;
      }
      t.stand = self.show_stand(t.vis, &self.show_steps(t.vis), &others, &[None; 2], &live);
      others.extend(t.rect(self.now, self.scale));
      // (a window too small for it)
      t.stand.is_some()
    });
    if let Some(s) = &mut self.saver {
      s.show = show;
    }
    self.relayout();
  }

  /// Every frame of an entry that plays, `dt` seconds after the last: who comes, who goes, and how
  /// far each has. `ends`, when the entry's minutes are over.
  pub(super) fn show_tick(&mut self, dt: f64, ends: f64) {
    let Some(s) = self.saver.as_mut().filter(|s| s.applied && !s.show.names.is_empty()) else { return };
    let (now, last_new) = (self.now, s.last_new);
    let mut show = std::mem::take(&mut s.show);

    // the one taken up comes when it is its time and it has something to show
    let mut came = None;
    if let Some(k) = show.turns.iter().position(|t| t.came.is_none()) {
      let (vis, stand, since) = (show.turns[k].vis, show.turns[k].stand, show.turns[k].since);
      if now >= show.due && self.shows_something(vis) {
        // (where it stands best now: the universe went on since it was taken up)
        let others: Vec<Rect> = show.turns.iter().filter(|t| t.vis != vis).filter_map(|t| t.rect(now, self.scale)).collect();
        let stand = stand.map(|s| self.show_stand(vis, &[s.step], &others, &show.last, &self.live_cells()).unwrap_or(s));
        let t = &mut show.turns[k];
        (t.stand, t.came, t.until) = (stand, Some(now), now + STAYS);
        if let Some(s) = stand {
          show.last = [Some(s.place), show.last[0]];
        }
        (show.due, show.passed) = (now + EVERY, 0);
        came = Some(vis);
      } else if now - since > WAITS {
        let t = show.turns.remove(k);
        self.show_taken_off(&[t]);
        show.passed += 1;
        if show.passed >= show.names.len() {
          // (none of them has: the universe is alone for a while)
          (show.due, show.passed) = (now + EVERY, 0);
        }
      }
    }

    // each of those there comes on, or goes: at its time, with the entry, or where it has lost what
    // it showed
    let entry_goes = now >= ends - FADE || now >= last_new + SETTLE - FADE;
    let mut fading = false;
    let (mut there, mut gone) = (Vec::new(), Vec::new());
    for mut t in show.turns {
      if t.came.is_some() {
        t.lost = if self.shows_something(t.vis) { None } else { t.lost.or(Some(now)) };
        let stays = !entry_goes && now < t.until - FADE && t.lost.is_none_or(|l| now - l < LOST);
        let was = t.there;
        t.there = (t.there + (dt / FADE) as f32 * if stays { 1.0 } else { -1.0 }).clamp(0.0, 1.0);
        fading |= t.there != was;
        // (one drawn over the cells may be turned off by its key)
        let off = Ov::over_cells(PanelId::Vis(t.vis)).is_some_and(|ov| !self.overlays.on(ov));
        if (!stays && t.there == 0.0) || off {
          gone.push(t);
          continue;
        }
      }
      there.push(t);
    }
    show.turns = there;
    self.show_taken_off(&gone);

    // the next one is taken up in time for its turn
    let waiting = show.turns.iter().any(|t| t.came.is_none());
    if !waiting && show.turns.len() < AT_ONCE && now >= show.due - WINGS && now - last_new <= QUIET && now.max(show.due) + LEAST <= ends {
      match self.show_next(&show) {
        Some((i, t)) => {
          if let Some(ov) = Ov::over_cells(PanelId::Vis(t.vis)) {
            self.overlay_on(ov);
          }
          show.next = i + 1;
          show.turns.push(t);
        }
        // (all that could come are there: the only one named comes again after a while)
        None => show.due = show.turns.iter().map(|t| t.until).fold(now, f64::max) + PAUSE,
      }
    }

    if let Some(s) = &mut self.saver {
      s.show = show;
      if let (Some(v), Some(p)) = (came, s.played.last_mut()) {
        p.shown.push(v);
      }
    }
    // (one came or went, or moved its pixel)
    if self.layout.clean.as_ref() != Some(&self.show_boxes()) {
      self.relayout();
    }
    self.chrome_dirty |= fading;
  }
}
