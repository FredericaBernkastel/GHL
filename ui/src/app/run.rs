//! Time and place: the transport's actions (ui/spec.html, Transport) and the viewport's (Viewport),
//! with held arrows, following and the hint of where an empty view's pattern is.

use super::{empty::Lost, *};
use crate::nodata::NoData;

/// How long an arrow is held before it moves by time.
const HOLD: f64 = 0.25;
/// A held arrow moves the view a viewport's width a second.
const PAN_WIDTHS_PER_S: f64 = 1.0;
/// A held arrow moves the cell cursor this many cells a second.
const CURSOR_CELLS_PER_S: f64 = 30.0;
/// How often the box of the live cells is asked for while the universe plays.
pub(super) const BBOX_EVERY: f64 = 0.25;
/// The longest between two times where the GPU's grid holds the run and the box stays where it is, in
/// seconds ([`BoxPace`]).
const BBOX_LONGEST: f64 = 8.0;
/// The least time between two cells of a moving pointer's, for those who follow it, and between two
/// reads of the state under it, in seconds.
const POINT_EVERY: f64 = 0.012;
const UNDER_EVERY: f64 = 0.05;
const _: () = assert!(HOLD < super::rest::ATTENTION && UNDER_EVERY < super::rest::ATTENTION && POINT_EVERY < super::rest::ATTENTION);
/// The highest rung of the ladder: 2^62 generations a second.
const TOP_RUNG: i32 = 62;

/// The live place nearest to `mid` of those `alive` within `across` and `down`: looked for a row at a time from the
/// middle out, each from its middle out, and no further than the nearest found.
fn nearest_live(alive: impl Fn(i64, i64) -> bool, across: std::ops::Range<i64>, down: std::ops::Range<i64>, mid: (i64, i64)) -> Option<(i64, i64)> {
  let far = |r: &std::ops::Range<i64>, m: i64| (m - r.start).max(r.end - 1 - m);
  let mut best: Option<(i64, (i64, i64))> = None;
  let over = |d: i64, best: &Option<(i64, (i64, i64))>| best.is_some_and(|b| d >= b.0);
  for dy in 0..=far(&down, mid.1) {
    if over(dy * dy, &best) {
      break;
    }
    for y in [mid.1 - dy, mid.1 + dy].into_iter().filter(|y| down.contains(y)) {
      for dx in 0..=far(&across, mid.0) {
        let d = dx * dx + dy * dy;
        if over(d, &best) {
          break;
        }
        if let Some(x) = [mid.0 - dx, mid.0 + dx].into_iter().find(|x| across.contains(x) && alive(*x, y)) {
          best = Some((d, (x, y)));
          break;
        }
      }
    }
  }
  best.map(|b| b.1)
}

