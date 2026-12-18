//! The one function from the window's size and scale factor and the board to every region's
//! rectangle and state (ui/spec.html, Anatomy of the window: Sizes, and what gives way), and the
//! geometry of panels: how an edge snaps, which panels touch. The board itself is
//! [`crate::board`]'s, and a drag's arithmetic [`crate::gesture`]'s.
//!
//! Everything here is in points, the unit egui lays out in; a point is `scale` device pixels.
//! Nothing here reads anything but its arguments.

use egui::{pos2, vec2, Pos2, Rect, Vec2};

pub use crate::board::{Board, Edges, Overlap, Panel, PanelId, Place, Shown, Side};

/// The top strip's height.
pub const STRIP: f32 = 44.0;
/// How far under the strip the board's top panels stand (Frames' 24).
pub const TOP_MARGIN: f32 = 24.0;
/// How near an edge comes before it snaps: nearer than this.
pub const SNAP: f32 = 10.0;
/// The drawer's head with its plate around it (`.drawer`: 14 above, the head's line of 30, and 14
/// under it): what it is moved by, and all of it that stays minimized.
pub const HEAD: f32 = 58.0;
/// The size of a chain on a seam.
pub const BUTTON: f32 = 22.0;
/// A panel's small button (`.k-ctl > i`): a square of 18 points, its icon of 12, two apart.
pub const CTL: f32 = 18.0;
pub const CTL_GAP: f32 = 2.0;
/// How far outside a panel's edge the pointer takes the edge to size the panel, and how far
/// inside: the line drawn lies in the middle of what takes it, so a pointer aimed at the line
/// takes it on either side.
pub const GRAB_OUT: f32 = 7.5;
pub const GRAB_IN: f32 = 6.0;
/// How far from a corner, along each of its two edges, the pointer takes the corner.
pub const GRAB_CORNER: f32 = 24.0;
/// The window's own border, where it has no frame of Windows' own and is not maximized: the
/// pointer there sizes the window, and a panel's edge on the window's edge is taken inside it.
pub const WINDOW_BORDER: f32 = 6.0;
/// Under these the window is small: one menu button, panels one at a time.
pub const SMALL_W: f32 = 1280.0;
pub const SMALL_H: f32 = 720.0;
/// The board as drawn is for 2560 × 1440; under 1920 wide the tools leave the strip.
pub const FULL_W: f32 = 1920.0;
/// The smallest window Windows is allowed to make.
pub const MIN_W: f32 = 640.0;
pub const MIN_H: f32 = 360.0;

/// How much of the top strip there is room for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strip {
  /// the menus as one button that opens them as a list
  pub menu_button: bool,
  /// the kinds of tools shown, of [`TOOL_KINDS`], the run's first
  pub tool_kinds: usize,
  pub file_name: bool,
  /// the line of what the engines do in the background (`frame.background`), while the readout,
  /// whose line it is, is closed, and where there is room for it after the menus and the tools;
  /// where there is not for it and the file's name both, it takes the name's place and shows the
  /// name while nothing runs
  pub background: bool,
}

/// The kinds of tools, in the order they stay: the run's, the view's, the file's, the switches.
pub const TOOL_KINDS: [(&str, &[&str]); 4] = [
  ("run", &["run.play", "run.step", "run.tick", "run.slower", "run.faster", "run.max", "run.rewind"]),
  ("view", &["view.zoom-out", "view.zoom-in", "view.fit", "view.one"]),
  ("file", &["file.open", "file.reload"]),
  ("switches", &["view.cursor", "view.follow", "frame.left", "keys.hints"]),
];
pub const TOOL_W: f32 = 30.0;
pub const TOOL_GAP: f32 = 10.0;
pub const NAME_W: f32 = 56.0;
pub const MENU_BUTTON_W: f32 = 44.0;
pub const FIELD_W: f32 = 240.0;
pub const FILE_W: f32 = 200.0;
/// The line of what the engines do in the background.
pub const BACKGROUND_W: f32 = 277.0;
pub const WINDOW_BUTTONS_W: f32 = 3.0 * 46.0;

/// The width of the menus' row, from their names (Rajdhani at the body size: 6.2 points a
/// character, 16 of padding a menu, as the chrome draws them).
pub fn menus_width(names: &[&str]) -> f32 {
  names.iter().map(|n| n.chars().count() as f32 * 6.2 + 16.0).sum()
}

