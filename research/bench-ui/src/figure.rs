//! fig_bench_ui.svg, live: the turned scatter of research/tools/fig_bench_ui.py drawn in the
//! terminal as the batch fills it.
//!
//! The same geometry and marks: bgolly's generations (x) against GHL-UI's (y), both logarithmic,
//! turned 45 degrees, so that the line of equal counts lies flat through the middle, a case's height
//! above it is how many times further GHL-UI got, and its place from left to right how far both got
//! together. The right edges are the end of the count, 2^62: the upper one GHL-UI's (pink), the lower
//! one bgolly's. The colour of a mark is the engine that held the universe, its shape the kind of
//! rule, and a run of GHL-UI that reached the end of the count is an infinity sign. Each case's mark
//! comes from fig_bench_ui.case_point, by way of bench_ui.py, as the SVG's does.

use ratatui::{
  layout::Rect,
  style::{Color, Modifier, Style},
  symbols::Marker,
  text::{Line, Span},
  widgets::{
    canvas::{Canvas, Circle, Context, Line as Segment, Points},
    Block, Paragraph,
  },
  Frame,
};
use serde::Deserialize;

/// A case's mark (fig_bench_ui.case_point).
#[derive(Clone, Deserialize)]
pub struct Mark {
  /// GHL-UI's generations
  pub ui: u64,
  /// bgolly's (the furthest of its algorithms)
  pub go: u64,
  /// "life-like", "von Neumann", "table" or "tree"
  pub kind: String,
  /// "recursion", "CPU tiles", "events", "GPU tiles"; none where the logs name no holder
  pub engine: Option<String>,
  /// GHL-UI reached the end of the count
  pub capped: bool,
  /// bgolly did
  pub golly_capped: bool,
  /// where both did: each one's seconds to 2^61, the last power of two both pass in full flight
  /// (bench_ui.py TIME_LOG2), by which the right tip is opened
  #[serde(default)]
  pub t_ui: Option<f64>,
  #[serde(default)]
  pub t_go: Option<f64>,
}

impl Mark {
  /// Where both reached the end of the count: how many times sooner GHL-UI reached 2^61 than
  /// bgolly (bgolly's seconds ÷ GHL-UI's), its place in the right tip opened.
  pub fn sooner(&self) -> Option<f64> {
    match (self.capped && self.golly_capped, self.t_ui, self.t_go) {
      (true, Some(u), Some(g)) => Some(g.max(1e-4) / u.max(1e-4)),
      _ => None,
    }
  }
}

/// log10 of the end of the count, 2^62.
const HI: f64 = 62.0 * std::f64::consts::LOG10_2;

/// fig_results.COLOUR (ddfig's palette), the engines.
pub fn engine_colour(engine: Option<&str>) -> Color {
  match engine {
    Some("recursion") => Color::Rgb(0xcc, 0x79, 0xa7),
    Some("CPU tiles") => Color::Rgb(0xe6, 0x9f, 0x00),
    Some("events") => Color::Rgb(0x56, 0xb4, 0xe9),
    Some("GPU tiles") => Color::Rgb(0xd5, 0x5e, 0x00),
    _ => Color::Gray,
  }
}

/// fig_results.SHAPES, the kinds of rule, as characters.
pub fn shape(kind: &str) -> &'static str {
  match kind {
    "life-like" => "●",
    "von Neumann" => "■",
    "table" => "▲",
    "tree" => "◆",
    _ => "•",
  }
}

/// The lines of equal ratio beside 1×: log10 of how many times further GHL-UI got.
const RATIOS: [f64; 5] = [-8.0, -4.0, 4.0, 8.0, 12.0];

const PINK: Color = Color::Rgb(0xcc, 0x79, 0xa7);
const GRID: Color = Color::Rgb(0x4a, 0x4a, 0x4a);
const EDGE: Color = Color::Rgb(0x9a, 0x9a, 0x9a);

