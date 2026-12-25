//! The page as a circuit board (`.k-switch`, `.k-selector`): a breaker's blade lies on it, solid, and goes down through a hole at each end; from
//! there its wire runs under the page, dashed, as a draughtsman draws what is hidden, and the fainter the deeper it is. It is strong where it
//! comes up to a hole, and sinks from there: out of sight where it leads to nothing on the page, and to its depth where it goes on to another
//! hole. All of it hairlines of a point, nothing blurred.

use egui::{pos2, vec2, Color32, Pos2, Rect, Stroke, Vec2};

use crate::{theme::Ink, Pen};

/// What a wire under the page is at one of its ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goes {
  /// up to a hole, whose edge it ends at
  Up,
  /// on, at its depth: to where it meets another
  On,
  /// down, out of sight
  Down,
}

/// A hole's radius, to the middle of its ring.
pub const HOLE: f32 = 3.0;
/// From a hole's middle to where its wire begins under the page.
pub const EDGE: f32 = 3.5;
/// A dash, and what is left out before the next.
const DASH: (f32, f32) = (3.0, 3.0);
/// How strong a wire is at a hole, at its depth, and before it is out of sight; and how far from a hole it takes to its depth.
pub const STRONG: f32 = 0.72;
const DEEP: f32 = 0.26;
const GONE: f32 = 0.06;
const SINKS: f32 = 24.0;

/// A dash of a wire under the page, or the piece of one that is left at a corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dash {
  pub a: Pos2,
  pub b: Pos2,
  /// how strong it is
  pub k: f32,
  /// how far from where the wire begins, along it
  pub at: f32,
}

/// The dashes of a wire through the points of `path`, laid from the first of them: `strong` says how strong one is by how far from there it begins.
pub fn dashed(path: &[Pos2], strong: impl Fn(f32) -> f32) -> Vec<Dash> {
  let (on, off) = DASH;
  let mut out = Vec::new();
  let (mut along, mut next) = (0.0, 0.0);
  for w in path.windows(2) {
    let n = w[0].distance(w[1]);
    if n <= 0.0 {
      continue;
    }
    let u = (w[1] - w[0]) / n;
    while next < along + n - 1e-3 {
      let (a, b) = (f32::max(next, along) - along, f32::min(next + on, along + n) - along);
      if b > a {
        out.push(Dash { a: w[0] + u * a, b: w[0] + u * b, k: strong(next), at: along + a });
      }
      if next + on > along + n {
        break; // (it goes on round the corner)
      }
      next += on + off;
    }
    along += n;
  }
  out
}

/// The dashes of a wire through `path`, from where it begins. (They are laid from a hole, whichever end that is at.)
fn dashes(path: &[Pos2], from: Goes, to: Goes) -> Vec<Dash> {
  let whole = length(path);
  let on = DASH.0;
  // how strong it is `d` from a hole, by where it goes on to
  let sunk = |other: Goes, d: f32| match other {
    // (all the way it has, where it leads to nothing)
    Goes::Down => STRONG + (GONE - STRONG) * (d / (whole - on).max(1.0)).min(1.0),
    _ => STRONG + (DEEP - STRONG) * (d / SINKS).min(1.0),
  };
  let strong = |d: f32| match (from, to) {
    (Goes::Up, Goes::Up) => sunk(to, d).max(sunk(from, whole - d - on)),
    (Goes::Up, _) => sunk(to, d),
    (_, Goes::Up) => sunk(from, d),
    _ => DEEP,
  };
  if from != Goes::Up && to == Goes::Up {
    let way: Vec<Pos2> = path.iter().rev().copied().collect();
    return dashed(&way, strong).into_iter().map(|d| Dash { at: whole - d.at - d.a.distance(d.b), ..d }).collect();
  }
  dashed(path, strong)
}

