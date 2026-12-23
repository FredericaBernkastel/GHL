//! What the visuals of the word and of the tile show while no cell cursor is placed (ui/spec.html,
//! Visuals, in general). The pointer over the cells is a second, weaker cursor: what lies under it
//! is followed where something lives in it. Where nothing does, or the pointer is elsewhere, the
//! one followed stays for as long as its cells change; once it has stood still, or nothing has
//! lived in it, for a second of the run, or it has left the view, the busiest in view takes its
//! place. One picked so gives way as soon as nothing lives in it: what did has gone on, and the
//! word it is in now, near by, is followed at the same cut (a glider's word goes with it). So a
//! pointer at rest on empty cells blanks no panel, and one that went from the cells to a panel, to
//! read it, finds there what it was on. All of it is worked out on the session's thread, at a
//! frame's cut.

use std::{borrow::Cow, time::Duration};

use ghl::{inspect::CellTile, live::View, Later, Rect, Universe};

use crate::work::Stamp;

/// How long of the run the word or tile followed may stand still before another is picked; and how
/// long nothing may live in one the pointer was on.
pub const STILL_FOR: Duration = Duration::from_secs(1);
/// The least time between two reads of the cells in view for a pick, and between two looks at the
/// place the pointer rests on while nothing lives in it.
pub const PICK_EVERY: Duration = Duration::from_millis(250);
/// How far about a word that has emptied what lived in it is looked for first, in cells.
const NEAR: i64 = 32;
/// The most cells in view read for a pick at every cut while nothing lives in the word followed:
/// some 50 µs of the session's thread.
const AT_EVERY_CUT: u64 = 1 << 16;

/// What the pointer is on, for those who follow it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum On {
  /// nothing that counts: another window, a panel of readings, a menu, or it is switched off
  #[default]
  Elsewhere,
  /// the cells: this one
  Cell(i64, i64),
  /// a visual's panel: what it shows is not changed while one reads it
  Panel,
}

impl On {
  pub fn cell(self) -> Option<(i64, i64)> {
    match self {
      On::Cell(x, y) => Some((x, y)),
      _ => None,
    }
  }
}

/// The cells of the word at `(x, y)`.
pub fn word_rect((x, y): (i64, i64)) -> Rect {
  Rect::new(x.div_euclid(32) * 32, y, 32, 1)
}

/// The cells of the plain cells' tile at `(x, y)`.
pub fn tile_rect((x, y): (i64, i64)) -> Rect {
  Rect::new(x.div_euclid(64) * 64, y.div_euclid(64) * 64, 64, 64)
}

/// The place under the pointer, read as the pointer comes to it, and again now and then while it
/// rests there.
#[derive(Default)]
pub struct Look {
  read: Option<(Later<Vec<u8>>, Rect)>,
  last: Option<(Rect, Stamp)>,
}

impl Look {
  /// One frame's turn: the cells of `place`, where they came and something lives in them.
  pub fn turn(&mut self, u: &Universe, place: Option<Rect>, running: bool) -> Option<(Rect, Vec<u8>)> {
    if let Some(p) = place.filter(|_| self.read.is_none()) {
      if self.last.is_none_or(|(r, at)| r != p || at.elapsed() >= PICK_EVERY) {
        self.last = Some((p, Stamp::now()));
        self.read = Some((u.read_later(p), p));
      }
    }
    let (r, p) = self.read.take()?;
    // (where the universe stands, no frame comes to finish it)
    if running && !r.is_ready() {
      self.read = Some((r, p));
      return None;
    }
    let cells = r.wait();
    // (the pointer may have gone on meanwhile)
    (place == Some(p) && cells.iter().any(|&c| c != 0)).then_some((p, cells))
  }
}

/// The place followed, a word or a tile, as its cells were seen.
#[derive(Default)]
struct Followed {
  at: Option<Rect>,
  /// the pointer chose it (it was not picked as the busiest)
  chosen: bool,
  /// how long of the run it has stood still since it was last seen to change; none until it was
  still: Option<Duration>,
  /// how long of the run nothing has lived in it, where nothing does
  dead: Option<Duration>,
  /// its cells as last seen
  seen: Option<Vec<u8>>,
  /// the pointer is on it, or on a panel that shows it
  held: bool,
  look: Look,
  /// when it last had its turn
  turned: Option<Stamp>,
}