fn superscript(n: i32) -> String {
  n.to_string()
    .chars()
    .map(|c| match c {
      '0' => '⁰',
      '1' => '¹',
      '2' => '²',
      '3' => '³',
      '4' => '⁴',
      '5' => '⁵',
      '6' => '⁶',
      '7' => '⁷',
      '8' => '⁸',
      '9' => '⁹',
      '-' => '⁻',
      c => c,
    })
    .collect()
}

/// The counts the SVG's head gives: further, as far, less far, both to the end of the count; and the
/// median of how many times further GHL-UI got where bgolly did not reach the end.
pub struct Counts {
  pub further: usize,
  pub level: usize,
  pub behind: usize,
  pub both: usize,
  pub median: Option<f64>,
  /// of those both ran to the end of the count: GHL-UI sooner to 2^61, and the median of how many
  /// times sooner
  pub sooner: usize,
  pub sooner_median: Option<f64>,
}

fn median(mut v: Vec<f64>) -> Option<f64> {
  v.sort_by(f64::total_cmp);
  let n = v.len();
  (n > 0).then(|| if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 })
}

pub fn counts(marks: &[&Mark]) -> Counts {
  let mut c = Counts { further: 0, level: 0, behind: 0, both: 0, median: None, sooner: 0, sooner_median: None };
  let mut ratios = Vec::new();
  let mut soon = Vec::new();
  for m in marks {
    if m.golly_capped {
      c.both += 1;
      if let Some(v) = m.sooner() {
        c.sooner += usize::from(v > 1.0);
        soon.push(v);
      }
      continue;
    }
    match m.ui.cmp(&m.go) {
      std::cmp::Ordering::Greater => c.further += 1,
      std::cmp::Ordering::Equal => c.level += 1,
      std::cmp::Ordering::Less => c.behind += 1,
    }
    ratios.push(m.ui as f64 / m.go as f64);
  }
  c.median = median(ratios);
  c.sooner_median = median(soon);
  c
}

/// A ratio as the figure says it: 0.36×, 2.1×, 14×, 2042×, 3.6e16×.
pub fn ratio(v: f64) -> String {
  if v >= 1e5 {
    format!("{v:.1e}×")
  } else if v >= 10.0 {
    format!("{v:.0}×")
  } else {
    format!("{v:.2}×")
  }
}

/// The figure in `area`: a block with the diamond and, below it, the key and the counts.
pub fn render(f: &mut Frame, area: Rect, marks: &[&Mark], title: String) {
  let block = Block::bordered().title(title);
  let inner = block.inner(area);
  f.render_widget(block, area);
  if inner.width < 20 || inner.height < 8 {
    return;
  }
  let key_h = 4u16;
  let room = Rect { height: inner.height - key_h, ..inner };
  // a square turned by 45 degrees: as wide as high on the screen, and a cell is half as wide as high
  let h = room.height.min(room.width / 2);
  let w = h * 2;
  let plot = Rect { x: room.x + (room.width - w) / 2, y: room.y + (room.height - h) / 2, width: w, height: h };
  diamond(f, plot, marks);
  let key = Rect { y: inner.y + inner.height - key_h, height: key_h, ..inner };
  f.render_widget(Paragraph::new(legend(marks)), key);
}