fn length(path: &[Pos2]) -> f32 {
  path.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// A wire under the page through the points of `path`, of the colour `ink`.
pub fn hidden(pen: &Pen, path: &[Pos2], from: Goes, to: Goes, ink: Color32) {
  dashes(path, from, to).iter().for_each(|d| Board::PAGE.dash(pen, d, ink));
}

// ---- the light that runs along a wire --------------------------------------------------------------------------------------

/// How fast a pulse goes, in points a second; how long it is; how long after one the next is sent, in seconds, and the least that none is under way
/// between them.
const SPEED: f32 = 150.0;
const LONG: f32 = 36.0;
const EVERY: f64 = 4.0;
const REST: f64 = 0.9;

/// How much of a pulse is at `at` along the wire, `t` seconds after its head came out of the hole it leaves by: it rises out of that hole and
/// goes down in the ones it comes to, and between them is nowhere but where it has come to.
pub fn pulse(at: f32, t: f32) -> f32 {
  let x = (t * SPEED - at) / LONG;
  if !(0.0..=1.0).contains(&x) {
    return 0.0;
  }
  (std::f32::consts::PI * x).sin().powi(2)
}

/// How long a pulse is under way along a wire whose furthest hole is `whole` from where it begins, in seconds.
pub fn lasts(whole: f32) -> f32 {
  (whole + LONG) / SPEED
}

/// The pulses sent along a wire, one after another: each comes out of the hole at its beginning and goes all the way, whenever and however often it
/// is asked where it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sent(Option<f64>);

impl Sent {
  /// How long ago the pulse that is under way `now` came out of its hole. Where none is, the next is sent, a while after the last, if it can be over
  /// by `ends`.
  pub fn under_way(&mut self, whole: f32, now: f64, ends: f64) -> Option<f32> {
    let lasts = lasts(whole) as f64;
    let since = self.0.map(|at| now - at).filter(|s| *s >= 0.0);
    if since.is_none_or(|s| s >= EVERY.max(lasts + REST)) && now + lasts <= ends {
      self.0 = Some(now);
      return Some(0.0);
    }
    since.filter(|s| *s < lasts).map(|s| s as f32)
  }
  /// The wire is gone: what was under way is too.
  pub fn forget(&mut self) {
    self.0 = None;
  }
}

/// How a breaker's blade stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Blade {
  /// in both holes: it carries
  Closed,
  /// lifted off the second one, by so many degrees: up, of a blade that lies from left to right
  Lifted(f32),
  /// not here: the holes alone
  Gone,
  /// not here yet: where it would go, in the colour given
  Asked(Color32),
}

/// A board: how large the holes through it are, and how thick a wire is. A page is one; the dial's disc is a smaller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Board {
  /// a hole's radius, to the middle of its ring
  hole: f32,
  /// the thickness of a ring, a blade, a wire
  line: f32,
}

impl Board {
  pub const PAGE: Board = Board { hole: HOLE, line: 1.0 };

  /// One whose holes are `size` as large as a page's, and its wires `line` thick.
  pub fn sized(size: f32, line: f32) -> Board {
    Board { hole: HOLE * size, line }
  }

  /// From a hole's middle to where its wire begins under it.
  fn edge(self) -> f32 {
    self.hole + self.line / 2.0
  }

  /// A hole through it: its ring, and the dark in it.
  pub fn hole(self, pen: &Pen, at: Pos2, ink: Color32) {
    pen.p.circle(at, self.hole - self.line / 2.0, Ink::bg(), Stroke::new(self.line, ink));
  }

  /// A wire from one point to another: whole pixels across and down, as every hairline.
  pub fn wire(self, pen: &Pen, a: Pos2, b: Pos2, ink: Color32) {
    let half = self.line / 2.0;
    if (a.y - b.y).abs() < 0.01 {
      pen.rect(Rect::from_min_max(pos2(a.x.min(b.x), a.y - half), pos2(a.x.max(b.x), a.y + half)), ink);
    } else if (a.x - b.x).abs() < 0.01 {
      pen.rect(Rect::from_min_max(pos2(a.x - half, a.y.min(b.y)), pos2(a.x + half, a.y.max(b.y))), ink);
    } else {
      pen.p.line_segment([a, b], Stroke::new(self.line, ink));
    }
  }

  /// A dash of one under it.
  pub fn dash(self, pen: &Pen, d: &Dash, ink: Color32) {
    self.wire(pen, d.a, d.b, pen.veil(ink, d.k));
  }

  /// The ring of a hole parted where a wire comes out of it toward `to`: the wire lies over it.
  pub fn parted(self, pen: &Pen, hole: Pos2, to: Pos2) {
    let u = (to - hole).normalized();
    pen.p.line_segment([hole + (self.edge() - 1.5) * u, hole + (self.edge() + 0.2) * u], Stroke::new(self.hole, Ink::bg()));
  }