impl Followed {
  /// One frame's turn: the place under the pointer (`place` of its cell) is followed from now on
  /// where something lives in it. Whether another is wanted, of those `view` shows (none: from
  /// anywhere).
  fn turn(&mut self, u: &Universe, view: Option<Rect>, on: On, place: fn((i64, i64)) -> Rect, running: bool) -> bool {
    // (the run's own time: none passes while the universe stands, stepped by hand or not, and no
    // more than a moment of what went by while a cursor named another)
    let passed = self.turned.replace(Stamp::now()).map_or(Duration::ZERO, |t| t.elapsed().min(PICK_EVERY));
    if running {
      for t in [&mut self.still, &mut self.dead].into_iter().flatten() {
        *t += passed;
      }
    }
    let under = on.cell().map(place);
    if let Some((at, cells)) = self.look.turn(u, under.filter(|_| under != self.at), running) {
      self.take(at, Some(Duration::ZERO));
      (self.chosen, self.seen) = (true, Some(cells));
    }
    let held = on == On::Panel || under.is_some() && under == self.at;
    // (let go, it has its second, however long it stood still in the pointer's hand)
    if std::mem::replace(&mut self.held, held) && !held && self.still.is_some() {
      self.still = Some(Duration::ZERO);
    }
    let bears = if held || self.chosen { STILL_FOR } else { Duration::ZERO };
    self.gone(view) || self.dead.is_some_and(|d| d >= bears) || !held && self.still.is_none_or(|s| s >= STILL_FOR)
  }

  /// Whether none is followed, or one the view does not show.
  fn gone(&self, view: Option<Rect>) -> bool {
    self.at.is_none_or(|r| view.is_some_and(|v| v.intersect(&r).is_empty()))
  }

  fn take(&mut self, at: Rect, still: Option<Duration>) {
    (self.at, self.chosen, self.still, self.dead, self.seen) = (Some(at), false, still, None, None);
  }

  /// The cells of the place `at` as a fetch found them. (Those of another, followed when they were
  /// asked for, say nothing of this one.)
  fn saw(&mut self, at: Rect, cells: &[u8]) {
    if self.at != Some(at) {
      return;
    }
    self.dead = cells.iter().all(|&c| c == 0).then(|| self.dead.unwrap_or_default());
    if self.seen.as_deref() != Some(cells) {
      if self.seen.is_some() {
        self.still = Some(Duration::ZERO);
      }
      self.seen = Some(cells.to_vec());
    }
  }
}

/// The word the visuals of the word follow: the one under the pointer, or of the cells in view read
/// twice, a generation or more apart, the word whose cells changed most ([`busiest_word`]); until
/// the universe has moved, the word with the most live cells. Where one has emptied, the fullest
/// near it. A view where nothing lives keeps the one it has.
#[derive(Default)]
pub struct Lively {
  word: Followed,
  /// the cells in view read last, of their generation: what the next read is weighed against
  base: Option<(Rect, u64, Vec<u8>)>,
  /// a read in flight, of the cells in view or of those near a word that has emptied, and when the
  /// last of the view was asked
  pending: Option<(Later<Vec<u8>>, Rect, Of)>,
  asked: Option<Stamp>,
  /// nothing lived near the word that has emptied
  none_near: bool,
}

/// What a read for a pick is of.
#[derive(Clone, Copy, PartialEq)]
enum Of {
  View,
  Near,
}

impl Lively {
  /// The word followed: its leftmost cell.
  pub fn word(&self) -> Option<(i64, i64)> {
    self.word.at.map(|r| (r.x, r.y))
  }

  /// One frame's turn on the session's thread: a read that is in weighed against the one before,
  /// another asked where a word is wanted (read at once where the universe stands, as no frame
  /// comes to finish it); the word to follow now.
  pub fn turn(&mut self, u: &Universe, bbox: Option<Rect>, view: &View, on: On, running: bool) -> Option<(i64, i64)> {
    let shown = view.rect();
    // whether anything lives in the word is seen at this very cut, before it is handed on (where
    // the GPU holds the cells, by what the fetch found: [`Lively::saw`])
    if let Some(at) = self.word.at.filter(|_| !u.holder().on_gpu()) {
      self.word.saw(at, &u.read_later(at).wait());
    }
    let mut wanted = self.word.turn(u, Some(shown), on, word_rect, running);
    if self.word.dead.is_none() {
      self.none_near = false;
    }
    if let Some((r, rect, of)) = self.pending.take() {
      if r.is_ready() || !running {
        wanted = self.weigh(rect, of, r.generation(), r.wait(), shown, wanted);
      } else {
        self.pending = Some((r, rect, of));
      }
    }
    if let Some(rect) = self.near(shown).filter(|_| wanted && self.pending.is_none()) {
      wanted = self.ask(u, rect, Of::Near, shown, running);
    }
    let moved = self.word.gone(Some(shown)) || self.base.as_ref().is_none_or(|b| b.1 != u.generation());
    if wanted && moved && self.pending.is_none() {
      if let Some(rect) = super::visuals::view_rect(bbox, view) {
        // (a universe that stands has a frame where one is asked for, and none after it to pick in;
        // and a pattern that leaves its word behind at every frame is found again at every frame)
        let emptied = self.word.dead.is_some() && rect.area() <= AT_EVERY_CUT;
        if !running || emptied || self.asked.is_none_or(|a| a.elapsed() >= PICK_EVERY) {
          self.asked = Some(Stamp::now());
          self.ask(u, rect, Of::View, shown, running);
        }
      }
    }
    self.word()
  }