fn tools_width(kinds: usize) -> f32 {
  TOOL_KINDS[..kinds].iter().map(|(_, t)| t.len() as f32 * TOOL_W + TOOL_GAP).sum()
}

/// A panel as the layout places it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelBox {
  pub id: PanelId,
  pub rect: Rect,
  /// what it is drawn as: the board's, or given way (minimized where it would overlap and panels
  /// give way, closed in a small window)
  pub shown: Shown,
  /// the step of detail that fits it whole
  pub step: usize,
  /// its place from back to front: drawn after every panel of a lower one, and over it
  pub z: usize,
}

/// Every region of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
  pub size: Vec2,
  pub scale: f32,
  pub strip_rect: Rect,
  pub strip: Strip,
  pub panels: Vec<PanelBox>,
  /// the window is small: panels one at a time
  pub small: bool,
  /// the largest region no panel covers, where a pattern is fitted
  pub free: Rect,
  /// the message row, under the strip in the middle
  pub message: Rect,
  /// the keys panel, in the middle
  pub keys_panel: Rect,
  /// the palette's field in the strip, and the list that drops from it
  pub field: Rect,
  pub palette: Rect,
}

impl Layout {
  pub fn panel(&self, id: PanelId) -> Option<&PanelBox> {
    self.panels.iter().find(|p| p.id == id)
  }
  /// The viewport: all of the window.
  pub fn viewport(&self) -> Rect {
    Rect::from_min_size(Pos2::ZERO, self.size)
  }
  /// The panels that cover cells: on the board in their places or maximized.
  pub fn covering(&self) -> impl Iterator<Item = &PanelBox> {
    self.panels.iter().filter(|p| p.shown.on_screen())
  }
  /// The panels drawn, from back to front.
  pub fn drawn(&self) -> Vec<&PanelBox> {
    let mut v: Vec<&PanelBox> = self.covering().collect();
    v.sort_by_key(|p| p.z);
    v
  }
  /// Whether `id` is drawn over every other panel.
  pub fn is_front(&self, id: PanelId) -> bool {
    self.drawn().last().is_some_and(|p| p.id == id)
  }
  /// The panel in front at a point, if any.
  pub fn panel_at(&self, at: Pos2) -> Option<&PanelBox> {
    self.drawn().into_iter().rev().find(|p| p.rect.contains(at))
  }
}

/// The step of detail of `id` that fits `size` whole.
pub fn step_for(id: PanelId, size: Vec2) -> usize {
  let s = id.steps();
  (0..s.len()).rev().find(|&i| s[i].x <= size.x + 0.5 && s[i].y <= size.y + 0.5).unwrap_or(0)
}

/// The rectangle of a panel shown as `shown` with its place at `r`.
fn shown_rect(id: PanelId, r: Rect, shown: Shown, under: Rect) -> Rect {
  match shown {
    // a visual maximized stands where the board's top panels do, 24 under the strip (its drawings
    // have it 1,372 tall on a window of 1,440)
    Shown::Max if matches!(id, PanelId::Vis(_)) => Rect::from_min_max(pos2(under.min.x, under.min.y + TOP_MARGIN), under.max),
    // (a panel with a largest size is maximized to it, where it stands)
    Shown::Max if id.max_size().is_some() => keep_inside(Rect::from_min_size(r.min, id.max_size().unwrap_or(r.size())), under),
    Shown::Max => under,
    Shown::Min => Rect::from_min_size(r.min, vec2(r.width(), id.min_height())),
    _ => r,
  }
}

/// Where `id` stands in a window of `size`, `under` the strip: its place kept inside, and a group
/// moved as one, its members keeping their offsets from the group's own rectangle.
pub fn in_place(board: &Board, id: PanelId, size: Vec2, under: Rect) -> Rect {
  let own = board.panel(id).place.rect(size);
  let g = board.group(id);
  if g.len() < 2 {
    return keep_inside(own, under);
  }
  let whole = g.iter().map(|&q| board.panel(q).place.rect(size)).reduce(|a, b| a.union(b)).expect("a group of two or more");
  let d = keep_inside(whole, under).min - whole.min;
  keep_inside(own.translate(d), under)
}