impl App {
  /// The cell cursor placed on live cells, by a control in a panel: the pointer is on the control, and what lies under
  /// a panel is not seen. On those nearest the middle of what no panel covers, as the frame on the screen has them;
  /// where that is the GPU's, or shows none there, in the middle of it, within the pattern's box.
  pub(super) fn cursor_on_live(&mut self) {
    let ((w, h), corner) = (self.viewport_px(), self.layout.corner.is_some());
    let (x, y, fw, fh) = if corner { (0.0, 0.0, w, h) } else { self.free_px() };
    let ((x0, y0), (x1, y1)) = (self.view.cell_at(w, h, x, y), self.view.cell_at(w, h, x + fw, y + fh));
    let (mx, my) = self.middle_px();
    let mid = self.view.cell_at(w, h, mx, my);
    let frame = self.session.frame();
    let v = frame.view;
    let alive: Option<Box<dyn Fn(usize) -> bool + '_>> = match &frame.pixels {
      ghl::live::Pixels::Cells(c) if !c.is_empty() => Some(Box::new(|i| c.get(i).is_some_and(|&s| s != 0))),
      ghl::live::Pixels::Counts(c) | ghl::live::Pixels::Colours { live: c, .. } if !c.is_empty() => Some(Box::new(|i| c.get(i).is_some_and(|&n| n != 0))),
      _ => None,
    };
    let (l, vw, vh) = (v.level.min(62), v.w as i64, v.h as i64);
    // (in the frame's own blocks: a cell each, or 2^level a side, whose middle cell stands for them)
    let block = |c: i64, from: i64| (c >> l).saturating_sub(from);
    let of = |a: i64, b: i64, from: i64, n: i64| block(a, from).clamp(0, n)..(block(b, from).saturating_add(1)).clamp(0, n);
    let seen = alive.and_then(|alive| {
      let at = (block(mid.0, v.x).clamp(0, vw.max(1) - 1), block(mid.1, v.y).clamp(0, vh.max(1) - 1));
      nearest_live(|i, j| alive((j * vw + i) as usize), of(x0, x1, v.x, vw), of(y0, y1, v.y, vh), at)
    });
    let half = (1i64 << l) / 2;
    let cell = |i: i64, from: i64| (((i as i128 + from as i128) << l) + half as i128).clamp(i64::MIN as i128, i64::MAX as i128) as i64;
    let within = |c: i64, a: i64, side: u64| c.clamp(a, a.saturating_add(side.min(i64::MAX as u64) as i64 - 1).max(a));
    let boxed = self.bbox.and_then(|b| b.0).map_or(mid, |b| (within(mid.0, b.x, b.w), within(mid.1, b.y, b.h)));
    self.cursor = Some(seen.map_or(boxed, |(i, j)| (cell(i, v.x), cell(j, v.y))));
    self.chrome_dirty = true;
  }

  pub(super) fn run_action(&mut self, a: &str, arg: Arg) -> bool {
    match a {
      "run.play" => {
        if self.long.is_some() {
          self.pause_long();
          return true;
        }
        if !self.playing && self.left() == 0 {
          self.refuse(Refusal::End { asked: "Not played".into(), left: 0 });
          return false;
        }
        if let (false, Some(at)) = (self.playing, self.at_edge()) {
          self.refuse(Refusal::Edge { asked: "Not played".into(), at });
          return false;
        }
        self.playing = !self.playing;
        if self.playing {
          self.session.play();
        } else {
          self.session.pause();
        }
        true
      }
      "run.step" => {
        if self.left() == 0 {
          self.refuse(Refusal::End { asked: "Not stepped".into(), left: 0 });
          return false;
        }
        if let Some(at) = self.at_edge() {
          self.refuse(Refusal::Edge { asked: "Not stepped".into(), at });
          return false;
        }
        self.playing = false;
        self.session.step(1);
        true
      }
      "run.tick" => match self.doc.tick {
        Some(_) if self.at_edge().is_some() => {
          let at = self.at_edge().unwrap_or_default();
          self.refuse(Refusal::Edge { asked: "Not stepped by a tick".into(), at });
          false
        }
        Some(t) if t > self.left() => {
          self.refuse(Refusal::End { asked: "Not stepped by a tick".into(), left: self.left() });
          false
        }
        Some(t) => {
          self.playing = false;
          self.session.step(t);
          true
        }
        None => {
          self.refuse(Refusal::NoTick);
          false
        }
      },
      "run.set-tick" | "run.step-n" | "run.goto" | "run.stride" => {
        if let Some(ask) = Self::asks(a) {
          self.ask(a, ask);
        }
        true
      }
      "run.slower" | "run.faster" => {
        let e = match self.asked {
          Asked::PerSecond(e) => e,
          // off the ladder: back onto it at the rung nearest the speed had
          _ => self.session.status().rate.max(1.0).log2().round().clamp(0.0, TOP_RUNG as f64) as i32,
        };
        // below one a second the rungs go on to a generation every 2, 4, 8 and 16 s
        let e = if a == "run.faster" { (e + 1).min(TOP_RUNG) } else { (e - 1).max(super::SLOWEST) };
        self.asked = Asked::PerSecond(e);
        self.session.set_speed(self.asked.speed());
        true
      }
      "run.max" => {
        self.asked = Asked::Max;
        self.session.set_speed(Speed::Max);
        true
      }
      "run.rewind" => {
        self.long = None;
        self.session.rewind();
        if self.rewinds == 0 && self.last_rate > 0.0 {
          self.first_rate = Some(self.last_rate);
        }
        self.rewinds += 1;
        self.clear_work();
        true
      }
      "run.origin" => {
        self.session.set_origin();
        true
      }
      _ => {
        let _ = arg;
        false
      }
    }
  }

  pub(super) fn clear_work(&mut self) {
    if matches!(self.message, Some(Message::Work { .. })) {
      self.message = None;
    }
  }

  /// The generation the session stands at once every command sent so far is done.
  fn settled_generation(&self) -> u64 {
    // (a session whose thread stopped stands where it stopped)
    let _ = self.session.try_settle();
    self.session.status().generation
  }

  /// Step exactly `n` generations and stay paused; a long step says how far it is.
  pub(super) fn step_n(&mut self, n: u64) -> bool {
    self.playing = false;
    self.session.pause();
    let from = self.settled_generation();
    let left = values::END.saturating_sub(from);
    if n > left {
      self.refuse(Refusal::End { asked: format!("Not run: Step {}", values::group(n)), left });
      return false;
    }
    if let Some(at) = self.at_edge() {
      self.refuse(Refusal::Edge { asked: format!("Not run: Step {}", values::group(n)), at });
      return false;
    }
    self.session.step(n);
    self.long = Some(Long { from, to: from + n });
    self.long_progress();
    true
  }

  /// A run that stopped at the universe's edge (the session paused itself there and dropped the
  /// steps asked for): said once, and the run and the step in flight end with it.
  pub(super) fn at_the_edge(&mut self, st: &Status) {
    match (st.edge, self.edge) {
      (Some(at), said) if said != Some(at) => {
        self.edge = Some(at);
        self.playing = false;
        self.long = None;
        self.refuse(Refusal::Edge { asked: format!("Stopped at generation {}", values::group(at)), at });
      }
      (None, Some(_)) => self.edge = None,
      _ => {}
    }
  }

  /// The generation the run stopped at the universe's edge, while the universe stands there.
  pub(super) fn at_edge(&self) -> Option<u64> {
    self.session.status().edge
  }

  /// The generations left to the end of the count, from where the session stands.
  pub(super) fn left(&self) -> u64 {
    values::END.saturating_sub(self.session.status().generation)
  }

  /// The universe at the end of the count: the session paused itself there ([`Status::end`]), and
  /// the play key shows it paused; the readout says ∞.
  pub(super) fn near_the_end(&mut self, st: &Status) {
    if st.end && self.playing {
      self.playing = false;
      self.chrome_dirty = true;
    }
  }

  /// Run to generation `g` and stop there: on from here, or from the start again.
  pub(super) fn run_to(&mut self, g: u64) -> bool {
    self.playing = false;
    self.session.pause();
    let now = self.settled_generation();
    let origin = self.session.status().origin;
    let from = if g >= now {
      now
    } else if g >= origin {
      self.unmeasured = None;
      self.session.rewind();
      origin
    } else {
      self.refuse(Refusal::BeforeOrigin { asked: g, origin });
      return false;
    };
    if g > from {
      self.session.step(g - from);
    }
    self.long = Some(Long { from, to: g });
    self.long_progress();
    true
  }

  /// A long step stopped where it is.
  pub(super) fn pause_long(&mut self) {
    self.session.pause();
    self.long = None;
    let g = self.settled_generation();
    self.playing = false;
    self.message = Some(Message::Note(About::Stopped, format!("Stopped at generation {}.", values::group(g))));
    self.chrome_dirty = true;
  }

  /// How far a long step is, in the message row; done when its generation is on screen.
  pub(super) fn long_progress(&mut self) {
    let Some(l) = self.long else { return };
    let st = self.session.status();
    let shown = self.session.frame().generation;
    // (at or past it: a step asked after it may have moved the universe on before the frame of
    // the generation itself was looked at, and the note would otherwise stay)
    if st.pending_steps == 0 && shown >= l.to && st.generation >= l.to {
      self.long = None;
      self.clear_work();
      self.chrome_dirty = true;
      return;
    }
    let what = format!("Running to generation {}", values::group(l.to));
    let m = Message::Work { what, done: st.generation.saturating_sub(l.from), total: l.to - l.from };
    // (the row is drawn anew as another hundredth of it is done, ten times a second at the most and twice at the least)
    let (shown, at) = self.work_said;
    let since = self.now - at;
    if since >= 0.5 || since < 0.0 || shown != m.percent() && since >= 0.1 {
      self.work_said = (m.percent(), self.now);
      self.chrome_dirty = true;
    }
    self.message = Some(m);
  }

  // ---- the viewport -------------------------------------------------------------------------

  /// The device pixel zooms happen about: the keyboard's cursor, else the pointer, else the
  /// viewport's centre.
  fn anchor_px(&self) -> (f64, f64) {
    let (w, h) = self.viewport_px();
    if let Some((x, y)) = self.cursor {
      return self.view.pixel_of(w, h, x, y);
    }
    self.pointer_px().unwrap_or((w / 2.0, h / 2.0))
  }

  pub(super) fn view_action(&mut self, a: &str, arg: Arg) -> bool {
    let (w, h) = self.viewport_px();
    match a {
      "view.pan" => {
        let Arg::Dir(d) = arg else { return false };
        self.follow_off();
        if self.cursor.is_some() {
          self.move_cursor(d, self.far());
        } else {
          let (dx, dy) = d.step();
          self.view.pan_px(dx as f64 * w / 10.0, dy as f64 * h / 10.0);
        }
        self.held.insert(d, (self.now, self.now));
      }
      "view.page" => {
        let Arg::Dir(d) = arg else { return false };
        self.follow_off();
        let (dx, dy) = d.step();
        // the row or column at one edge goes to the other
        let across = if dx != 0 { self.view.cells_across(w) } else { self.view.cells_across(h) };
        let by = (across - 1).max(1);
        self.view.pan_cells(dx as i128 * by, dy as i128 * by);
      }
      "view.zoom-in" | "view.zoom-out" => {
        let (px, py) = self.anchor_px();
        let s = if a == "view.zoom-in" { self.view.scale.zoom_in() } else { self.view.scale.zoom_out() };
        self.view.zoom_to(s, w, h, px, py);
      }
      "view.one" => {
        let (px, py) = self.anchor_px();
        self.view.zoom_to(Scale::Px(1), w, h, px, py);
      }
      "view.fit" => {
        let b = match self.session.try_read(|u| u.bounding_box()) {
          Ok(b) => b,
          Err(e) => {
            self.session_stopped(&e.0);
            return false;
          }
        };
        self.bbox = Some((b, self.now));
        if b.is_none() {
          self.refuse(Refusal::Empty { asked: "Not fitted".into() });
          return false;
        }
        self.fit_now(b);
      }
      "view.cursor" => {
        self.cursor = match self.cursor {
          Some(_) => None,
          None => {
            let (px, py) = self.pointer_px().unwrap_or_else(|| self.middle_px());
            Some(self.view.cell_at(w, h, px, py))
          }
        };
        self.hand_keeps_up();
      }
      "view.follow" => {
        if self.follow.is_some() {
          self.follow_off();
        } else {
          self.follow = Some(Follow::default());
          self.ask_overlays();
        }
        return true;
      }
      "view.goto" => {
        self.ask(a, Ask::Cell);
        return true;
      }
      "view.frames" => {
        self.ask(a, Ask::Frames);
        return true;
      }
      "view.keep" => match arg {
        Arg::Digit(d) => self.keep_view(d),
        _ => {
          self.group = Some(Group::Keep);
          return true;
        }
      },
      "view.recall" => match arg {
        Arg::Digit(d) => return self.recall_view(d),
        _ => {
          self.group = Some(Group::Recall);
          return true;
        }
      },
      _ => return false,
    }
    self.moved_by_hand();
    true
  }

  /// The cell cursor moved by `n` cells, and what is in hand with it; the view follows it at the edge.
  pub(super) fn move_cursor(&mut self, d: Dir, n: i64) {
    let Some((x, y)) = self.cursor else { return };
    let (dx, dy) = d.step();
    let lim = (HALF_I64 - 1, -HALF_I64);
    let c = ((x + dx * n).clamp(lim.1, lim.0), (y + dy * n).clamp(lim.1, lim.0));
    self.cursor = Some(c);
    let (w, h) = self.viewport_px();
    let (px, py) = self.view.pixel_of(w, h, c.0, c.1);
    let cell = 1.0 / self.view.scale.cells_per_px();
    let margin = cell.max(8.0);
    let ex = if px < margin {
      px - margin
    } else if px > w - margin {
      px - (w - margin)
    } else {
      0.0
    };
    let ey = if py < margin {
      py - margin
    } else if py > h - margin {
      py - (h - margin)
    } else {
      0.0
    };
    if ex != 0.0 || ey != 0.0 {
      self.view.pan_px(ex, ey);
    }
    self.chrome_dirty = true;
    self.drawn_along((x, y));
    self.hand_keeps_up();
  }

  pub(super) fn goto_cell(&mut self, x: i64, y: i64) {
    self.follow_off();
    self.view.x = view::Pos::mid(x);
    self.view.y = view::Pos::mid(y);
    self.cursor = Some((x, y));
    self.moved_by_hand();
  }

  fn notes_key(&self) -> Option<String> {
    self.doc.path.as_ref().map(|p| p.display().to_string())
  }

  fn keep_view(&mut self, d: u8) {
    let Some(k) = self.notes_key() else { return };
    let v = self.window_view();
    let kept = crate::settings::Kept { cx: v.x.c, cy: v.y.c, fx: v.x.f, fy: v.y.f, scale: v.scale.code(), cursor: self.cursor };
    self.settings.notes_mut(&k).kept.insert(d, kept);
    self.message = Some(Message::Note(About::Kept, format!("View kept as {d}; ' {d} comes back to it.")));
  }

  pub(super) fn recall_view(&mut self, d: u8) -> bool {
    let kept = self.notes_key().and_then(|k| self.settings.notes(&k).and_then(|n| n.kept.get(&d).copied()));
    let Some(k) = kept else {
      self.refuse(Refusal::NoView { slot: d });
      return false;
    };
    self.follow_off();
    self.set_window_view(ViewState { x: view::Pos { c: k.cx, f: k.fx }, y: view::Pos { c: k.cy, f: k.fy }, scale: Scale::from_code(k.scale) });
    self.cursor = k.cursor;
    self.moved_by_hand();
    true
  }

  pub(super) fn follow_off(&mut self) {
    if self.follow.take().is_some() {
      self.ask_overlays();
      self.chrome_dirty = true;
    }
  }

  /// The box of the live cells as the newest frame has it: while the view follows them, or their
  /// box is drawn.
  pub(super) fn frame_box(&self) -> Option<ghl::Rect> {
    self.framed().flatten()
  }

  /// The same, and whether the frame says it at all: within, none where nothing lives.
  fn framed(&self) -> Option<Option<ghl::Rect>> {
    let f = self.session.frame();
    f.layers.iter().find(|l| l.name == "bounding box").map(|l| l.marks.first().map(|m| m.rect))
  }

  /// Follow what moves: the view by whole cells, by the box's move since following began, so
  /// that frames cut between two strides (whose boxes are half a cell apart) add up to nothing. What is
  /// out of the window by the first frame that has its box, as a fast glider is, or was so before it was
  /// followed at all, the view goes to, and keeps in its middle.
  pub(super) fn follow_step(&mut self) {
    let (Some(framed), Some(mut st)) = (self.framed(), self.follow) else { return };
    st.at = framed;
    let Some(b) = framed else {
      // (it died out)
      self.follow = Some(st);
      return;
    };
    // the box's middle, in half cells
    let mid = (b.x as i128 * 2 + b.w as i128, b.y as i128 * 2 + b.h as i128);
    let begins = st.start.is_none();
    let start = *st.start.get_or_insert(mid);
    let owed = ((mid.0 - start.0).div_euclid(2) - st.moved.0, (mid.1 - start.1).div_euclid(2) - st.moved.1);
    if begins && self.beyond(b) != (0, 0) {
      let ((w, h), (px, py)) = (self.viewport_px(), self.middle_px());
      let (x, y) = self.view.cell_at(w, h, px, py);
      self.view.pan_cells(mid.0.div_euclid(2) - x as i128, mid.1.div_euclid(2) - y as i128);
      self.follow = Some(st);
      self.send_view();
    } else if owed != (0, 0) {
      self.view.pan_cells(owed.0, owed.1);
      st.moved = (st.moved.0 + owed.0, st.moved.1 + owed.1);
      self.follow = Some(st);
      self.send_view();
    } else {
      self.follow = Some(st);
    }
  }

  /// Arrows held past [`HOLD`] move by time, the same at any frame rate.
  pub(super) fn held_arrows(&mut self, now: f64) {
    if self.held.is_empty() {
      return;
    }
    let (w, h) = self.viewport_px();
    let mut moved = false;
    let held: Vec<(Dir, (f64, f64))> = self.held.iter().map(|(d, t)| (*d, *t)).collect();
    for (d, (since, last)) in held {
      if now - since < HOLD {
        continue;
      }
      let from = last.max(since + HOLD);
      let dt = (now - from).max(0.0);
      if dt <= 0.0 {
        continue;
      }
      let (dx, dy) = d.step();
      if self.cursor.is_some() {
        let n = (dt * CURSOR_CELLS_PER_S).floor() as i64;
        if n == 0 {
          continue;
        }
        self.move_cursor(d, n * self.far());
        self.held.insert(d, (since, from + n as f64 / CURSOR_CELLS_PER_S));
      } else {
        self.view.pan_px(dx as f64 * w * PAN_WIDTHS_PER_S * dt, dy as f64 * h * PAN_WIDTHS_PER_S * dt);
        self.held.insert(d, (since, now));
      }
      moved = true;
    }
    if moved {
      self.send_view();
    }
  }

  /// The cell the cursor is on: the cell cursor's, or while none is placed, the one under the
  /// pointer. (The pointer is a second, weaker cursor, which the cell cursor replaces.)
  pub fn cursor_cell(&self) -> Option<(i64, i64)> {
    self.cursor.or(self.pointed)
  }

  /// The cell under the pointer, where the cells are what is under it; none while it is hidden, or
  /// has a panel or a padlock in its hand.
  pub(super) fn pointer_cell(&self) -> Option<(i64, i64)> {
    let hidden = self.settings.pointer_off || self.clean || self.card;
    let at = self.pointer.filter(|_| self.on_cells && !hidden && self.aim.is_none() && self.drag.is_none())?;
    Some(self.cell_under(at))
  }

  /// The cell under the pointer handed to those who follow it: another at most every
  /// [`POINT_EVERY`], however many the pointer crosses meanwhile (each asks the session anew).
  pub(super) fn point(&mut self, now: f64) {
    let at = self.pointer_cell();
    if at != self.pointed && (at.is_none() || self.pointed.is_none() || !(0.0..POINT_EVERY).contains(&(now - self.pointed_at))) {
      (self.pointed, self.pointed_at) = (at, now);
    }
  }

  /// The box of the live cells, asked of the session off this thread, a few times a second, and
  /// the state of the cell under the cursor.
  pub(super) fn poll_bbox(&mut self, now: f64) {
    if let Some((j, count)) = &mut self.bbox_job {
      match j.poll() {
        Some(Ok((b, under))) => {
          // (of the cells as they were before a hand changed them, it may be: asked again)
          let stale = *count != self.edit.count;
          if let Some((b, of)) = b {
            let was = self.bbox.and_then(|(b, _)| b);
            self.bbox = Some((b, now));
            self.bbox_of = (!stale).then_some(of);
            self.bbox_pace.read(was, b);
            // (a pattern edited where its run begins is as large there as it is now)
            if self.edit.edited && !stale && of.0 == self.session.status().origin {
              let size = b.map_or((0, 0), |b| (b.w, b.h));
              self.chrome_dirty |= self.doc.size != size;
              self.doc.size = size;
            }
          }
          self.under_cursor = under.filter(|_| !stale);
          self.bbox_job = None;
        }
        Some(Err(e)) => {
          self.bbox_job = None;
          self.session_stopped(&e.0);
        }
        None => {}
      }
      return;
    }
    if self.stopped.is_some() {
      return;
    }
    // (a run's box is out of date a moment later; that of a universe that stands, once it was
    // stepped by hand or edited)
    let st = self.session.status();
    let of = (st.generation, st.population);
    // (the screensaver leaves a universe whose box and population bring nothing new: it is to see each. And what is said of a
    // pattern out of view is of now)
    let often = self.saver.is_some() || self.lost().is_some();
    if went_back(of.0, self.bbox_of.map(|b| b.0)) {
      self.bbox_pace.at_once();
    }
    let every = self.bbox_pace.every(st.holder, self.asked, often);
    let boxed = self.bbox.is_none_or(|(_, t)| match st.running || st.pending_steps > 0 {
      true => now - t >= every,
      false => self.bbox_of != Some(of) && now - t >= UNDER_EVERY,
    });
    // (the cell cursor's cell is read wherever it goes; the pointer crosses many, and those are read
    // while the panel that shows them is there, a few a second)
    let probe = self.settings.board.panel(PanelId::Probe).shown.shows(PanelId::Probe);
    let cursor = if self.cursor.is_some() || probe { self.cursor_cell() } else { None };
    if cursor.is_none() {
      self.under_cursor = None;
    }
    let moved = cursor.is_some() && self.under_cursor.map(|u| u.0) != cursor && (self.cursor.is_some() || now - self.under_asked >= UNDER_EVERY);
    if boxed || moved {
      self.under_asked = now;
      let s = self.session.clone();
      let job = Job::spawn(&self.visuals.wake, "the box of the live cells", move |_| {
        // a read, not an edit: the stride goes on and a slow pace keeps its clock (`run.slow`);
        // and one that waits for a recursion in flight to land: asked every quarter of a second,
        // it would else cost every step longer than that
        s.try_read_when_home(move |u| {
          // and the state of the cell under the cursor, where there is one
          let under = cursor.map(|(x, y)| {
            let mut out = [0u8; 1];
            u.read_region(ghl::Rect::new(x, y, 1, 1), &mut out);
            ((x, y), out[0])
          });
          (boxed.then(|| (u.bounding_box(), of)), under)
        })
      });
      self.bbox_job = Some((job, self.edit.count));
    }
  }

  /// Where the pattern is, where the window shows none of it: the direction and the distance in
  /// cells, from the window's last column or row to the nearest of the live cells' box; that they lie all round the
  /// window, where none of the box's that are in it live; or that the universe has no live cell.
  pub fn lost(&self) -> Option<Lost> {
    // (while the view follows what moves, the box it went by last: the one read now and then is of where the pattern was)
    let b = match self.follow.and_then(|f| f.at) {
      Some(b) => Some(b),
      None => self.bbox?.0,
    };
    let Some(b) = b else { return Some(Lost { why: NoData::nothing_alive(), far: None }) };
    let (dx, dy) = self.beyond(b);
    if (dx, dy) == (0, 0) {
      // (a box has room between its cells: whether any is in the window, the renderer sees)
      let long = self.empty_since.is_some_and(|t| self.now - t >= super::empty::SAYS_EMPTY);
      return long.then(|| Lost { why: NoData::none_in_view(), far: Some("The pattern lies all round it".into()) });
    }
    // (a distance of more than twelve digits by its power: nobody counts them, and they move)
    let cells = |n: i128| match n.abs() {
      1 => "1 cell".to_string(),
      n if n < 1_000_000_000_000 => format!("{} cells", group128(n)),
      n => format!("about 2^{} cells", n.ilog2()),
    };
    let mut parts = Vec::new();
    if dx != 0 {
      parts.push(format!("{} to the {}", cells(dx), if dx < 0 { "left" } else { "right" }));
    }
    if dy != 0 {
      parts.push(format!("{} {}", cells(dy), if dy < 0 { "up" } else { "down" }));
    }
    Some(Lost { why: NoData::none_in_view(), far: Some(format!("The pattern is {}", parts.join(" and "))) })
  }

  /// How far the cells in the box `b` lie beyond the window, across and down: from its last cell shown on that side to the nearest of them,
  /// nothing where the box and the window overlap.
  fn beyond(&self, b: ghl::Rect) -> (i128, i128) {
    // the first and the last cell the window shows, across and down (the view asked of the session goes past it)
    let (w, h) = self.viewport_px();
    let ((x0, y0), (x1, y1)) = (self.view.cell_at(w, h, 0.0, 0.0), self.view.cell_at(w, h, w - 1.0, h - 1.0));
    let block = (1i128 << self.view.scale.level().0) - 1;
    let off = |b0: i64, len: u64, v0: i64, v1: i64| {
      let (b0, b1, v0, v1) = (b0 as i128, b0 as i128 + len as i128 - 1, v0 as i128, v1 as i128 + block);
      if b1 < v0 {
        b1 - v0
      } else if b0 > v1 {
        b0 - v1
      } else {
        0
      }
    };
    (off(b.x, b.w, x0, x1), off(b.y, b.h, y0, y1))
  }

  pub(super) fn pointer_cmd(&mut self, p: PointerCmd) {
    if let PointerCmd::Move(at, cells) = p {
      (self.pointer, self.on_cells) = (at, cells);
      self.hover(at);
      if let Some(c) = self.pointer_cell() {
        self.hand_hovers(c);
      }
      return;
    }
    if self.settings.pointer_off {
      return;
    }
    let (w, h) = self.viewport_px();
    let s = self.scale as f64;
    match p {
      // (the rest of a press that set down what was in hand)
      PointerCmd::Click(_) | PointerCmd::Drag(_) if self.hand_pressed() => {}
      PointerCmd::Click(at) => {
        self.focus = Focus::Universe;
        self.cursor = Some(self.cell_under(at));
        self.chrome_dirty = true;
      }
      PointerCmd::Press(at) => self.hand_presses(self.cell_under(at)),
      PointerCmd::Held(at) => self.hand_drags(self.cell_under(at)),
      PointerCmd::Release => self.hand_lets_go(),
      PointerCmd::Drag(d) => {
        self.follow_off();
        self.view.pan_px(-(d.x as f64) * s, -(d.y as f64) * s);
        self.moved_by_hand();
      }
      PointerCmd::Wheel(notches, at) => {
        let mut sc = self.view.scale;
        let n = notches.round() as i32;
        for _ in 0..n.unsigned_abs() {
          sc = if n > 0 { sc.zoom_in() } else { sc.zoom_out() };
        }
        let (px, py) = self.px_of(at);
        self.view.zoom_to(sc, w, h, px, py);
        self.moved_by_hand();
      }
      PointerCmd::Nudge(notches, at) => {
        let mut sc = self.view.scale;
        let n = notches.round() as i32;
        for _ in 0..n.unsigned_abs() {
          sc = sc.nudge(n > 0);
        }
        let (px, py) = self.px_of(at);
        self.view.zoom_to(sc, w, h, px, py);
        self.moved_by_hand();
      }
      PointerCmd::Right(at) => {
        // the palette, the commands for what is under the pointer first
        let over_panel = !self.clean && !self.in_corner(at) && self.layout.covering().any(|b| b.rect.contains(at));
        let first: Vec<String> = if over_panel {
          ["panel.settings", "panel.min", "panel.max", "panel.undock", "panel.close", "panel.move", "panel.link"].map(String::from).to_vec()
        } else {
          self.pointer = Some(at);
          let view = ["view.cursor", "view.zoom-in", "view.zoom-out", "view.one", "view.fit", "view.follow", "view.keep"];
          self.edits_first().iter().chain(&view).map(|a| a.to_string()).collect()
        };
        self.palette = Some(Palette { first, ..Palette::commands() });
        self.chrome_dirty = true;
      }
      PointerCmd::Move(..) => {}
    }
  }

  /// A speed asked on the dial's scale (`probe.dial-set`): a speed a second, or as fast as the
  /// frames allow, in place of whatever was asked (a speed by frames too); the run takes it.
  pub(super) fn ask_speed(&mut self, a: Asked) {
    self.stop_measuring();
    if self.asked != a {
      self.asked = a;
      self.session.set_speed(a.speed());
      self.chrome_dirty = true;
    }
  }
}