  /// Two holes and the blade between them, `ink` all of it: `a` is the one it turns in.
  pub fn breaker(self, pen: &Pen, a: Pos2, b: Pos2, blade: Blade, ink: Color32) {
    self.hole(pen, a, ink);
    self.hole(pen, b, ink);
    let (v, dot) = (b - a, self.hole / 2.0);
    match blade {
      Blade::Closed => {
        self.parted(pen, a, b);
        self.parted(pen, b, a);
        self.wire(pen, a, b, ink);
        pen.dot(a, dot, ink);
        pen.dot(b, dot, ink);
      }
      Blade::Lifted(by) => {
        let to = a + (v.length() - 1.0) * Vec2::angled(v.angle() - by.to_radians());
        self.parted(pen, a, to);
        self.wire(pen, a, to, ink);
        pen.dot(a, dot, ink);
        pen.dot(to, dot, ink);
      }
      Blade::Gone => {}
      Blade::Asked(c) => {
        let u = v.normalized() * self.edge();
        self.wire(pen, a + u, b - u, c);
      }
    }
  }
}

/// The corner of a wire that turns from down to across, or back: 6 each way, aslant.
pub const TURN: f32 = 6.0;

/// Where a wire from another setting comes up in a row of settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tap {
  /// the middle of its hole
  pub at: Pos2,
  /// how strong the row is drawn
  pub fade: f32,
}

/// A wire under the page that others hang on: its dashes, and how far its furthest hole is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Feed {
  pub dashes: Vec<Dash>,
  pub whole: f32,
}