  /// The cells about a word that has emptied, within the view: whole words, [`NEAR`] cells to each
  /// side. None where one lives, is not in view, or nothing lived there a moment ago.
  fn near(&self, shown: Rect) -> Option<Rect> {
    let at = self.word.at.filter(|_| self.word.dead.is_some() && !self.none_near && !self.word.gone(Some(shown)))?;
    let (x0, x1) = ((at.x - NEAR).max(shown.x.div_euclid(32) * 32), (at.x1() + NEAR).min((shown.x1() + 31).div_euclid(32) * 32));
    let (y0, y1) = ((at.y - NEAR).max(shown.y), (at.y1() + NEAR).min(shown.y1()));
    (x1 > x0 && y1 > y0).then(|| Rect::new(x0, y0, (x1 - x0) as u64, (y1 - y0) as u64))
  }

  /// The cells of `rect` read for a pick: weighed at once where they are at hand, or where the
  /// universe stands, else when they come. Whether another word is wanted still.
  fn ask(&mut self, u: &Universe, rect: Rect, of: Of, shown: Rect, running: bool) -> bool {
    let r = u.read_later(rect);
    if running && !r.is_ready() {
      self.pending = Some((r, rect, of));
      return true;
    }
    self.weigh(rect, of, r.generation(), r.wait(), shown, true)
  }

  /// The cells in view as a read found them, weighed against the read before: the cells both have,
  /// where the view moved between the two (with a pattern it follows); those near a word that has
  /// emptied by themselves. Where another word is `wanted` still, it is picked by them. Whether one
  /// is wanted after that.
  fn weigh(&mut self, rect: Rect, of: Of, generation: u64, cells: Vec<u8>, shown: Rect, wanted: bool) -> bool {
    if of == Of::Near {
      let picked = busiest_word(rect, &vec![0; cells.len()], &cells).filter(|_| wanted && self.word.dead.is_some());
      if let Some(w) = picked {
        // (it goes on: seen to change)
        self.word.take(word_rect(w), Some(Duration::ZERO));
      }
      self.none_near = picked.is_none();
      return wanted && picked.is_none();
    }
    let mut wanted = wanted;
    if wanted {
      let changed = self.base.as_ref().filter(|b| b.1 != generation).and_then(|(r, _, b)| {
        let both = rect.intersect(r);
        busiest_word(both, &cut(*r, b, both), &cut(rect, &cells, both))
      });
      let none = self.word.dead.is_some() || self.word.gone(Some(shown));
      // none picked yet, or none that is in view and lives, and none was seen to change (the
      // universe stands, or has gone on past all it showed): the fullest word, nearest the middle,
      // until one does
      let picked = match changed {
        Some(w) => Some((w, Some(Duration::ZERO))),
        None if none => busiest_word(rect, &vec![0; cells.len()], &cells).map(|w| (w, None)),
        None => None,
      };
      if let Some((w, still)) = picked.map(|(w, s)| (word_rect(w), s)).filter(|p| self.word.at != Some(p.0)) {
        self.word.take(w, still);
        wanted = false;
      }
    }
    self.base = Some((rect, generation, cells));
    wanted
  }

  /// The cells of the word at `at` as a fetch found them: where they changed, the word followed is
  /// lively still.
  pub fn saw(&mut self, at: (i64, i64), cells: &[u8]) {
    self.word.saw(word_rect(at), cells);
  }
}

/// The tile Selection follows, nothing being selected: the one under the pointer, or of the tiles
/// plain cells hold in view (of all of them, where none is) the one whose strips changed most;
/// until a generation has changed any, the tile with the most live cells.
#[derive(Default)]
pub struct TileFollow {
  tile: Followed,
}