/// Keep `r` inside `bounds` by moving it, and shrink it only where it is larger.
pub fn keep_inside(r: Rect, bounds: Rect) -> Rect {
  let w = r.width().min(bounds.width());
  let h = r.height().min(bounds.height());
  let x = r.min.x.clamp(bounds.min.x, bounds.max.x - w);
  let y = r.min.y.clamp(bounds.min.y, bounds.max.y - h);
  Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// The layout of the window: `size` in points at `scale` pixels a point, the board, the menus'
/// names, and what panels do where they come to overlap.
pub fn layout(size: Vec2, scale: f32, board: &Board, menu_names: &[&str], overlap: Overlap) -> Layout {
  let size = vec2(size.x.max(1.0), size.y.max(STRIP + 1.0));
  let small = size.x < SMALL_W || size.y < SMALL_H;
  let strip_rect = Rect::from_min_size(Pos2::ZERO, vec2(size.x, STRIP));
  let under = Rect::from_min_max(pos2(0.0, STRIP), pos2(size.x, size.y));

  // the strip: what stays, the run's tools last
  let menu_button = small;
  let menus = if menu_button { MENU_BUTTON_W } else { menus_width(menu_names) };
  let fixed = NAME_W + menus + FIELD_W + WINDOW_BUTTONS_W + 16.0;
  let mut file_name = size.x - fixed >= FILE_W + tools_width(TOOL_KINDS.len()) || size.x >= FULL_W;
  let room = size.x - fixed - if file_name { FILE_W } else { 0.0 };
  let mut tool_kinds = if size.x >= FULL_W { TOOL_KINDS.len() } else { (0..TOOL_KINDS.len()).rev().find(|&k| tools_width(k) <= room).unwrap_or(0) };
  while tool_kinds > 0 && tools_width(tool_kinds) > room {
    tool_kinds -= 1;
  }
  if fixed + tools_width(tool_kinds) + if file_name { FILE_W } else { 0.0 } > size.x {
    file_name = false;
  }
  let left = size.x - fixed - tools_width(tool_kinds);
  let field_x = NAME_W + menus + tools_width(tool_kinds) + 8.0;
  let field = Rect::from_min_size(pos2(field_x.min(size.x - WINDOW_BUTTONS_W - FIELD_W), 8.0), vec2(FIELD_W, STRIP - 16.0));
  let palette = Rect::from_min_size(pos2(field.min.x.min(size.x - 520.0).max(0.0), STRIP), vec2(520.0f32.min(size.x), (size.y - STRIP - 8.0).min(460.0)));

  // the panels: each at its place, kept inside the window under the strip, a group as one; from
  // the front back, so that where panels give way, the one behind is the one that does
  let order = board.back_to_front();
  let z_of = |id: PanelId| order.iter().position(|&p| p == id).unwrap_or(0);
  // in a small window: the readout, and the one panel called over the universe
  let small_open = if small { board.called.filter(|&c| c != PanelId::Readout && matches!(board.panel(c).shown, Shown::Open | Shown::Max)) } else { None };
  let mut boxes: Vec<PanelBox> = Vec::new();
  let mut placed: Vec<(PanelId, Rect)> = Vec::new();
  for &id in order.iter().rev() {
    let p = board.panel(id);
    let mut shown = p.shown;
    if small && id != PanelId::Readout && Some(id) != small_open && shown != Shown::Undocked {
      shown = Shown::Closed;
    }
    let mut rect = in_place(board, id, size, under);
    // a panel with a largest size stands between its least and its largest, whatever was kept
    if let Some(m) = id.max_size() {
      let n = id.min_size();
      rect = keep_inside(Rect::from_min_size(rect.min, rect.size().clamp(n, m)), under);
    }
    let mut r = shown_rect(id, rect, shown, under);
    if small && id == PanelId::Readout && shown == Shown::Open {
      // the readout's generation and state line, whole, in any window
      let m = id.min_size();
      r = keep_inside(Rect::from_min_size(r.min, vec2(r.width().max(m.x), r.height().max(m.y))), under);
    }
    if overlap == Overlap::GiveWay && shown == Shown::Open && !small {
      // behind a panel it would overlap: minimized, in its place; closed where its head is covered too
      let g = board.group(id);
      let covered = |r: Rect| placed.iter().any(|(q, o)| !g.contains(q) && o.intersect(r).area() > 0.5);
      if covered(r) {
        shown = Shown::Min;
        r = shown_rect(id, rect, shown, under);
        if covered(r) {
          shown = Shown::Closed;
        }
      }
    }
    if shown.in_place() {
      placed.push((id, r));
    }
    // the step its size fits, maximized as much as in its place: a visual maximized on a display of
    // 1920 × 1080 or larger has its fourth (`vis::S4`), in a smaller window the one that fits
    let step = step_for(id, r.size());
    boxes.push(PanelBox { id, rect: r, shown, step, z: z_of(id) });
  }
  boxes.sort_by_key(|b| b.id);
  // the background's line is the readout's; the strip has it only while the readout is closed
  let readout_draws = boxes.iter().any(|b| b.id == PanelId::Readout && b.shown != Shown::Closed);
  let background = !readout_draws && left >= BACKGROUND_W + 8.0;
  if background && file_name && left < FILE_W + BACKGROUND_W + 8.0 {
    file_name = false;
  }
  let strip = Strip { menu_button, tool_kinds, file_name, background };

  let covered: Vec<Rect> = boxes.iter().filter(|b| b.shown.on_screen()).map(|b| b.rect).collect();
  let free = largest_free(under, &covered);
  let mw = (size.x - 2.0 * 24.0).min(960.0);
  let message = Rect::from_min_size(pos2((size.x - mw) / 2.0, STRIP + 6.0), vec2(mw, 34.0));
  let kw = (size.x - 32.0).min(1240.0);
  let kh = (size.y - STRIP - 32.0).min(420.0);
  let keys_panel = Rect::from_min_size(pos2((size.x - kw) / 2.0, STRIP + (size.y - STRIP - kh) / 2.0), vec2(kw, kh));
  Layout { size, scale, strip_rect, strip, panels: boxes, small, free, message, keys_panel, field, palette }
}

/// The largest rectangle of `bounds` that none of `covered` overlaps.
pub fn largest_free(bounds: Rect, covered: &[Rect]) -> Rect {
  let mut xs: Vec<f32> = vec![bounds.min.x, bounds.max.x];
  let mut ys: Vec<f32> = vec![bounds.min.y, bounds.max.y];
  for c in covered {
    for x in [c.min.x, c.max.x] {
      if x > bounds.min.x && x < bounds.max.x {
        xs.push(x);
      }
    }
    for y in [c.min.y, c.max.y] {
      if y > bounds.min.y && y < bounds.max.y {
        ys.push(y);
      }
    }
  }
  xs.sort_by(f32::total_cmp);
  xs.dedup();
  ys.sort_by(f32::total_cmp);
  ys.dedup();
  let mut best = Rect::NOTHING;
  let mut best_area = 0.0;
  for (i, &x0) in xs.iter().enumerate() {
    for &x1 in &xs[i + 1..] {
      for (j, &y0) in ys.iter().enumerate() {
        for &y1 in &ys[j + 1..] {
          let r = Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
          let a = r.area();
          if a <= best_area {
            continue;
          }
          if covered.iter().all(|c| c.intersect(r).area() <= 0.01 || !c.intersects(r)) {
            best = r;
            best_area = a;
          }
        }
      }
    }
  }
  if best_area == 0.0 {
    bounds
  } else {
    best
  }
}

/// A seam: where a dragged panel meets an edge it snapped to, as a line to light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seam {
  pub a: Pos2,
  pub b: Pos2,
}

