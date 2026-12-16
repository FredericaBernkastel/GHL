//! The screens: the checks while a batch is opened, then the batch: its progress and time left,
//! the runs in progress, those next, those done, and the figure.

use ratatui::{
  layout::{Alignment, Constraint, Layout, Rect},
  style::{Color, Modifier, Style},
  text::{Line, Span},
  widgets::{Block, LineGauge, Paragraph, Wrap},
  Frame,
};

use crate::{
  app::{App, Job, Kind, Phase, State},
  figure,
};

const DIM: Style = Style::new().fg(Color::DarkGray);
const WARN: Style = Style::new().fg(Color::Yellow);
const BAD: Style = Style::new().fg(Color::LightRed);
const GOOD: Style = Style::new().fg(Color::Green);

pub fn draw(f: &mut Frame, app: &App) {
  match &app.phase {
    Phase::Checking | Phase::Planning | Phase::Blocked(_) => setup(f, app),
    Phase::Running | Phase::Done => batch(f, app),
  }
}

/// "3h 12m", "4m 05s", "12 s".
pub fn duration(secs: f64) -> String {
  let s = secs.max(0.0).round() as u64;
  match s {
    0..=59 => format!("{s} s"),
    60..=3599 => format!("{}m {:02}s", s / 60, s % 60),
    _ => format!("{}h {:02}m", s / 3600, s % 3600 / 60),
  }
}