fn legend(marks: &[&Mark]) -> Vec<Line<'static>> {
  let dim = Style::new().fg(Color::DarkGray);
  let mut kinds = vec![];
  for (k, name) in [("life-like", "Life-like"), ("von Neumann", "von Neumann"), ("table", "rule table"), ("tree", "rule tree")] {
    kinds.push(Span::raw(format!("{} {name}  ", shape(k))));
  }
  kinds.push(Span::styled("∞", Style::new().add_modifier(Modifier::BOLD)));
  kinds.push(Span::raw(" GHL-UI reached 2^62"));
  let mut engines = vec![];
  for e in ["recursion", "CPU tiles", "events", "GPU tiles"] {
    engines.push(Span::styled("■ ", Style::new().fg(engine_colour(Some(e)))));
    engines.push(Span::raw(format!("{e}  ")));
  }
  engines.push(Span::styled("(held the universe longest)", dim));
  let c = counts(marks);
  let median = c.median.map_or(String::new(), |m| format!(" · median {}", ratio(m)));
  let tally = Line::from(vec![
    Span::raw(format!("{} case{}: ", marks.len(), if marks.len() == 1 { "" } else { "s" })),
    Span::styled(format!("GHL-UI further {}", c.further), Style::new().fg(PINK)),
    Span::raw(format!(" · as far {} · less far {} · both at 2^62 {}{median}", c.level, c.behind, c.both)),
  ]);
  // the right tip opened, as the SVG's ribbon says it
  let tip = if c.both == 0 {
    Line::styled("∞ the tip opened: the cases both run to 2^62, by their times to 2^61", dim)
  } else {
    let m = c.sooner_median.map_or(String::new(), |m| format!(" · median {}", ratio(m)));
    Line::from(vec![
      Span::styled("∞ ", Style::new().fg(PINK).add_modifier(Modifier::BOLD)),
      Span::raw(format!("the tip opened: {} both at 2^62, by time to 2^61: ", c.both)),
      Span::styled(format!("GHL-UI sooner {}", c.sooner), Style::new().fg(PINK)),
      Span::raw(format!(" · bgolly sooner {}{m}", c.both.saturating_sub(c.sooner))),
    ])
  };
  vec![Line::from(kinds), Line::from(engines), tally, tip]
}

fn diamond(f: &mut Frame, plot: Rect, marks: &[&Mark]) {
  // the lower end: 10^2 as in the SVG, lower where a case lies lower
  let low = marks.iter().map(|m| (m.ui.max(1) as f64).log10().min((m.go.max(1) as f64).log10())).fold(2.0, f64::min);
  let lo = low.floor().max(0.0);
  let s = HI - lo;
  // (log10 bgolly, log10 GHL-UI) -> the turned plane: x along the middle line, y above it
  let p = move |lx: f64, ly: f64| ((lx - lo) + (ly - lo), ly - lx);
  // room around the diamond for the rulers' numbers and the edges' names
  let (x0, x1, y0, y1) = (-0.16 * s, 2.16 * s, -1.08 * s, 1.08 * s);
  let cw = (x1 - x0) / f64::from(plot.width.max(1)); // a cell's width, in the plane's units
  let ch = (y1 - y0) / f64::from(plot.height.max(1));
  let canvas = Canvas::default().marker(Marker::Braille).x_bounds([x0, x1]).y_bounds([y0, y1]).paint(move |ctx: &mut Context| {
    let seg = |ctx: &mut Context, a: (f64, f64), b: (f64, f64), color: Color| ctx.draw(&Segment { x1: a.0, y1: a.1, x2: b.0, y2: b.1, color });
    // the grid: every fourth power of ten of either axis
    let mut t = (lo / 4.0).floor() * 4.0 + 4.0;
    while t < HI {
      seg(ctx, p(t, lo), p(t, HI), GRID);
      seg(ctx, p(lo, t), p(HI, t), GRID);
      t += 4.0;
    }
    // the lines of equal ratio: 1× (as far), and every 10^4 times further either way, through the
    // grid's crossings (the SVG's 10× and 100× would lie on the next rows of a terminal)
    seg(ctx, p(lo, lo), p(HI, HI), EDGE);
    for e in RATIOS {
      if e.abs() < s {
        seg(ctx, (e.abs(), e), (2.0 * s - e.abs(), e), GRID);
      }
    }
    // the edges: the rulers on the left, the end of the count on the right
    let (l, t_, r, b) = (p(lo, lo), p(lo, HI), p(HI, HI), p(HI, lo));
    seg(ctx, l, t_, EDGE);
    seg(ctx, l, b, EDGE);
    seg(ctx, t_, r, PINK);
    seg(ctx, r, b, Color::White);
    ctx.layer();
    // the rulers' numbers, outside the left edges
    let mut t = (lo / 4.0).floor() * 4.0 + 4.0;
    while t < HI {
      let n = format!("10{}", superscript(t as i32));
      let w = n.chars().count() as f64 * cw;
      let (ux, uy) = p(lo, t);
      ctx.print(ux - w - 1.5 * cw, uy + 0.5 * ch, Span::styled(n.clone(), Style::new().fg(EDGE)));
      let (gx, gy) = p(t, lo);
      ctx.print(gx - w - 1.5 * cw, gy - 0.5 * ch, Span::styled(n, Style::new().fg(EDGE)));
      t += 4.0;
    }
    let name = |ctx: &mut Context, (x, y): (f64, f64), text: &'static str, color: Color| {
      ctx.print(x - text.chars().count() as f64 * cw, y, Span::styled(text, Style::new().fg(color).add_modifier(Modifier::BOLD)));
    };
    // the axes' names halfway along the left edges, between two rulers' numbers
    name(ctx, (0.5 * s - 7.0 * cw, 0.5 * s), "GHL-UI", PINK);
    name(ctx, (0.5 * s - 7.0 * cw, -0.5 * s), "bgolly", Color::White);
    ctx.print(1.5 * s + 2.0 * cw, 0.5 * s + ch, Span::styled("GHL-UI at 2^62", Style::new().fg(PINK)));
    ctx.print(1.0, 0.6 * ch, Span::styled("1×", Style::new().fg(EDGE)));
    for e in RATIOS {
      if e.abs() + 1.0 < s {
        let n = format!("10{}×", superscript(e as i32));
        ctx.print(e.abs() + 1.0, e + 0.6 * ch, Span::styled(n, Style::new().fg(GRID)));
      }
    }
    // the right tip opened: the cases both ran to the end of the count
    cutout(ctx, s, (x0, y1), (cw, ch), marks);
    ctx.layer();
    // the cases, the last over the first; those of the tip are in its cutout
    for m in marks {
      if m.ui == 0 || m.go == 0 || m.sooner().is_some() {
        continue;
      }
      let (x, y) = p((m.go as f64).log10(), (m.ui as f64).log10());
      let glyph = if m.capped { "∞" } else { shape(&m.kind) };
      ctx.print(x - 0.5 * cw, y, Span::styled(glyph, Style::new().fg(engine_colour(m.engine.as_deref())).add_modifier(Modifier::BOLD)));
    }
  });
  f.render_widget(canvas, plot);
}