/// Whether a run at generation `at` is another than the one whose box was read at `was`: it went back (a rewind, a
/// leap undone), and that box is none of its.
fn went_back(at: u64, was: Option<u64>) -> bool {
  was.is_some_and(|w| at < w)
}

/// How often the box of the live cells is asked for while the universe plays: every [`BBOX_EVERY`] seconds, and where the GPU's grid holds
/// the run twice as long after each time the box stayed, [`BBOX_LONGEST`] at the most. Asked for the box, the engine has every epoch of the
/// second that follows find it, a pass over the whole grid each: asked four times a second a run on the GPU lost 6 % of its generations by
/// it (2026-12-23).
///
/// That a box stayed says something of the run it stayed in alone: with another engine holding it, or at another pace, it begins again.
#[derive(Clone, Copy, Debug)]
pub(super) struct BoxPace {
  /// how long until the next time, in seconds since the one before, and with which engine at which pace
  wait: f64,
  of: Option<(ghl::EngineKind, Asked)>,
}

impl BoxPace {
  pub(super) const NEW: BoxPace = BoxPace { wait: BBOX_EVERY, of: None };

  /// The box that is known is none of this run's: it is asked for now.
  fn at_once(&mut self) {
    self.wait = 0.0;
  }

  /// How long after the last time it is asked for again, of a run that `holder` holds at the pace `asked`; `often`: as often as at first,
  /// whatever it was before.
  fn every(&mut self, holder: ghl::EngineKind, asked: Asked, often: bool) -> f64 {
    let on_grid = matches!(holder, ghl::EngineKind::GpuSharedTile | ghl::EngineKind::GpuPlain);
    if self.of.replace((holder, asked)) != Some((holder, asked)) || often || !on_grid {
      self.wait = self.wait.min(BBOX_EVERY);
    }
    self.wait
  }