fn setup(f: &mut Frame, app: &App) {
  let block = Block::bordered().title(format!(" bench-ui · {} ", app.args.label));
  let inner = block.inner(f.area());
  f.render_widget(block, f.area());
  let mut lines = vec![Line::from(Span::styled("What the batch needs", Style::new().add_modifier(Modifier::BOLD))), Line::raw("")];
  if app.checks.is_empty() {
    lines.push(Line::styled("checking: the submodules, the suite's patterns and rules, bgolly, ghl-ui, the machine…", DIM));
  }
  for c in &app.checks {
    let (mark, style) = match (c.ok, c.required) {
      (true, _) => ("✓", GOOD),
      (false, true) => ("✗", BAD),
      (false, false) => ("!", WARN),
    };
    lines.push(Line::from(vec![
      Span::styled(format!(" {mark} "), style),
      Span::styled(format!("{:<40}", c.name), if c.ok { Style::new() } else { style }),
      Span::styled(c.detail.clone(), if c.ok { DIM } else { style }),
    ]));
  }
  lines.push(Line::raw(""));
  match &app.phase {
    Phase::Planning => lines.push(Line::styled("opening the batch: staging the patterns, writing the run records…", DIM)),
    Phase::Blocked(why) => {
      lines.push(Line::styled(why.clone(), BAD.add_modifier(Modifier::BOLD)));
      lines.push(Line::styled("Do what the lines in red say, then run the same command again.", BAD));
    }
    _ => {}
  }
  lines.push(Line::raw(""));
  lines.push(Line::styled("q quit", DIM));
  f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

fn state_badge(app: &App) -> (String, Style) {
  let running = app.running().count();
  match &app.phase {
    Phase::Done => ("COMPLETE".into(), GOOD.add_modifier(Modifier::BOLD)),
    _ if app.paused && running > 0 => (format!("PAUSING · {running} finishing"), WARN.add_modifier(Modifier::BOLD)),
    _ if app.paused => ("PAUSED".into(), WARN.add_modifier(Modifier::BOLD)),
    _ if app.running().any(|j| j.kind == Kind::Finish) => ("PACKING".into(), Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
    _ => ("RUNNING".into(), GOOD.add_modifier(Modifier::BOLD)),
  }
}

fn batch(f: &mut Frame, app: &App) {
  let [head, body, foot] = Layout::vertical([Constraint::Length(3), Constraint::Min(8), Constraint::Length(3)]).areas(f.area());
  header(f, app, head);
  let marks: Vec<&figure::Mark> = app.cases.iter().filter_map(|c| c.mark.as_ref()).collect();
  let title = format!(" GHL-UI against bgolly: {} of {} cases ", marks.len(), app.measurable());
  if app.figure_only {
    figure::render(f, body, &marks, title);
  } else {
    let [left, right] = Layout::horizontal([Constraint::Percentage(46), Constraint::Percentage(54)]).areas(body);
    lists(f, app, left);
    figure::render(f, right, &marks, title);
  }
  footer(f, app, foot);
}

fn header(f: &mut Frame, app: &App, area: Rect) {
  let [l1, l2, l3] = Layout::vertical([Constraint::Length(1); 3]).areas(area);
  let Some(b) = &app.batch else { return };
  // the state on the right, and the batch's line in what is left of the row
  let (badge, style) = state_badge(app);
  let [l1, right] = Layout::horizontal([Constraint::Min(0), Constraint::Length(badge.chars().count() as u16 + 2)]).areas(l1);
  let only = b.only.as_ref().map_or(String::new(), |o| format!(", only {o}"));
  f.render_widget(
    Paragraph::new(Line::from(vec![
      Span::styled(" bench-ui ", Style::new().add_modifier(Modifier::BOLD)),
      Span::styled(b.label.clone(), Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
      Span::styled(format!("  {}, made {}", app.batch_path(), b.created.get(..16).unwrap_or(&b.created).replace('T', " ")), DIM),
      Span::raw(format!("  {} s a run, {} MB, {} on {}{only}", b.seconds, b.memory, b.size, b.display.as_deref().unwrap_or("the primary display"))),
    ])),
    l1,
  );
  f.render_widget(Paragraph::new(Span::styled(format!("{badge} "), style)).alignment(Alignment::Right), right);
  let n = app.measurable();
  let done = app.cases.iter().filter(|c| c.ui_done && c.refused.is_none()).count();
  let ratio = if n == 0 { 1.0 } else { done as f64 / n as f64 };
  f.render_widget(
    LineGauge::default()
      .filled_style(Style::new().fg(Color::Cyan))
      .unfilled_style(DIM)
      .label(format!(" patterns {done} of {n} measured, {} left ", n - done))
      .ratio(ratio),
    l2,
  );
  let left = if matches!(app.phase, Phase::Done) { "none".to_string() } else { format!("≈ {}", duration(app.left())) };
  let failed = app.jobs.iter().filter(|j| matches!(j.state, State::Failed)).count();
  let mut spans = vec![
    Span::raw(format!(" runs {} of {}", app.settled(), app.jobs.len())),
    Span::styled(" · ", DIM),
    Span::raw(format!("ran {}", duration(app.elapsed()))),
    Span::styled(" · ", DIM),
    Span::styled(format!("time left {left}"), Style::new().add_modifier(Modifier::BOLD)),
    Span::styled(format!(" · bgolly {} at a time · a window run ≈ {}", app.args.jobs, duration(app.expect(Kind::Ui))), DIM),
  ];
  if failed > 0 {
    spans.push(Span::styled(format!(" · {failed} failed"), BAD));
  }
  f.render_widget(Paragraph::new(Line::from(spans)), l3);
}

fn job_line(app: &App, j: &Job) -> Line<'static> {
  let c = app.cases.get(j.case);
  let (id, file, rule) = c.map_or(("", "", ""), |c| (c.id.as_str(), c.file(), c.rule.as_str()));
  let what = match j.kind {
    Kind::Golly => format!("bgolly {}", j.algo.as_deref().unwrap_or("")),
    Kind::Warm => "kernels".into(),
    Kind::Ui => "GHL-UI".into(),
    Kind::Finish => "report, figure, ZIP".into(),
  };
  let mut spans = vec![Span::styled(format!("{what:<17}"), Style::new().fg(Color::Cyan)), Span::raw(format!("{id:<5} "))];
  if let State::Running(r) = &j.state {
    let t = r.started.elapsed().as_secs_f64();
    let detail = if r.live.is_empty() { format!("{} of ≈{}", duration(t), duration(app.expect(j.kind))) } else { r.live.clone() };
    spans.push(Span::styled(format!("{detail:<18} "), Style::new().add_modifier(Modifier::BOLD)));
  }
  if j.kind == Kind::Warm {
    spans.push(Span::raw(rule.to_string()));
  } else {
    spans.push(Span::raw(file.to_string()));
    if j.kind != Kind::Finish {
      spans.push(Span::styled(format!("  {rule}"), DIM));
    }
  }
  if j.attempts > 0 && !j.settled() {
    spans.push(Span::styled(format!("  try {}", j.attempts + 1), WARN));
  }
  Line::from(spans)
}

fn lists(f: &mut Frame, app: &App, area: Rect) {
  let running: Vec<&Job> = app.running().collect();
  let now_h = (running.len().max(1) * 2 + 2) as u16;
  let [now, next, done] = Layout::vertical([Constraint::Length(now_h), Constraint::Length(10), Constraint::Min(3)]).areas(area);
  let mut lines = vec![];
  for j in &running {
    lines.push(job_line(app, j));
    if let State::Running(r) = &j.state {
      lines.push(Line::styled(format!("  {}", r.last), DIM));
    }
  }
  if lines.is_empty() {
    lines.push(Line::styled(
      match app.phase {
        Phase::Done => "nothing: the batch is complete",
        _ if app.paused => "nothing: paused (p resumes)",
        _ => "starting…",
      },
      DIM,
    ));
  }
  f.render_widget(Paragraph::new(lines).block(Block::bordered().title(" Now ")), now);
  let pending = app.jobs.iter().filter(|j| matches!(j.state, State::Pending)).count();
  let lines: Vec<Line> = app.next(8).into_iter().map(|j| job_line(app, j)).collect();
  f.render_widget(Paragraph::new(lines).block(Block::bordered().title(format!(" Next: {pending} runs "))), next);
  let lines: Vec<Line> = app
    .recent
    .iter()
    .map(|e| Line::from(vec![Span::styled(if e.ok { "✓ " } else { "✗ " }, if e.ok { GOOD } else { BAD }), Span::raw(e.text.clone())]))
    .collect();
  f.render_widget(Paragraph::new(lines).block(Block::bordered().title(" Done, the latest first ")), done);
}

fn footer(f: &mut Frame, app: &App, area: Rect) {
  let [keys, notes] = Layout::vertical([Constraint::Length(1), Constraint::Length(2)]).areas(area);
  let k = |key: &'static str, what: &'static str| vec![Span::styled(key, Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD)), Span::raw(what)];
  let mut spans = vec![];
  if matches!(app.phase, Phase::Running) {
    spans.extend(k(" p", if app.paused { " resume   " } else { " pause   " }));
    spans.extend(k("s", " stop now   "));
  }
  spans.extend(k(if matches!(app.phase, Phase::Running) { "f" } else { " f" }, if app.figure_only { " lists   " } else { " figure alone   " }));
  spans.extend(k("q", " quit (the batch continues at the next start)"));
  f.render_widget(Paragraph::new(Line::from(spans)), keys);
  let lines: Vec<Line> = app.notes.iter().take(2).map(|n| Line::styled(format!(" {}", n.text), if n.warn { WARN } else { DIM })).collect();
  f.render_widget(Paragraph::new(lines), notes);
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{app::App, Args};
  use ratatui::{backend::TestBackend, Terminal};

  /// A batch of three cases as `bench_ui.py plan` gives it: one measured, one whose bgolly runs
  /// are made, one with nothing yet. The screen says so, and `cargo test -- --nocapture` shows it.
  #[test]
  fn the_batch_screen_says_what_is_done_and_what_is_left() {
    let dir = std::env::temp_dir().join(format!("bench-ui-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plan = serde_json::json!({
      "batch": dir, "label": "t1", "created": "2026-12-16T15:40:00+06:00", "zip": null, "warm_done": ["B3/S23"],
      "settings": {"seconds": 60, "memory": 8192, "size": "1920x1080", "display": "\\\\.\\DISPLAY2", "only": null},
      "cases": [
        {"id": "c001", "family": "life-like", "rule": "B3/S23", "name": "golly/Patterns/Life/gun.rle", "key": "k1",
         "algos": ["HashLife", "QuickLife"], "golly_done": ["HashLife", "QuickLife"], "ui_done": true, "ui_status": "ok",
         "point": {"ui": 1u64 << 40, "go": 1u64 << 30, "kind": "life-like", "engine": "recursion", "capped": false, "golly_capped": false}},
        {"id": "c002", "family": "table", "rule": "Codd", "name": "golly/Patterns/Loops/codd.rle", "key": "k2",
         "algos": ["RuleLoader"], "golly_done": ["RuleLoader"], "ui_done": false, "point": null},
        {"id": "c003", "family": "life-like", "rule": "B36/S23", "name": "golly/Patterns/Life-Like/replicator.rle", "key": "k3",
         "algos": ["HashLife", "QuickLife"], "golly_done": [], "ui_done": false, "point": null},
        {"id": "c004", "family": "life-like", "rule": "B3/S23", "name": "golly/Patterns/Life/odd.rle", "key": "k4",
         "algos": ["HashLife", "QuickLife"], "golly_done": [], "ui_done": false, "point": null, "refused": "Not opened: odd.rle: line 9: no"}
      ]
    });
    let args = Args { label: "t1".into(), seconds: None, memory: None, size: None, display: None, only: None, jobs: 2, check: false, python: "python".into() };
    let mut app = App::idle(args, std::env::temp_dir());
    app.load_plan(plan);
    // warm for Codd and B36/S23, the window for c002 and c003, bgolly twice for c003, the end
    assert_eq!(app.jobs.len(), 7);
    let mut t = Terminal::new(TestBackend::new(150, 46)).unwrap();
    t.draw(|f| draw(f, &app)).unwrap();
    let buf = t.backend().buffer().clone();
    let rows: Vec<String> = (0..buf.area.height).map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()).collect();
    println!("{}", rows.join("\n"));
    let text = rows.join("\n");
    for want in ["RUNNING", "patterns 1 of 3 measured, 2 left", "runs 0 of 7", "time left", "bench-ui-test-", "1920x1080 on \\\\.\\DISPLAY2", "Next: 7 runs", "1 of 3 cases", "codd.rle", "c004 not scheduled"] {
      assert!(text.contains(want), "no {want:?}");
    }
    // the order they start in: c002's kernels and window (its bgolly run is made), then c003's
    let order: Vec<String> = app.next(9).iter().map(|j| j.name(&app.cases)).collect();
    assert_eq!(order, ["warm-c002", "ui-c002", "golly-c003-HashLife", "golly-c003-QuickLife", "warm-c003", "ui-c003", "finish"]);
    std::fs::remove_dir_all(&dir).unwrap();
  }
}