/// The right tip, opened, as the SVG opens it: the tip a pink ∞ in a circle, and the cases both
/// programs ran to the end of the count, which all lie on it, in a band outside the lower right
/// edge that a cone joins to the tip, by how many times sooner GHL-UI reached 2^61 than bgolly
/// (bgolly's seconds ÷ GHL-UI's, logarithmic, a line at 1×). Each case is its shape in pink on a
/// cell of its own, put as near its place as the band leaves room (a swarm, the cells across the
/// band taken in turn); those the band has no cell left for are dots at their places.
fn cutout(ctx: &mut Context, s: f64, (x0, y1): (f64, f64), (cw, ch): (f64, f64), marks: &[&Mark]) {
  let (r, b) = ((2.0 * s, 0.0), (s, -s));
  ctx.draw(&Circle { x: r.0, y: r.1, radius: 1.1 * ch, color: PINK });
  ctx.print(r.0 - 0.5 * cw, r.1, Span::styled("∞", Style::new().fg(PINK).add_modifier(Modifier::BOLD)));
  let mut both: Vec<(f64, &Mark)> = marks.iter().filter_map(|m| m.sooner().map(|v| (v, *m))).collect();
  if both.is_empty() {
    return;
  }
  both.sort_by(|a, b| a.0.total_cmp(&b.0));
  // the band in the turned plane: a stretch of the edge (B to R as 0 to 1), and outward from it
  let (a0, a1, d0, d1) = (0.2, 0.8, 0.10 * s, 0.36 * s);
  let inv = std::f64::consts::FRAC_1_SQRT_2;
  let at = |a: f64, d: f64| (b.0 + a * (r.0 - b.0) + d * inv, b.1 + a * (r.1 - b.1) - d * inv);
  let seg = |ctx: &mut Context, p: (f64, f64), q: (f64, f64), color: Color| ctx.draw(&Segment { x1: p.0, y1: p.1, x2: q.0, y2: q.1, color });
  let frame = [at(a0, d0), at(a1, d0), at(a1, d1), at(a0, d1)];
  for i in 0..4 {
    seg(ctx, frame[i], frame[(i + 1) % 4], EDGE);
  }
  // the cone from the tip's circle to the band's end beside it
  seg(ctx, (r.0 - 0.8 * ch * inv, r.1 - 0.8 * ch * inv), frame[1], GRID);
  seg(ctx, (r.0 + 0.8 * ch * inv, r.1 - 0.8 * ch * inv), frame[2], GRID);
  // the scale: a fifth of a decade beyond the first and the last case
  let (lo, hi) = (both[0].0.log10() - 0.2, both[both.len() - 1].0.log10() + 0.2);
  let pad = 0.03;
  let place = |v: f64| a0 + pad + (v.log10() - lo) / (hi - lo).max(1e-9) * (a1 - a0 - 2.0 * pad);
  for e in (lo.ceil() as i32)..=(hi.floor() as i32) {
    let a = place(10f64.powi(e));
    seg(ctx, at(a, d0), at(a, d1), if e == 0 { Color::White } else { GRID });
    let p = at(a, d1 + 0.6 * ch);
    let label = if e == 0 { "1×".to_string() } else { format!("10{}×", superscript(e)) };
    ctx.print(p.0, p.1, Span::styled(label, Style::new().fg(if e == 0 { Color::White } else { EDGE })));
  }
  // the swarm, cell by cell: a cell is (column, row) of the canvas, a row downward
  let cell = |p: (f64, f64)| (((p.0 - x0) / cw).floor() as i64, ((y1 - p.1) / ch).floor() as i64);
  let centre = |(c, w): (i64, i64)| (x0 + (c as f64 + 0.5) * cw, y1 - (w as f64 + 0.5) * ch);
  let inside = |p: (f64, f64)| {
    // its place along the edge and out from it
    let (dx, dy) = (p.0 - b.0, p.1 - b.1);
    let a = (dx + dy) * inv / (s * std::f64::consts::SQRT_2);
    let d = (dx - dy) * inv;
    a >= a0 && a <= a1 && d >= d0 && d <= d1
  };
  let mut taken = std::collections::HashSet::new();
  let mut dots = Vec::new();
  for (v, m) in &both {
    let home = cell(at(place(*v), 0.5 * (d0 + d1)));
    // across the band, out and in in turn: a cell out is two columns right and a row down
    let free = (0..12i64).map(|i| if i % 2 == 0 { i / 2 } else { -(i + 1) / 2 }).map(|k| (home.0 + 2 * k, home.1 + k)).find(|&c| inside(centre(c)) && !taken.contains(&c));
    match free {
      Some(c) => {
        taken.insert(c);
        let (x, y) = centre(c);
        ctx.print(x, y, Span::styled(shape(&m.kind), Style::new().fg(PINK).add_modifier(Modifier::BOLD)));
      }
      None => dots.push(at(place(*v), d0 + (d1 - d0) * (0.15 + 0.7 * ((dots.len() * 7 % 11) as f64 / 10.0)))),
    }
  }
  if !dots.is_empty() {
    ctx.draw(&Points { coords: &dots, color: PINK });
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use ratatui::{backend::TestBackend, Terminal};

  fn mark(ui: u64, go: u64, kind: &str, engine: &str) -> Mark {
    let both = ui == 1 << 62 && go == 1 << 62;
    Mark { ui, go, kind: kind.into(), engine: Some(engine.into()), capped: ui == 1 << 62, golly_capped: go == 1 << 62, t_ui: both.then_some(0.02), t_go: both.then_some(0.05) }
  }

  /// The figure drawn with a case of each kind: every mark where the SVG puts it, in its shape and
  /// its engine's colour, the end of the count an infinity sign. `cargo test -- --nocapture` shows it.
  #[test]
  fn the_figure_puts_each_case_where_the_svg_does() {
    let ms = [
      mark(1 << 40, 1 << 30, "life-like", "recursion"),
      mark(1 << 20, 1 << 24, "table", "CPU tiles"),
      mark(1 << 62, 1 << 50, "von Neumann", "recursion"),
      mark(1 << 62, 1 << 62, "life-like", "recursion"),
      mark(1 << 12, 1 << 12, "tree", "events"),
    ];
    // and thirty that both ran to the end of the count, GHL-UI 0.2 to 20 times sooner to 2^61
    let tip: Vec<Mark> = (0..30)
      .map(|i| {
        let mut m = mark(1 << 62, 1 << 62, ["life-like", "table", "von Neumann", "tree"][i % 4], "recursion");
        m.t_go = Some(0.02 * 10f64.powf(-0.7 + 2.0 * ((i * 7 % 30) as f64 / 29.0)));
        m
      })
      .collect();
    let marks: Vec<&Mark> = ms.iter().chain(&tip).collect();
    let mut t = Terminal::new(TestBackend::new(110, 44)).unwrap();
    t.draw(|f| render(f, f.area(), &marks, " GHL-UI against bgolly ".into())).unwrap();
    let buf = t.backend().buffer().clone();
    let rows: Vec<String> = (0..buf.area.height).map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()).collect();
    println!("{}", rows.join("\n"));
    let text = rows.join("\n");
    for glyph in ["●", "▲", "∞", "◆"] {
      assert!(text.contains(glyph), "no {glyph}");
    }
    // the case 2^40 against 2^30 lies above the middle line, the one 2^20 against 2^24 below it
    let row_of = |g: &str| rows.iter().position(|r| r.contains(g)).unwrap();
    let middle = rows.iter().position(|r| r.contains(" 1×") || r.contains("⠤1×") || r.contains("1×⠤")).unwrap();
    assert!(row_of("●") < middle && row_of("▲") > middle);
    let c = counts(&marks);
    assert_eq!((c.further, c.level, c.behind, c.both), (2, 1, 1, 31));
    assert!(text.contains("35 cases: GHL-UI further 2"));
    // the right tip opened: its ∞ in its circle, the band's scale, and the tally under the figure
    assert!(text.contains("the tip opened: 31 both at 2^62, by time to 2^61: GHL-UI sooner 20 · bgolly sooner 11"), "the tip's line");
    assert!(text.contains("10¹×"), "the band's scale");
    assert_eq!(c.sooner, 20, "GHL-UI sooner to 2^61 in 20 of the 31");
    // the tip's ∞ in its circle on the middle line's row, right of the diamond's right tip
    let row = rows.iter().position(|r| r.contains("⢰∞") || r.contains("∞⡀")).expect("the tip's ∞");
    assert!(row.abs_diff(middle) <= 1, "the tip's ∞ on row {row}, the middle line on {middle}");
  }
}

#[cfg(test)]
mod batch {
  use super::*;
  use ratatui::{backend::TestBackend, Terminal};

  /// The figure of a batch's marks, a JSON list of fig_bench_ui.case_point's dicts named by
  /// BENCH_UI_MARKS: `BENCH_UI_MARKS=marks.json cargo test --release -- --ignored --nocapture`.
  #[test]
  #[ignore]
  fn a_batch_drawn() {
    let path = std::env::var("BENCH_UI_MARKS").expect("BENCH_UI_MARKS: a JSON file of marks");
    let ms: Vec<Mark> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let marks: Vec<&Mark> = ms.iter().collect();
    let mut t = Terminal::new(TestBackend::new(120, 50)).unwrap();
    t.draw(|f| render(f, f.area(), &marks, format!(" {} cases ", marks.len()))).unwrap();
    let buf = t.backend().buffer().clone();
    for y in 0..buf.area.height {
      println!("{}", (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect::<String>());
    }
  }
}