  /// It was `was` and is `b`: it stayed where no edge moved by more than a sixteenth of its longer side.
  fn read(&mut self, was: Option<ghl::Rect>, b: Option<ghl::Rect>) {
    let ends = |r: ghl::Rect| [r.x as i128, r.y as i128, r.x as i128 + r.w as i128, r.y as i128 + r.h as i128];
    let stays = was.zip(b).is_some_and(|(p, q)| {
      let by = (p.w.max(p.h) / 16) as i128;
      ends(p).iter().zip(ends(q)).all(|(a, b)| (a - b).abs() <= by)
    });
    self.wait = if stays && self.wait > 0.0 { (self.wait * 2.0).min(BBOX_LONGEST) } else { BBOX_EVERY };
  }
}

const HALF_I64: i64 = 1 << 61;

fn group128(n: i128) -> String {
  if n <= u64::MAX as i128 {
    values::group(n as u64)
  } else {
    n.to_string()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// spec: view.lost
  #[test]
  fn the_box_of_a_run_on_the_gpu_is_asked_for_less_often_while_it_stays_and_as_often_as_ever_when_it_moves() {
    use ghl::EngineKind::{GpuPlain, GpuSharedTile, HostCells};
    let at = |x: i64, w: u64| Some(ghl::Rect::new(x, 0, w, 900));
    let full = Asked::Max;
    // the longest it comes to on the GPU, where the box stays
    let still = |holder, asked| {
      let mut p = BoxPace::NEW;
      let waits: Vec<f64> = (0..7)
        .map(|_| {
          let w = p.every(holder, asked, false);
          // (a signal at its edge moves it by a few cells)
          p.read(at(0, 1600), at(-7, 1610));
          w
        })
        .collect();
      (p, waits)
    };
    let (long, waits) = still(GpuSharedTile, full);
    assert_eq!(waits, [0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 8.0]);
    let after = |f: &dyn Fn(&mut BoxPace)| {
      let mut p = long;
      f(&mut p);
      p.every(GpuSharedTile, full, false)
    };
    assert_eq!(after(&|_| {}), BBOX_LONGEST);
    assert_eq!(after(&|p| p.read(at(0, 1600), at(0, 1701))), BBOX_EVERY, "it grew by more than a sixteenth");
    assert_eq!(after(&|p| p.read(at(0, 1600), None)), BBOX_EVERY, "no cell lives");
    assert_eq!(after(&|p| p.read(None, at(0, 1600))), BBOX_EVERY, "one lives again");
    // the view shows none of it, from the moment it does, however long the wait already begun
    assert_eq!((long.clone().every(GpuSharedTile, full, true), after(&|p| {
      p.every(GpuSharedTile, full, true);
    })), (BBOX_EVERY, BBOX_EVERY));
    // another pace, or another engine: what stayed before says nothing of it
    assert_eq!(long.clone().every(GpuSharedTile, Asked::PerSecond(6), false), BBOX_EVERY);
    assert_eq!(long.clone().every(GpuPlain, full, false), BBOX_EVERY);
    let (mut slow, waits) = still(HostCells, Asked::PerSecond(6));
    assert_eq!(waits, [0.25; 7], "the host's own costs nothing: as often as ever");
    assert_eq!(slow.every(GpuSharedTile, full, false), BBOX_EVERY, "and the first of the GPU's comes as soon");
    // a run that went back: at once, and then as often as at first though the box is the same
    assert!(went_back(0, Some(900)) && !went_back(900, Some(900)) && !went_back(901, Some(900)) && !went_back(0, None));
    let mut p = long;
    p.at_once();
    assert_eq!(p.every(GpuSharedTile, full, false), 0.0);
    p.read(at(0, 1600), at(0, 1600));
    assert_eq!(p.every(GpuSharedTile, full, false), BBOX_EVERY);
  }
}