impl TileFollow {
  /// The tile to follow among `tiles` (with their live cells, where read), the one nearest the
  /// view's middle among equals.
  pub fn turn(&mut self, u: &Universe, tiles: &[CellTile], live: &[Option<u32>], view: Rect, on: On, running: bool) -> Option<Rect> {
    let changed = |t: &CellTile| t.stepped.map_or(0, |s| s.1.count_ones());
    let rect = |t: &CellTile| Rect::new(t.x, t.y, 64, 64);
    let seen = |t: &CellTile| !view.intersect(&rect(t)).is_empty();
    let any = tiles.is_empty() || tiles.iter().any(seen);
    // (whether anything lives in it is known at this very cut: a tile plain cells hold no more is
    // empty, and so is one with no live cell counted)
    let here = tiles.iter().position(|t| self.tile.at == Some(rect(t)));
    if self.tile.at.is_some() && !tiles.is_empty() && here.is_none_or(|i| live.get(i) == Some(&Some(0))) {
      self.tile.dead.get_or_insert_default();
    }
    // (the engine saw its strips change, whatever the cells were at two reads of them)
    if tiles.iter().any(|t| self.tile.at == Some(rect(t)) && changed(t) > 0) {
      self.tile.still = Some(Duration::ZERO);
    }
    if self.tile.turn(u, any.then_some(view), on, tile_rect, running) {
      let middle = (view.x.saturating_add((view.w / 2).min(i64::MAX as u64) as i64), view.y.saturating_add((view.h / 2).min(i64::MAX as u64) as i64));
      let dist = |t: &CellTile| (t.x + 32 - middle.0).unsigned_abs().saturating_add((t.y + 32 - middle.1).unsigned_abs());
      let best = tiles.iter().enumerate().filter(|(_, t)| !any || seen(t)).max_by(|(i, a), (j, b)| {
        let (la, lb) = (live.get(*i).copied().flatten().unwrap_or(0), live.get(*j).copied().flatten().unwrap_or(0));
        (changed(a), la).cmp(&(changed(b), lb)).then(dist(b).cmp(&dist(a)))
      });
      match best {
        Some((_, t)) if self.tile.at == Some(rect(t)) => self.tile.still = Some(Duration::ZERO),
        Some((_, t)) => self.tile.take(rect(t), Some(Duration::ZERO)),
        // (plain cells hold no tile: the one followed stays while it lives and is in view)
        None if self.tile.dead.is_some() || self.tile.gone(Some(view)) => self.tile.at = None,
        None => {}
      }
    }
    self.tile.at
  }

  /// The cells of a tile as a fetch found them.
  pub fn saw(&mut self, at: Rect, cells: &[u8]) {
    self.tile.saw(at, cells);
  }
}

/// Of the cells of `rect` (a row after another), those of `part`, which lies in it.
fn cut(rect: Rect, cells: &[u8], part: Rect) -> Cow<'_, [u8]> {
  if part.is_empty() {
    return (&[]).into();
  }
  if part == rect {
    return cells.into();
  }
  let (dx, dy, w) = ((part.x - rect.x) as usize, (part.y - rect.y) as usize, rect.w as usize);
  (dy..dy + part.h as usize).flat_map(|y| cells.get(y * w + dx..y * w + dx + part.w as usize).unwrap_or_default().iter().copied()).collect::<Vec<_>>().into()
}

/// Of the cells of `rect` read twice (`a`, then `b`: a row after another, `rect.x` and its width on
/// the lattice of 32), the word whose cells differ most between the two, of those something lives
/// in at the second: its leftmost cell; of words that differ as much, the one nearest the middle;
/// none where no cell of such a word differs.
pub fn busiest_word(rect: Rect, a: &[u8], b: &[u8]) -> Option<(i64, i64)> {
  let (w, h) = (rect.w as usize, rect.h as usize);
  if a.len() != w * h || b.len() != w * h {
    return None;
  }
  let (cx, cy) = (rect.x as f64 + rect.w as f64 / 2.0, rect.y as f64 + rect.h as f64 / 2.0);
  let mut best: Option<(usize, f64, (i64, i64))> = None;
  for y in 0..h {
    for wx in 0..w / 32 {
      let o = y * w + wx * 32;
      let n = (0..32).filter(|&i| a[o + i] != b[o + i]).count();
      if n == 0 || b[o..o + 32].iter().all(|&c| c == 0) {
        continue;
      }
      let at = (rect.x + (wx * 32) as i64, rect.y + y as i64);
      let d = (at.0 as f64 + 16.0 - cx).powi(2) + (at.1 as f64 + 0.5 - cy).powi(2);
      if best.is_none_or(|(bn, bd, _)| n > bn || (n == bn && d < bd)) {
        best = Some((n, d, at));
      }
    }
  }
  best.map(|b| b.2)
}