/// Overlap of two intervals, positive where they share some length.
fn shared(a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
  a1.min(b1) - a0.max(b0)
}

/// Snap a rectangle being moved: an edge within [`SNAP`] of an edge it faces, along a stretch
/// the two share (another panel's, the window's, the strip's lower edge), jumps onto it, and an
/// end then within [`SNAP`] of the other's end lines up with it. `bounds` is the window under
/// the strip. Returns the rectangle and the seams to light.
pub fn snap_move(r: Rect, others: &[Rect], bounds: Rect) -> (Rect, Vec<Seam>) {
  // horizontal: the best dx, from panels' facing edges and the window's sides
  let mut best_x: Option<(f32, Option<Rect>)> = None;
  let mut consider_x = |d: f32, o: Option<Rect>| {
    if d.abs() < SNAP && best_x.is_none_or(|(b, _)| d.abs() < b.abs()) {
      best_x = Some((d, o));
    }
  };
  for o in others {
    if shared(r.min.y, r.max.y, o.min.y, o.max.y) > 0.0 {
      consider_x(o.max.x - r.min.x, Some(*o));
      consider_x(o.min.x - r.max.x, Some(*o));
    }
  }
  consider_x(bounds.min.x - r.min.x, None);
  consider_x(bounds.max.x - r.max.x, None);
  let mut best_y: Option<(f32, Option<Rect>)> = None;
  let mut consider_y = |d: f32, o: Option<Rect>| {
    if d.abs() < SNAP && best_y.is_none_or(|(b, _)| d.abs() < b.abs()) {
      best_y = Some((d, o));
    }
  };
  for o in others {
    if shared(r.min.x, r.max.x, o.min.x, o.max.x) > 0.0 {
      consider_y(o.max.y - r.min.y, Some(*o));
      consider_y(o.min.y - r.max.y, Some(*o));
    }
  }
  consider_y(bounds.min.y - r.min.y, None);
  consider_y(bounds.max.y - r.max.y, None);

  let mut out = r;
  let mut seams = Vec::new();
  if let Some((d, o)) = best_x {
    out = out.translate(vec2(d, 0.0));
    // side by side: line up a top or a bottom within reach, unless an edge snapped vertically
    if let (Some(o), None) = (o, best_y) {
      let dt = o.min.y - out.min.y;
      let db = o.max.y - out.max.y;
      let e = if dt.abs() <= db.abs() { dt } else { db };
      if e.abs() < SNAP {
        out = out.translate(vec2(0.0, e));
      }
    }
  }
  if let Some((d, o)) = best_y {
    out = out.translate(vec2(0.0, d));
    if let (Some(o), None) = (o, best_x) {
      let dl = o.min.x - out.min.x;
      let dr = o.max.x - out.max.x;
      let e = if dl.abs() <= dr.abs() { dl } else { dr };
      if e.abs() < SNAP {
        out = out.translate(vec2(e, 0.0));
      }
    }
  }
  if let Some((_, o)) = best_x {
    let x = if (out.min.x - o.map_or(bounds.min.x, |o| o.max.x)).abs() < 0.5 { out.min.x } else { out.max.x };
    let (y0, y1) = o.map_or((out.min.y, out.max.y), |o| (out.min.y.max(o.min.y), out.max.y.min(o.max.y)));
    seams.push(Seam { a: pos2(x, y0), b: pos2(x, y1) });
  }
  if let Some((_, o)) = best_y {
    let y = if (out.min.y - o.map_or(bounds.min.y, |o| o.max.y)).abs() < 0.5 { out.min.y } else { out.max.y };
    let (x0, x1) = o.map_or((out.min.x, out.max.x), |o| (out.min.x.max(o.min.x), out.max.x.min(o.max.x)));
    seams.push(Seam { a: pos2(x0, y), b: pos2(x1, y) });
  }
  (out, seams)
}