/// The wire of a breaker that others hang on, drawn: from `from`, the middle of its second hole, on to the right, down over `under`, the lower
/// edge of its own row, back to the left of the column its controls stand in (`x`), and down that to each of `to`, from above down, where it
/// comes up.
pub fn feed(pen: &Pen, from: Pos2, under: f32, x: f32, to: &[Tap], ink: Color32) -> Feed {
  let Some((last, taps)) = to.split_last() else { return Feed::default() };
  let right = from.x + 21.0;
  let y = (under - 5.5).max(from.y + 2.0 * TURN);
  let into = |t: &Tap| [pos2(x, t.at.y - TURN), pos2(x + TURN, t.at.y), t.at - vec2(EDGE, 0.0)];
  let mut trunk =
    vec![from + vec2(EDGE, 0.0), pos2(right - TURN, from.y), pos2(right, from.y + TURN), pos2(right, y - TURN), pos2(right - TURN, y), pos2(x + TURN, y), pos2(x, y + TURN)];
  let down = length(&trunk);
  trunk.extend(into(last));
  let mut out = Feed { whole: length(&trunk), dashes: Vec::new() };
  let mut wire = |path: &[Pos2], from: Goes, begins: f32, fade: f32| {
    for d in dashes(path, from, Goes::Up) {
      let d = Dash { k: d.k * fade, at: begins + d.at, ..d };
      Board::PAGE.dash(pen, &d, ink);
      out.dashes.push(d);
    }
  };
  wire(&trunk, Goes::Up, 0.0, last.fade);
  for t in taps {
    let path = into(t);
    // (it leaves the trunk where that has come down to it, and so does the light)
    wire(&path, Goes::On, down + path[0].y - (y + TURN), t.fade);
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_wire_is_strong_at_a_hole_and_sinks_from_there() {
    let of = |path: &[Pos2], a, b| dashes(path, a, b).into_iter().map(|d| (d.a.x, d.b.x, (d.k * 100.0).round(), d.at)).collect::<Vec<_>>();
    // out of sight over the way it has
    assert_eq!(of(&[pos2(0.0, 0.0), pos2(18.0, 0.0)], Goes::Up, Goes::Down), [(0.0, 3.0, 72.0, 0.0), (6.0, 9.0, 46.0, 6.0), (12.0, 15.0, 19.0, 12.0)]);
    // the same from its other end: the dashes begin at the hole
    assert_eq!(of(&[pos2(0.0, 0.0), pos2(18.0, 0.0)], Goes::Down, Goes::Up), [(18.0, 15.0, 72.0, 15.0), (12.0, 9.0, 46.0, 9.0), (6.0, 3.0, 19.0, 3.0)]);
    // from hole to hole: strong at both, at its depth between them
    let k: Vec<f32> = dashes(&[pos2(0.0, 0.0), pos2(99.0, 0.0)], Goes::Up, Goes::Up).iter().map(|d| (d.k * 100.0).round()).collect();
    assert_eq!((k[0], k[8], k[k.len() - 1]), (72.0, 26.0, 72.0), "{k:?}");
    assert!(k.windows(2).take(8).all(|w| w[1] <= w[0]) && k.windows(2).skip(8).all(|w| w[1] >= w[0]), "{k:?}");
    // round a corner a dash is two pieces, and as long as any
    let d = dashes(&[pos2(0.0, 0.0), pos2(7.0, 0.0), pos2(7.0, 10.0)], Goes::On, Goes::On);
    assert_eq!(d.iter().map(|d| d.a.distance(d.b)).collect::<Vec<_>>(), [3.0, 1.0, 2.0, 3.0]);
    assert!(d.iter().all(|d| d.k == DEEP));
  }

  /// A pulse is never where it has not come to along the wire: out of its hole, along the trunk, into a branch as the trunk has it there, down the
  /// holes at the ends; and none is cut off by the end of them all.
  #[test]
  fn a_pulse_comes_out_of_a_hole_goes_round_every_corner_and_down_the_holes_it_comes_to() {
    let ctx = egui::Context::default();
    let mut f = Feed::default();
    let mut drawn = ctx.run_ui(Default::default(), |ui| {
      let pen = Pen::of(ui);
      let taps = [(120.0, 1.0), (180.0, 0.4), (240.0, 1.0)].map(|(y, fade)| Tap { at: pos2(21.5, y), fade });
      f = feed(&pen, pos2(45.5, 30.5), 60.0, -14.5, &taps, Ink::hot());
    });
    drawn.textures_delta.clear();
    assert!(f.whole > 300.0 && f.dashes.len() > 60, "guard: {} dashes over {}", f.dashes.len(), f.whole);
    // two dashes near each other on the page are as near along the wire: light on one is light on the other a moment later
    for (i, d) in f.dashes.iter().enumerate().filter(|(_, d)| d.at > 3.0) {
      let before =
        f.dashes.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, e)| (e, [e.a, e.b].iter().flat_map(|p| [p.distance(d.a), p.distance(d.b)]).fold(f32::MAX, f32::min)));
      let near = before.filter(|(e, _)| e.at < d.at).min_by(|a, b| a.1.total_cmp(&b.1)).expect("a dash before it").0;
      assert!(d.at - near.at < 9.0, "{d:?} follows {near:?}");
    }
    // at the start nothing is lit, and none at the end
    let lit = |t: f32| f.dashes.iter().map(|d| pulse(d.at, t)).fold(0.0, f32::max);
    let over = lasts(f.whole);
    assert!(lit(0.0) == 0.0 && lit(over) < 1e-3 && (1..20).all(|k| lit(over * k as f32 / 20.0) > 0.0));
    // it begins at the hole: only what is within reach of its head is lit
    let t = 0.1;
    assert!(f.dashes.iter().all(|d| (pulse(d.at, t) > 0.0) == (d.at < t * SPEED)), "nothing is lit that it has not come to");
    // asked at any moments, with an end that is put off now and then: each is sent from its hole, none is cut off, and a while lies between two
    let mut sent = Sent::default();
    let (mut ends, mut last, mut n) = (5.0, None::<(f64, f32)>, 0);
    for k in 0..4000 {
      let now = k as f64 * 0.011;
      if k % 700 == 650 {
        ends = now + 5.0;
      }
      let is = sent.under_way(f.whole, now, ends);
      match (last, is) {
        (None, Some(t)) => {
          assert_eq!(t, 0.0, "one is only ever sent from its hole");
          n += 1;
        }
        (Some((at, was)), Some(t)) => assert!((t - was - (now - at) as f32).abs() < 1e-3, "it goes on as time does"),
        (Some((_, was)), None) => assert!(was + 0.012 >= over, "it is not cut off: {was} of {over}"),
        (None, None) => {}
      }
      last = is.map(|t| (now, t));
    }
    assert!((4..14).contains(&n), "guard: {n} of them");
  }
}