/// Where the pointer takes a panel drawn at `r` to size it by `e`, in a window whose area under the
/// strip is `under`: a band along an edge, [`GRAB_OUT`] outside the line and [`GRAB_IN`] inside
/// it; at a corner, the two bands' ends for [`GRAB_CORNER`] from it, an L that leaves the panel's
/// buttons alone. On the window's edge the band reaches [`WINDOW_BORDER`] further in, past the
/// border that sizes the window; it never reaches over the strip.
pub fn grab_zones(r: Rect, e: Edges, under: Rect) -> Vec<Rect> {
  let depth = |on_window: bool| GRAB_IN + if on_window { WINDOW_BORDER } else { 0.0 };
  let (dl, dr) = (depth(r.min.x <= under.min.x + 0.5), depth(r.max.x >= under.max.x - 0.5));
  let (dt, db) = (depth(r.min.y <= under.min.y + 0.5), depth(r.max.y >= under.max.y - 0.5));
  // the band across an edge: from outside the line to inside it
  let xl = r.min.x - GRAB_OUT..=r.min.x + dl;
  let xr = r.max.x - dr..=r.max.x + GRAB_OUT;
  let yt = r.min.y - GRAB_OUT..=r.min.y + dt;
  let yb = r.max.y - db..=r.max.y + GRAB_OUT;
  let along_x = r.min.x - GRAB_OUT..=r.max.x + GRAB_OUT;
  let along_y = r.min.y - GRAB_OUT..=r.max.y + GRAB_OUT;
  let zones = match (e.left, e.right, e.top, e.bottom) {
    (true, false, false, false) => vec![Rect::from_x_y_ranges(xl, along_y)],
    (false, true, false, false) => vec![Rect::from_x_y_ranges(xr, along_y)],
    (false, false, true, false) => vec![Rect::from_x_y_ranges(along_x, yt)],
    (false, false, false, true) => vec![Rect::from_x_y_ranges(along_x, yb)],
    (l, _, t, _) => {
      // a corner: along its horizontal edge, then along its vertical one
      let x_end = if l { r.min.x - GRAB_OUT..=r.min.x + GRAB_CORNER } else { r.max.x - GRAB_CORNER..=r.max.x + GRAB_OUT };
      let y_end = if t { r.min.y - GRAB_OUT..=r.min.y + GRAB_CORNER } else { r.max.y - GRAB_CORNER..=r.max.y + GRAB_OUT };
      vec![Rect::from_x_y_ranges(x_end, if t { yt } else { yb }), Rect::from_x_y_ranges(if l { xl } else { xr }, y_end)]
    }
  };
  zones.into_iter().map(|z| Rect::from_min_max(pos2(z.min.x, z.min.y.max(under.min.y)), z.max)).filter(|z| z.is_positive()).collect()
}

/// Snap the edges being dragged in a resize, as [`snap_move`] snaps a move.
pub fn snap_resize(r: Rect, edges: Edges, others: &[Rect], bounds: Rect) -> (Rect, Vec<Seam>) {
  let mut out = r;
  let mut seams = Vec::new();
  let near = |v: f32, targets: &[f32]| targets.iter().map(|t| t - v).filter(|d| d.abs() < SNAP).min_by(|a, b| a.abs().total_cmp(&b.abs()));
  let xs_l: Vec<f32> = others.iter().filter(|o| shared(r.min.y, r.max.y, o.min.y, o.max.y) > 0.0).map(|o| o.max.x).chain([bounds.min.x]).collect();
  let xs_r: Vec<f32> = others.iter().filter(|o| shared(r.min.y, r.max.y, o.min.y, o.max.y) > 0.0).map(|o| o.min.x).chain([bounds.max.x]).collect();
  let ys_t: Vec<f32> = others.iter().filter(|o| shared(r.min.x, r.max.x, o.min.x, o.max.x) > 0.0).map(|o| o.max.y).chain([bounds.min.y]).collect();
  let ys_b: Vec<f32> = others.iter().filter(|o| shared(r.min.x, r.max.x, o.min.x, o.max.x) > 0.0).map(|o| o.min.y).chain([bounds.max.y]).collect();
  if edges.left {
    if let Some(d) = near(r.min.x, &xs_l) {
      out.min.x += d;
      seams.push(Seam { a: pos2(out.min.x, out.min.y), b: pos2(out.min.x, out.max.y) });
    }
  }
  if edges.right {
    if let Some(d) = near(r.max.x, &xs_r) {
      out.max.x += d;
      seams.push(Seam { a: pos2(out.max.x, out.min.y), b: pos2(out.max.x, out.max.y) });
    }
  }
  if edges.top {
    if let Some(d) = near(r.min.y, &ys_t) {
      out.min.y += d;
      seams.push(Seam { a: pos2(out.min.x, out.min.y), b: pos2(out.max.x, out.min.y) });
    }
  }
  if edges.bottom {
    if let Some(d) = near(r.max.y, &ys_b) {
      out.max.y += d;
      seams.push(Seam { a: pos2(out.min.x, out.max.y), b: pos2(out.max.x, out.max.y) });
    }
  }
  (out, seams)
}

/// Where two panels touch: the side of `a` that `b` is at, and the middle of the stretch they
/// share (where the chain goes); `None` where they do not touch.
pub fn touching(a: Rect, b: Rect) -> Option<(crate::keys::Dir, Pos2)> {
  use crate::keys::Dir;
  const E: f32 = 0.75;
  let sy = shared(a.min.y, a.max.y, b.min.y, b.max.y);
  let sx = shared(a.min.x, a.max.x, b.min.x, b.max.x);
  if sy > 1.0 {
    let my = (a.min.y.max(b.min.y) + a.max.y.min(b.max.y)) / 2.0;
    if (a.max.x - b.min.x).abs() < E {
      return Some((Dir::Right, pos2(a.max.x, my)));
    }
    if (a.min.x - b.max.x).abs() < E {
      return Some((Dir::Left, pos2(a.min.x, my)));
    }
  }
  if sx > 1.0 {
    let mx = (a.min.x.max(b.min.x) + a.max.x.min(b.max.x)) / 2.0;
    if (a.max.y - b.min.y).abs() < E {
      return Some((Dir::Down, pos2(mx, a.max.y)));
    }
    if (a.min.y - b.max.y).abs() < E {
      return Some((Dir::Up, pos2(mx, a.min.y)));
    }
  }
  None
}
