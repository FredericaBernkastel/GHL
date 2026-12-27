//! The kit's controls (`ui/controls`) as the program draws them, a picture for each of the kit's page (ui/kit/index.html, Controls, the
//! rest) with the same words in the same places, so that the two can be laid side by side; and what the pointer does with them.

use std::cell::RefCell;

use controls::*;
use egui::{pos2, vec2, Color32, Pos2, Rect, Role, Ui, Vec2};
use egui_kittest::{
  kittest::{NodeT, Queryable},
  Harness,
};
use ghl_ui::compose::{
  icons::Icons,
  theme::{self, Ink},
};

use crate::common::{self, e2e::webp_snapshot};

/// Where a specimen begins in its box on the kit's page.
const AT: Pos2 = pos2(23.0, 23.0);

type Draw = fn(&mut Ui, &mut Icons);

/// A picture of `draw` on a box of `size`, at `ppp` pixels a point.
fn picture(size: Vec2, ppp: f32, draw: Draw) -> image::RgbaImage {
  common::no_layers();
  let rs = common::gpu::render_state(egui_kittest::wgpu::default_wgpu_setup());
  let mut icons = Icons::default();
  let mut fonts = false;
  let mut h = Harness::builder().with_size(size).with_pixels_per_point(ppp).renderer(egui_kittest::wgpu::WgpuTestRenderer::from_render_state(rs)).build_ui(move |ui| {
    if !std::mem::replace(&mut fonts, true) {
      theme::install(ui.ctx(), ghl_ui::files::windows_font("CascadiaMono.ttf"));
      ui.ctx().request_repaint();
      return;
    }
    let all = ui.ctx().content_rect();
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(all));
    ui.set_clip_rect(all);
    let ground = Color32::from_rgb(1, 9, 15);
    ui.painter().rect_filled(all, 0.0, ground);
    controls::draw::stand_on(&mut ui, ground);
    draw(&mut ui, &mut icons);
  });
  h.run_steps(4);
  h.render().expect("the controls drawn")
}

fn over() -> Stand<'static> {
  Stand::default().seen(Seen::Over)
}

fn found(text: &str, q: &str) -> Vec<std::ops::Range<usize>> {
  text.to_lowercase().find(q).map(|i| i..i + q.len()).into_iter().collect()
}

fn menu(ui: &mut Ui, icons: &mut Icons) {
  let mut x = AT.x;
  for (n, on) in [("Edit", false), ("View", true), ("Run", false), ("Overlays", false)] {
    x = menu_title(ui, pos2(x, AT.y), n, on).0.max.x;
  }
  let r = |words, icon, key: &'static str| Row { words, pic: Some(Pic::Icon(icon)), key: (!key.is_empty()).then_some(key), ..Default::default() };
  let rows = [
    r("Pan", "move", "← ↑ ↓ →"),
    r("Pan by a screen", "chevrons-left-right", "Shift+← ↑ ↓ →"),
    r("Zoom in", "zoom-in", "="),
    r("Zoom out", "zoom-out", "-"),
    r("Fit the pattern", "scan", "0"),
    r("One cell a pixel", "square-dot", "1"),
    Row { tap: Tap::Closed, ..r("Cell cursor on or off", "crosshair-2-dot", "C") },
    Row { tap: Tap::Open, ..r("Follow what moves", "radar", "W") },
    r("Go to a cell…", "crosshair-plus-dot", ""),
    r("Keep this view as 1 to 9", "bookmark-plus", "M 1–9"),
    Row { off: Some("no view is kept for this pattern"), ..r("Back to view 1 to 9", "bookmark", "' 1–9") },
    r("Zoom to a scale…", "ruler-dimension-line", ""),
    r("Cap the frames a second…", "activity", ""),
  ];
  let l = List::new("the View menu", &rows).role(Role::MenuItem).on(Some(4));
  l.show(ui, icons, Rect::from_min_size(AT + vec2(0.0, 28.0), vec2(380.0, l.high())));
}

fn palette(ui: &mut Ui, icons: &mut Icons) {
  let e = Edit::new("fra");
  Field::new("The palette's line", &e).icon("search").key("Ctrl+K").stand(over()).show(ui, icons, Rect::from_min_size(AT, vec2(236.0, 23.0)));
  let words = [
    ("As fast as the frames allow", "rocket", "Run", "\\"),
    ("Set the generations per frame…", "gearbox", "Run", ""),
    ("Cap the frames a second…", "activity", "View", ""),
    ("Cells that changed since the last frame", "diff", "Overlays", "O D"),
    ("Every frame's time", "activity", "Instruments", "Shift+I"),
  ];
  let lit: Vec<_> = words.iter().map(|w| found(w.0, "fra")).collect();
  let rows: Vec<Row> = words
    .iter()
    .zip(&lit)
    .map(|(w, l)| Row { words: w.0, lit: l, pic: Some(Pic::Icon(w.1)), tag: Some(w.2), key: (!w.3.is_empty()).then_some(w.3), ..Default::default() })
    .collect();
  let l = List::new("the palette", &rows).size_of(Size::Large).on(Some(0)).foot(Some(("11 of 112 commands", &[("↑ ↓", "choose"), ("Enter", "run it"), ("Esc", "close")])));
  l.show(ui, icons, Rect::from_min_size(AT + vec2(0.0, 23.0), vec2(580.0, l.high())));
}

fn palette_value(ui: &mut Ui, icons: &mut Icons) {
  let e = Edit::new("hutton32-computer\\misc\\s");
  Field::new("The palette's line", &e).icon("search").mono().stand(over()).show(ui, icons, Rect::from_min_size(AT, vec2(380.0, 23.0)));
  let rows = [("Segmented ROM (256k).mc", "84 KB"), ("Segmented ROM prototype.rle", "9 KB"), ("serial display (32x32).mc", "17 KB"), ("squares.rle", "91 KB")]
    .map(|(words, tag)| Row { words, mono: true, pic: Some(Pic::Icon("file")), tag: Some(tag), ..Default::default() });
  let l = List::new("the palette", &rows)
    .size_of(Size::Large)
    .on(Some(3))
    .head(Some(("Open a pattern", "a path, completed from the disk; Ctrl+O again for Windows’ dialog")))
    .foot(Some(("4 files", &[("↑ ↓", "choose"), ("Enter", "open it"), ("Esc", "close")])));
  l.show(ui, icons, Rect::from_min_size(AT + vec2(0.0, 23.0), vec2(580.0, l.high())));
}

fn combo(ui: &mut Ui, icons: &mut Icons) {
  Select::new("Rule", "Hutton32b", (2, 67)).show(ui, icons, Rect::from_min_size(AT, vec2(240.0, 23.0)));
  let e = Edit::new("loop");
  let y = AT.y + 23.0 + 16.0;
  Field::new("Rule, by its name", &e).count("5 left").stand(Stand::default().focus(true)).show(ui, icons, Rect::from_min_size(pos2(AT.x, y), vec2(240.0, 23.0)));
  let names = ["Byl-Loop", "Evoloop", "Evoloop-finite", "Langtons-Loops", "SDSR-Loop"];
  let lit: Vec<_> = names.iter().map(|n| found(n, "loop")).collect();
  let rows: Vec<Row> = names.iter().zip(&lit).map(|(n, l)| Row { words: n, lit: l, ..Default::default() }).collect();
  let l = List::new("the rules", &rows).on(Some(0));
  l.show(ui, icons, Rect::from_min_size(pos2(AT.x, y + 26.0), vec2(240.0, l.high())));
}

fn typing(ui: &mut Ui, icons: &mut Icons) {
  let mut e = Edit::new("32x32 movie/32x32 movie.mc");
  e.put(12, false);
  e.put(17, true);
  Field::new("A pattern", &e).mono().stand(Stand::default().focus(true)).show(ui, icons, Rect::from_min_size(AT, vec2(380.0, 23.0)));
  let w = Edit::new("16x16 movi/16x16 movie.mc");
  Field::new("Another", &w).mono().wrong(true).show(ui, icons, Rect::from_min_size(AT + vec2(0.0, 37.0), vec2(380.0, 23.0)));
  wrong(ui, icons, AT + vec2(0.0, 65.0), "no such file in the library’s folders", 380.0);
  let none = Edit::default();
  Field::new("Speed", &none).hint("the pattern’s tick, or 64 generations a second").stand(Stand::default().off(Some("no pattern is chosen"))).show(
    ui,
    icons,
    Rect::from_min_size(AT + vec2(0.0, 91.0), vec2(380.0, 23.0)),
  );
}

fn area(ui: &mut Ui, _: &mut Icons) {
  let e = Edit::new("#N Glider\nx = 3, y = 3, rule = B3/S23\nbob$2bo$3o!");
  let a = Area::new("A pattern as text", &e).stand(Stand::default().focus(true));
  a.show(ui, Rect::from_min_size(AT, vec2(380.0, a.high(3))));
}

fn table(ui: &mut Ui, icons: &mut Icons) {
  let of = [("asked", 49.0), ("shown", 51.0), ("generations a second", 129.0), ("slower", 55.0), ("", 102.0)].map(|(head, wide)| Column { head, wide, num: !head.is_empty() });
  let t = Table::new("What each frame rate costs", &of);
  t.heads(ui, icons, Rect::from_min_size(AT, vec2(386.0, 26.0)));
  let rows = [
    ("30", "30", "371,170", "0 %", 0.0),
    ("60", "60", "357,950", "4 %", 0.04),
    ("120", "120", "348,800", "6 %", 0.06),
    ("240", "240", "361,590", "3 %", 0.03),
    ("500", "493", "244,180", "34 %", 0.34),
    ("no cap", "576", "199,090", "46 %", 0.46),
  ];
  for (i, (a, b, c, d, k)) in rows.into_iter().enumerate() {
    let on = a == "240";
    let slower = if k == 0.0 { Cell::Dim(d) } else { Cell::Num(d) };
    let r = Rect::from_min_size(AT + vec2(0.0, 26.0 + 24.0 * i as f32), vec2(386.0, 24.0));
    t.row(ui, icons, r, a, &[Cell::Num(a), Cell::Num(b), Cell::Num(c), slower, Cell::Share(k, if on { Ink::hot() } else { Ink::holo2() })], on, false);
  }
}

fn data(ui: &mut Ui, icons: &mut Icons) {
  let of = [("command", 172.0), ("key", 93.0), ("where", 191.0), ("", 144.0)].map(|(head, wide)| Column { head, wide, num: false });
  let t = Table::new("The keys", &of).sorted(Some(0));
  t.heads(ui, icons, Rect::from_min_size(AT, vec2(600.0, 26.0)));
  let rows = [
    ("play", "Play or pause", "Space", "anywhere but a text field"),
    ("step-forward", "Step one generation", ".", "anywhere"),
    ("crosshair-2-dot", "Cell cursor on or off", "C", "viewport"),
    ("radar", "Follow what moves", "G", "viewport"),
    ("layout-grid", "Tiles and strips of plain cells", "O T", "viewport"),
    ("sliders-horizontal", "Settings…", "Ctrl+,", "anywhere"),
  ];
  for (i, (icon, name, key, place)) in rows.into_iter().enumerate() {
    let r = Rect::from_min_size(AT + vec2(0.0, 26.0 + 30.0 * i as f32), vec2(600.0, 30.0));
    let changed = name == "Follow what moves";
    let cap = Keycap::new(key).of(if changed { Of::Changed } else { Of::Plain });
    t.row(ui, icons, r, name, &[Cell::Named(icon, name), Cell::Key(cap), Cell::Dim(place), Cell::None], name.starts_with("Cell"), changed);
  }
}

fn facts(ui: &mut Ui, icons: &mut Icons) {
  let mut y = AT.y;
  let w = 360.0;
  for (head, of) in [
    ("speed", vec![("Generations a second", "22,690"), ("The last stride", "36 generations in 1.81 ms"), ("Frames a second", "491")]),
    ("engines", vec![("Holds the state", "CPU tiles"), ("Races held", "3"), ("The GPU's engines", "not used")]),
  ] {
    facts_head(ui, Rect::from_min_size(pos2(AT.x, y), vec2(w, 12.0)), head, None);
    y += 19.0;
    for (n, v) in of {
      fact(ui, Rect::from_min_size(pos2(AT.x, y), vec2(w, 15.0)), n, Now::Is(v));
      y += 22.0;
    }
    y += 7.0;
  }
  let b = Button::new("Race the engines now", "Race now").icon("flag").key(Some("X")).small().at(ui, icons, pos2(AT.x, y + 8.0));
  Button::new("Copy the reading", "Copy").icon("copy").key(Some("Ctrl+C")).small().at(ui, icons, pos2(b.rect.max.x + 8.0, y + 8.0));
}

fn log(ui: &mut Ui, icons: &mut Icons) {
  let _ = &icons;
  let mut x = AT.x;
  for (n, on) in [("strides", false), ("races", true), ("trials", true), ("the recursion's flight", true), ("slow work", true)] {
    let r = Check::new(&format!("Show {n}"), n, on).at(ui, pos2(x, AT.y));
    x = r.rect.max.x + 17.0;
  }
  let hot = Ink::hot();
  let (h, pink, warn) = (Ink::holo2(), Ink::eng("recursion"), Ink::warn());
  let rows = [
    ("0.000 s", "trials", h, "HostCells against Host from generation 0", None),
    ("0.006 s", "races", h, "4 generations, recursion false, plain cells true; 4 run by HostCells", Some(0.61)),
    ("0.075 s", "flight", pink, "2^11 generations to 8,128; next 2^8; 13 MB, 174,188 nodes", Some(21.42)),
    ("0.076 s", "late frames", warn, "after the one before, generation 8,128", Some(22.25)),
    ("0.363 s", "slow work", hot, "table grown at once: 524,288 to 1,048,576 slots, 8 MB, 393,216 nodes placed", Some(15.32)),
  ];
  for (i, (when, kind, ink, words, took)) in rows.into_iter().enumerate() {
    Record { when, kind, ink, words, took }.show(ui, Rect::from_min_size(AT + vec2(0.0, 29.0 + 17.0 * i as f32), vec2(620.0, 17.0)));
  }
}

fn legend(ui: &mut Ui, icons: &mut Icons) {
  let w = 400.0;
  let parts = [
    "a tile of 64 × 64 cells; stronger, stepped by the last generation",
    "a strip of its four rows, filled where it was stepped",
    "a bar at a strip that came out changed",
    "a dot on a tile the next generation steps",
  ];
  let m = Meaning { colour: Ink::eng("tiles"), name: "Tiles and strips", parts: &parts, now: 0 };
  let h = m.high(ui.painter(), w);
  let r = Rect::from_min_size(AT, vec2(w, h));
  let p = m.show(ui, r);
  Pen::of(ui).icon(icons, "layout-grid", p.lamp.min + Vec2::splat(2.0), 20.0, m.colour);
  let m = Meaning { colour: Ink::glow(), name: "Changed cells", parts: &["each cell whose state differs from the frame before"], now: 0 };
  let p = m.show(ui, Rect::from_min_size(AT + vec2(0.0, h + 3.0), vec2(w, m.high(ui.painter(), w))));
  Pen::of(ui).icon(icons, "diff", p.lamp.min + Vec2::splat(2.0), 20.0, m.colour);
}

fn dialog(ui: &mut Ui, icons: &mut Icons) {
  let r = Rect::from_min_size(AT, vec2(620.0, 352.0));
  let d = Dialog { title: "Screensaver", icon: "monitor-play", badges: &["5 entries", "45 min a round"], foot: "Every change is in force at once." };
  let (on, _) = d.show(ui, icons, r);
  controls::draw::stand_on(ui, on);
  let b = Dialog::body(r);
  let round = [("Entry 1", 10.0), ("Entry 2", 10.0), ("Entry 3", 10.0), ("Entry 4", 10.0), ("Entry 5", 5.0)];
  lanes(ui, Rect::from_min_size(b.min, vec2(b.width(), 20.0)), &round, Some(1));
  Switch::new("Shuffle", false).at(ui, pos2(b.min.x, b.max.y - 20.0));
  let f = r.max.y - Dialog::FOOT + 11.0;
  let c = Button::new("Cancel", "Cancel").least(96.0).up_to(ui, icons, pos2(r.max.x - 24.0, f));
  Button::new("OK", "OK").kind(Kind::Main).least(96.0).up_to(ui, icons, pos2(c.rect.min.x - 10.0, f));
}

fn ask(ui: &mut Ui, icons: &mut Icons) {
  let w = 410.0;
  let a = Ask {
    icon: "rotate-ccw",
    title: "Put every setting back?",
    bold: "7 settings",
    words: "go to what the program ships. Until the window is closed, Cancel takes this back too.",
    warn: true,
    more: 0.0,
    then: &[],
  };
  let h = a.high(ui.painter(), w);
  let p = a.show(ui, icons, Rect::from_min_size(AT, vec2(w, h)));
  let inner = |ui: &mut Ui| {
    let mut u = ui.new_child(egui::UiBuilder::new().max_rect(ui.max_rect()));
    controls::draw::stand_on(&mut u, p.on);
    u
  };
  let u = inner(ui);
  let b = Button::new("Put all of them back", "Put all of them back").kind(Kind::Warn).at(&u, icons, p.answers.min);
  Button::new("Keep them", "Keep them").kind(Kind::Quiet).at(&u, icons, pos2(b.rect.max.x + 8.0, p.answers.min.y));
  let then = [(false, "Changed over, "), (true, "Follow what moves"), (false, " has no key. Swapped, it has "), (true, "C"), (false, ".")];
  let a = Ask { icon: "keyboard", title: "G is taken in the viewport", bold: "", words: "", warn: false, more: 58.0, then: &then };
  let at = AT + vec2(0.0, h + 18.0);
  let p = a.show(ui, icons, Rect::from_min_size(at, vec2(w, a.high(ui.painter(), w))));
  let u = inner(ui);
  let pen = Pen::of(&u);
  let cap = Keycap::new("G").large().draw(&pen, p.more.min + vec2(0.0, 9.0));
  change_over(&pen, cap.max.x, cap.center().y, "Follow what moves", "Cell cursor on or off");
  let b = Button::new("Change over", "Change over").kind(Kind::Main).at(&u, icons, p.answers.min);
  let b = Button::new("Swap the two", "Swap the two").at(&u, icons, pos2(b.rect.max.x + 8.0, p.answers.min.y));
  Button::new("Leave it", "Leave it").kind(Kind::Quiet).at(&u, icons, pos2(b.rect.max.x + 8.0, p.answers.min.y));
}

fn toast(ui: &mut Ui, icons: &mut Icons) {
  let w = 520.0;
  let all = [
    Toast { tag: "kept", icon: "bookmark-plus", words: "View 2; ’ 2 comes back to it.", ..Default::default() },
    Toast { said: Said::Work, tag: "reading", words: "metapixel-galaxy.mc.gz", then: "12,288 of 33,554 KB", done: Some(0.37), ..Default::default() },
    Toast {
      said: Said::Refused,
      tag: "not opened",
      icon: "triangle-exclamation-point",
      bold: "counter.rle, line 14:",
      words: "state 33, and Hutton32b has 32.",
      then: "The universe on screen is unchanged.",
      key: Some("Esc"),
      done: None,
    },
  ];
  let mut y = AT.y + 14.0;
  for (i, t) in all.iter().enumerate() {
    let h = t.high(ui.painter(), w);
    t.show(ui, icons, Rect::from_min_size(pos2(AT.x, y), vec2(w, h)), if i == 0 { 14.0 } else { 0.0 }, t.words);
    y += h + 16.0;
  }
}

fn colour(ui: &mut Ui, icons: &mut Icons) {
  let c = Color32::from_rgb(89, 89, 255);
  Colour::new("State 9", c).open(true).at(ui, AT);
  let e = Edit::new(written(c));
  Colours::new("State 9", Hsv::of(c, Hsv::default()), Color32::from_rgb(138, 138, 255), &e).of("9").at(ui, icons, AT + vec2(0.0, 30.0));
}

fn bind(ui: &mut Ui, icons: &mut Icons) {
  let _ = &icons;
  Bind::new("Every frame's time", "Shift+I").at(ui, AT);
  Bind::new("Another", "").waiting(true).at(ui, AT + vec2(0.0, 38.0));
  Bind::new("Follow what moves", "G").of(Of::Changed).at(ui, AT + vec2(0.0, 76.0));
  Bind::new("Go to a cell", "C").of(Of::Taken).at(ui, AT + vec2(0.0, 114.0));
}

fn tip(ui: &mut Ui, _: &mut Icons) {
  let about = "GPU kernels compiling: the rule’s programs for the graphics card are being built, up to a minute the first time a rule is seen; the universe plays on the processor meanwhile.";
  let w = ui.max_rect();
  let thing = |y: f32| Rect::from_min_size(AT + vec2(0.0, y), vec2(12.0, 1.0));
  Tip::new("Race the engines now").key(Some("X")).draw(ui.painter(), Hangs::From(thing(0.0)), w);
  Tip::new("Back to view 1 to 9").key(Some("' 1–9")).why(Some("no view is kept for this pattern")).draw(ui.painter(), Hangs::From(thing(61.0)), w);
  Tip::new("In the background").body(Some(about)).draw(ui.painter(), Hangs::From(thing(143.0)), w);
}

fn hints(ui: &mut Ui, icons: &mut Icons) {
  let w = ui.max_rect();
  for (i, (icon, l, on)) in
    [("skip-back", "FA", false), ("play", "FS", false), ("step-forward", "FD", false), ("turtle", "FF", false), ("rabbit", "FG", false), ("rocket", "FH", true)]
      .into_iter()
      .enumerate()
  {
    let r = Tool::new(icon, icon).on(on).at(ui, icons, AT + vec2(46.0 * i as f32, 16.0)).rect;
    hint(ui.painter(), r, l, 1, w, false);
  }
  let r = Button::new("Put back", "Put back").small().at(ui, icons, AT + vec2(276.0, 21.0)).rect;
  hint(ui.painter(), r, "FJ", 1, w, false);
  // (rows with others right over them: each has its flag on itself)
  let rows: Vec<Rect> = (0..3).map(|i| Rect::from_min_size(AT + vec2(0.0, 64.0 + TREE_ROW * i as f32), vec2(210.0, TREE_ROW))).collect();
  let of = crowded(&rows);
  assert_eq!(of, [true; 3]);
  for ((r, name), l) in rows.iter().zip(["fractal.rle", "ruletable tests.mc", "squares.rle"]).zip(["FK", "FL", "FA"]) {
    Node { name, words: name, mono: true, ..Default::default() }.show(ui, icons, *r, 0);
    hint(ui.painter(), *r, l, 1, w, true);
  }
}

fn shelf(ui: &mut Ui, icons: &mut Icons) {
  Shelf { of: &[("Open the dial", "gauge"), ("Open the frames", "activity"), ("Open the engines", "cpu"), ("Open the probe", "crosshair-2-dot"), ("Open the log", "logs")] }
    .at(ui, icons, AT);
}

fn titlebar(ui: &mut Ui, icons: &mut Icons) {
  TitleBar { pic: Pic::Icon("library"), title: "Patterns", back: "Dock the panel", maximized: false, stand: Stand::default() }.show(
    ui,
    icons,
    Rect::from_min_size(AT, vec2(480.0, 32.0)),
  );
}

fn range(ui: &mut Ui, _: &mut Icons) {
  for (i, (v, a, b, s, changed)) in [(240.0, 80.0, 400.0, 280.0, true), (250.0, 100.0, 1000.0, 250.0, false)].into_iter().enumerate() {
    let y = AT.y + 54.0 * i as f32;
    let st = Stand::default().changed(changed);
    let (ea, eb) = (format!("{a:.0}"), if b >= 1000.0 { "1,000".to_string() } else { format!("{b:.0}") });
    let sl = Slider::new(if i == 0 { "Paper white" } else { "Mean limit" }, v, a, b).shipped(Some(s)).ends(&ea, &eb).stand(st);
    sl.show(ui, Rect::from_min_size(pos2(AT.x, y), vec2(316.0, Slider::ENDS)));
    Number::new(if i == 0 { "Paper white, in nits" } else { "Mean limit, in nits" }, &format!("{v:.0}"), "nits").stand(st).at(ui, pos2(AT.x + 332.0, y + 8.0));
  }
}

const HUTTON: [u32; 32] = [
  0x303030, 0xff0000, 0xff7d00, 0xff9619, 0xffaf32, 0xffc84b, 0xffe164, 0xfffa7d, 0xfbff00, 0x5959ff, 0x6a6aff, 0x7a7aff, 0x8b8bff, 0x1bb01b, 0x24c824, 0x49ff49, 0x6aff6a,
  0xeb2424, 0xff3838, 0xff4949, 0xff5959, 0xb938ff, 0xbf49ff, 0xc559ff, 0xcb6aff, 0x00ff80, 0xff8040, 0xffff80, 0x21d7d7, 0x1bb0b0, 0x189c9c, 0x158989,
];

fn hutton() -> Vec<Color32> {
  HUTTON.iter().map(|v| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, *v as u8)).collect()
}

fn comb(ui: &mut Ui, _: &mut Icons) {
  let on: Vec<bool> = (0..32).map(|i| !matches!(i, 0 | 13..=16)).collect();
  Comb::new("Which states glow", &hutton(), &on).fixed(&[0]).at(ui, AT, 16);
}

fn selector(ui: &mut Ui, _: &mut Icons) {
  let glow: Vec<Way> = ["those whose share has just moved", "those that carry a one for more than half of the cells", "none"].map(Way::from).into();
  Selector::new("The wires that glow", &glow, 0).seen(2).at(ui, AT + vec2(0.0, 21.0));
  let meet: Vec<Way> = ["Both stay, the last handled in front", "The one handled longer ago gives way"].map(Way::from).into();
  Selector::new("When two panels meet", &meet, 0).at(ui, AT + vec2(397.0, 21.0));
  let cols: Vec<Way> = [("warm", Ink::hot()), ("white", Ink::ink()), ("teal", theme::color("--c-cool2")), ("blue", Ink::holo2())]
    .map(|(words, c)| Way { words, colour: Some(c), ..Default::default() })
    .into();
  Selector::new("The gates' colour", &cols, 2).at(ui, AT + vec2(790.0, 21.0));
  let mut detail: Vec<Way> = ["follows its size", "held at the first: one reading", "held at the second", "held at the third"].map(Way::from).into();
  detail[3].off = Some("the panel is too small for it");
  Selector::new("Its step of detail", &detail, 1).at(ui, AT + vec2(0.0, 172.0));
  let rate: Vec<Way> = ["60", "30", "10", "2", "1"].map(Way::from).into();
  Taps::new("How often its data are fetched, a second", &rate, 0, 64.0).seen(2).at(ui, AT + vec2(397.0, 172.0));
  Selector::new("When two panels meet, again", &meet, 1).stand(Stand::default().focus(true)).at(ui, AT + vec2(790.0, 172.0));
}

fn states(ui: &mut Ui, icons: &mut Icons) {
  let e = Edit::new("4,096");
  let stands = [Stand::default(), over(), Stand::default().seen(Seen::Down), Stand::default().focus(true), Stand::default().changed(true), Stand::default().off(Some("not now"))];
  let c = [Color32::from_rgb(0x59, 0x59, 0xff)];
  for (i, s) in stands.into_iter().enumerate() {
    let x = AT.x + 116.0 + 140.0 * i as f32;
    let y = |k: usize| AT.y + 36.0 + 36.0 * k as f32 + 18.0;
    let n = |t: &str| format!("{t} {i}");
    if i != 4 {
      Button::new(&n("button"), "Test card").stand(s).at(ui, icons, pos2(x, y(0) - 14.0));
      if i < 4 {
        Button::new(&n("main"), "OK").kind(Kind::Main).stand(s).at(ui, icons, pos2(x, y(1) - 14.0));
        Tool::new(&n("on"), "lightbulb").on(true).stand(s).at(ui, icons, pos2(x, y(3) - 16.0));
      }
      Tool::new(&n("tool"), "scan").stand(s).at(ui, icons, pos2(x, y(2) - 16.0));
    }
    if i != 2 {
      Field::new(&n("field"), &e).stand(s).show(ui, icons, Rect::from_min_size(pos2(x, y(4) - 11.5), vec2(112.0, 23.0)));
      Select::new(&n("select"), "by kind", (0, 3)).stand(s).show(ui, icons, Rect::from_min_size(pos2(x, y(5) - 11.5), vec2(118.0, 23.0)));
      Number::new(&n("figure"), "250", "nits").stand(s).at(ui, pos2(x, y(6) - 11.5));
    }
    if !matches!(i, 2 | 4) {
      Switch::new(&n("switch on"), true).stand(s).at(ui, pos2(x, y(7) - 10.0));
      Switch::new(&n("switch off"), false).stand(s).at(ui, pos2(x, y(8) - 10.0));
      Check::new(&n("check"), "races", matches!(i, 0 | 3)).stand(s).at(ui, pos2(x, y(10) - 8.0));
      Check::new(&n("check that is on"), "races", true).stand(s).at(ui, pos2(x, y(11) - 8.0));
    }
    if i == 0 {
      // (under the pointer it is held by `whatever_can_be_pressed_answers_the_pointer`)
      menu_title(ui, pos2(x, y(9) - 14.0), "Overlays", false);
    }
    if i < 4 {
      let tile = |k: usize| Rect::from_min_size(pos2(x, y(k) - 15.0), Tile::SMALL);
      Tile::new(&n("tile"), "3").stand(s).show(ui, tile(15));
      Tile::new(&n("tile in use"), "3").on(true).stand(s).show(ui, tile(16));
      Tile::new(&n("tile of nothing"), "7").empty(true).stand(s).show(ui, tile(17));
    }
    Slider::new(&n("slider"), 40.0, 0.0, 100.0).stand(s).show(ui, Rect::from_min_size(pos2(x, y(12) - 10.0), vec2(122.0, 20.0)));
    if matches!(i, 0 | 1 | 5) {
      let of = ["All", "Changed"].map(Choice::from);
      let g = n("choice");
      let g = Seg::new(&g, &of, 0).stand(Stand { seen: Seen::Live, ..s });
      if i == 1 { g.seen(1) } else { g }.at(ui, icons, pos2(x, y(14) - 11.5));
    }
    // (the two rows of lamps are the console's own drawing)
    if !matches!(i, 2 | 4) {
      Comb::new(&n("state"), &c, &[i != 5]).stand(s).at(ui, pos2(x, y(20) - 17.0), 16);
    }
  }
}

fn code(ui: &mut Ui, _: &mut Icons) {
  let text = std::fs::read_to_string(ghl_ui::files::repo().join("ghl/src/rule/generated/Hutton32b.rule")).expect("the rule's text");
  let lines: Vec<&str> = text.lines().collect();
  let last = lines.iter().rposition(|l| l.starts_with("var ")).expect("its variables");
  let mut inside = false;
  let teal = theme::color("--c-cool2");
  let inks: Vec<Option<Color32>> = lines
    .iter()
    .map(|l| {
      inside |= l.starts_with('@');
      match l.trim() {
        "" => None,
        t if t.starts_with('#') => Some(Ink::ink3()),
        t if t.starts_with('@') => Some(Ink::hot()),
        t if t.starts_with("var ") => Some(teal),
        _ => Some(if inside { Ink::holo2() } else { Ink::ink2() }),
      }
    })
    .collect();
  let shown = 11;
  let pieces: Vec<[(Color32, &str); 1]> = (last - 1..last - 1 + shown).map(|i| [(inks[i].unwrap_or(Ink::ink2()), lines[i])]).collect();
  let of: Vec<CodeLine> = pieces.iter().enumerate().map(|(k, p)| CodeLine { number: last + k, pieces: p }).collect();
  let map = map_of(lines.iter().zip(&inks).map(|(l, c)| (l.len(), *c)), Code::map_high(177.0));
  Code::new("the rule's text", &of, last - 1, lines.len(), &map).show(ui, Rect::from_min_size(AT, vec2(460.0, 177.0)));
}

/// Every picture: its name on the kit's page, its box there, and what draws it.
const PICTURES: [(&str, (f32, f32), Draw); 25] = [
  ("menu", (480.0, 403.0), menu),
  ("palette", (680.0, 421.0), palette),
  ("palette-value", (680.0, 266.0), palette_value),
  ("combo", (480.0, 249.0), combo),
  ("typing", (580.0, 160.0), typing),
  ("area", (580.0, 177.0), area),
  ("code", (580.0, 271.0), code),
  ("table", (580.0, 271.0), table),
  ("data", (680.0, 327.0), data),
  ("facts", (480.0, 327.0), facts),
  ("log", (680.0, 252.0), log),
  ("legend", (480.0, 252.0), legend),
  ("dialog", (680.0, 398.0), dialog),
  ("ask", (480.0, 380.0), ask),
  ("toast", (580.0, 288.0), toast),
  ("colour", (580.0, 288.0), colour),
  ("bind", (580.0, 290.0), bind),
  ("tip", (580.0, 290.0), tip),
  ("hint", (580.0, 182.0), hints),
  ("shelf", (580.0, 182.0), shelf),
  ("titlebar", (580.0, 140.0), titlebar),
  ("range", (580.0, 140.0), range),
  ("comb", (580.0, 106.0), comb),
  ("states", (1180.0, 835.0), states),
  ("selector", (1180.0, 314.0), selector),
];

/// Every control is drawn as the pictures kept have it, which were held beside the kit's page. (`GHL_CONTROLS=2`: at two pixels a point into
/// target/tmp/controls, to be laid beside the page's.)
#[test]
fn the_controls_as_the_kit_draws_them() {
  let ppp: f32 = std::env::var("GHL_CONTROLS").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
  let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("controls");
  std::fs::create_dir_all(&dir).expect("the controls' folder");
  let mut all: Vec<(&str, image::RgbaImage)> = Vec::new();
  for (name, (w, h), draw) in PICTURES {
    let p = picture(vec2(w, h), ppp, draw);
    if ppp > 1.0 {
      p.save(dir.join(format!("{name}.png"))).expect("the control's picture");
    }
    all.push((name, p));
  }
  if ppp > 1.0 {
    return;
  }
  // all of them on one sheet, in rows
  let (mut x, mut y, mut row) = (0u32, 0u32, 0u32);
  let mut sheet = image::RgbaImage::new(1180, 2600);
  let mut most = 0;
  for (_, p) in &all {
    if x + p.width() > sheet.width() {
      (x, y, row) = (0, y + row + 8, 0);
    }
    image::imageops::replace(&mut sheet, p, x as i64, y as i64);
    x += p.width() + 8;
    row = row.max(p.height());
    most = y + row;
  }
  webp_snapshot(&image::imageops::crop_imm(&sheet, 0, 0, sheet.width(), most).to_image(), "controls");
}

/// What the pointer does with a switch, a slider, a list and a field comes back as what was asked for, and one that cannot be used now asks
/// for nothing.
#[test]
fn what_is_done_to_a_control_comes_back_and_what_cannot_be_used_does_nothing() {
  common::no_layers();
  thread_local!(static SAID: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) });
  let said = || SAID.with(|s| std::mem::take(&mut *s.borrow_mut()));
  let mut icons = Icons::default();
  let mut fonts = false;
  let mut h = Harness::builder().with_size(vec2(600.0, 400.0)).build_ui(move |ui| {
    if !std::mem::replace(&mut fonts, true) {
      theme::install(ui.ctx(), None);
      ui.ctx().request_repaint();
      return;
    }
    let say = |t: String| SAID.with(|s| s.borrow_mut().push(t));
    if Switch::new("Halo", true).at(ui, pos2(20.0, 20.0)).clicked() {
      say("halo off".into());
    }
    if Switch::new("HDR output", false).stand(Stand::default().off(Some("the display is not in HDR"))).at(ui, pos2(120.0, 20.0)).clicked() {
      say("hdr on".into());
    }
    if let Some(v) = Slider::new("Paper white", 240.0, 80.0, 400.0).step(10.0).show(ui, Rect::from_min_size(pos2(20.0, 60.0), vec2(320.0, 20.0))).1 {
      say(format!("paper {v}"));
    }
    let rows = [
      Row { words: "by kind", tap: Tap::Closed, ..Default::default() },
      Row { words: "by depth", ..Default::default() },
      Row { words: "one colour", off: Some("the panel is too small"), ..Default::default() },
    ];
    let l = List::new("colours", &rows);
    for (i, r) in l.show(ui, &mut icons, Rect::from_min_size(pos2(20.0, 100.0), vec2(200.0, l.high()))) {
      if r.clicked() {
        say(format!("colours {i}"));
      }
    }
    let e = Edit::new("squares.rle");
    let t = Field::new("A pattern", &e).stand(Stand::default().focus(true)).clears(true).show(ui, &mut icons, Rect::from_min_size(pos2(300.0, 100.0), vec2(240.0, 23.0)));
    if let Some(at) = t.at {
      say(format!("{at:?}"));
    }
    if t.clear.is_some_and(|c| c.clicked()) {
      say("clear".into());
    }
  });
  h.run_steps(3);
  h.get_by_label("Halo").click();
  h.run_steps(2);
  assert_eq!(said(), ["halo off"]);
  h.get_by_label("HDR output").click();
  h.run_steps(2);
  assert!(said().is_empty(), "a switch that cannot be used now");
  // the scale pressed a quarter of the way along
  let press = |h: &mut Harness<'_>, at: Pos2| {
    h.hover_at(at);
    h.run_steps(1);
    for pressed in [true, false] {
      h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
      h.run_steps(1);
    }
  };
  press(&mut h, pos2(100.0, 70.0));
  assert!(said().contains(&"paper 160".to_string()));
  h.get_by_label("by depth").click();
  h.get_by_label("one colour").click();
  h.run_steps(2);
  assert_eq!(said(), ["colours 1"]);
  // a press at the field's end puts the caret there, one at its beginning before the first letter
  press(&mut h, pos2(480.0, 111.0));
  press(&mut h, pos2(311.0, 111.0));
  let s = said();
  assert!(s.contains(&"Put(11, false)".to_string()) && s.contains(&"Put(0, false)".to_string()), "{s:?}");
  h.get_by_label("Take the words away").click();
  h.run_steps(2);
  assert_eq!(said(), ["clear"]);
}

/// A press at a point, the pointer moved by so much with the button held, and let go of there.
fn drag(h: &mut Harness<'_>, at: Pos2, by: Vec2) {
  let button = |pos: Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
  h.hover_at(at);
  h.run_steps(1);
  h.event(button(at, true));
  h.run_steps(1);
  for k in 1..=4 {
    h.hover_at(at + by * (k as f32 / 4.0));
    h.run_steps(1);
  }
  h.event(button(at + by, false));
  h.run_steps(3);
}

/// What follows its foot goes back by its thumb and stays there; a thumb is held where it is taken; and a room lower than a thumb, or of no height at
/// all, is one like any other.
#[test]
fn what_scrolls_is_moved_by_its_thumb_and_reaches_its_end_in_any_room() {
  common::no_layers();
  thread_local!(static AT: RefCell<[f32; 4]> = const { RefCell::new([0.0; 4]) });
  let at = |k: usize| AT.with(|s| s.borrow()[k]);
  // a room of 200 with 1,000 in it, one of 200 with 240, one of 26 with 130, and one of none
  let rooms = [(20.0, 200.0, 1000.0), (120.0, 200.0, 240.0), (220.0, 26.0, 130.0), (320.0, -5.0, 130.0)];
  let mut h = Harness::builder().with_size(vec2(500.0, 300.0)).build_ui(move |ui| {
    for (k, (x, high, whole)) in rooms.into_iter().enumerate() {
      let r = Rect::from_min_size(pos2(x, 20.0), vec2(80.0, high));
      let name = format!("room {k}");
      let of = Scroll::new(&name).follow(k != 1).show(ui, r, r, |ui, _| ui.set_height(whole));
      AT.with(|s| s.borrow_mut()[k] = of.at);
    }
  });
  h.run_steps(4);
  assert_eq!([at(0), at(1), at(2)], [800.0, 0.0, 104.0], "at the foot where it follows, the last of it in view however low the room");
  // the first one's thumb is 40 high at the foot of 200: 80 up is half its way
  drag(&mut h, pos2(94.0, 215.0), vec2(0.0, -80.0));
  assert!((at(0) - 400.0).abs() < 1.0, "it stays where it was let go: {}", at(0));
  // the second's is 166 high: taken near its lower end and let go at once it is where it was; moved by all its way, so is the page
  drag(&mut h, pos2(194.0, 180.0), Vec2::ZERO);
  assert_eq!(at(1), 0.0);
  drag(&mut h, pos2(194.0, 180.0), vec2(0.0, 50.0));
  assert_eq!(at(1), 40.0);
}

/// What is found in a name that is cut short is lit as far as the name goes, wherever it is cut.
#[test]
fn a_name_is_cut_anywhere_and_what_is_found_in_it_lit_up_to_there() {
  common::no_layers();
  thread_local!(static WIDE: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) });
  let mut fonts = false;
  let mut h = Harness::builder().with_size(vec2(400.0, 100.0)).build_ui(move |ui| {
    if !std::mem::replace(&mut fonts, true) {
      theme::install(ui.ctx(), ghl_ui::files::windows_font("CascadiaMono.ttf"));
      ui.ctx().request_repaint();
      return;
    }
    let pen = Pen::of(ui);
    WIDE.with(|w| w.borrow_mut().clear());
    for (name, font) in
      [("hutton32b_8bit_counter.rle", egui::FontId::new(11.5, egui::FontFamily::Monospace)), ("AbsoluteTurmite_1N10S\u{2212}\u{e9}t\u{e9}", egui::FontId::proportional(12.0))]
    {
      let bounds: Vec<usize> = name.char_indices().map(|(i, _)| i).chain([name.len()]).collect();
      for room in (0..=200).step_by(9) {
        for (k, &from) in bounds.iter().enumerate() {
          for &to in &bounds[k..(k + 4).min(bounds.len())] {
            let (r, cut) = found_text(&pen, 10.0, (50.0, 12.0), name, font.clone(), Color32::WHITE, std::slice::from_ref(&(from..to)), room as f32);
            // (an ellipsis is there in the narrowest)
            if cut && room >= 18 {
              WIDE.with(|w| w.borrow_mut().push(r.width() - room as f32));
            }
          }
        }
      }
    }
  });
  h.run_steps(3);
  let over = WIDE.with(|w| w.borrow().iter().copied().fold(f32::MIN, f32::max));
  assert!((-20.0..=0.1).contains(&over), "a name cut fits its room: {over} over it");
}

/// A tip is in the window it is of, all of it, however narrow that is and however long what it says: its name takes more lines there, the key after
/// the last of them.
#[test]
fn a_tip_is_within_its_window_however_long_its_name() {
  common::no_layers();
  thread_local!(static TIPS: RefCell<Vec<(Rect, Rect, usize)>> = const { RefCell::new(Vec::new()) });
  let mut fonts = false;
  let mut h = Harness::builder().with_size(vec2(1200.0, 700.0)).build_ui(move |ui| {
    if !std::mem::replace(&mut fonts, true) {
      theme::install(ui.ctx(), ghl_ui::files::windows_font("CascadiaMono.ttf"));
      ui.ctx().request_repaint();
      return;
    }
    TIPS.with(|t| t.borrow_mut().clear());
    let long = "Locked on 12, -3: let the panel follow the cursor again (Selection), and what is said of it after that goes on for a while";
    for w in [240.0, 288.0, 320.0, 560.0, 1200.0] {
      let window = Rect::from_min_size(Pos2::ZERO, vec2(w, 700.0));
      for name in
        ["Play or pause", "Lock the panel on the cells it shows (Selection)", long, "C:\\patterns\\a_name_with_no_space_in_it_that_is_longer_than_any_line_of_a_tip_is.mc.gz"]
      {
        for at in [pos2(4.0, 60.0), pos2(w - 30.0, 60.0), pos2(w - 30.0, 640.0)] {
          let thing = Rect::from_min_size(at, vec2(22.0, 22.0));
          for hangs in [Hangs::From(thing), Hangs::At(at), Hangs::Over(at)] {
            let tip = Tip::new(name).key(Some("P K")).body(Some("Drag it onto the cells to lock the panel there"));
            let r = tip.draw(ui.painter(), hangs, window).r;
            TIPS.with(|t| t.borrow_mut().push((r, window, name.len())));
          }
        }
      }
    }
  });
  h.run_steps(3);
  TIPS.with(|t| {
    let t = t.borrow();
    assert_eq!(t.len(), 5 * 4 * 3 * 3, "guard: every one drawn");
    for (r, window, n) in t.iter() {
      assert!(window.contains_rect(*r), "{r:?} in {window:?}, a name of {n}");
    }
    // in a wide window a name of some words is still one line
    assert!(t.iter().any(|(r, w, n)| w.width() == 1200.0 && *n == 48 && r.height() < 60.0));
  });
}

/// Whatever has a letter in the keys' mode, which is whatever a person can press, answers the pointer: something of it, or right round it, is drawn otherwise
/// while the pointer is on it, but for what is chosen already, among a few or in a list, and what cannot be used now. Over the main window with every kind of panel, a menu, the palette, the settings' pages, the question before all of them
/// are put back, the Rules window, the keys panel.
/// spec: own.window
#[test]
fn whatever_can_be_pressed_answers_the_pointer() {
  use common::e2e::*;
  use ghl_ui::{
    app::{pages::Section, App, Command, PanelCmd, SettingCmd},
    board::{PanelId, Place, Shown},
    vis::VisId,
  };
  type Scene = (&'static str, Box<dyn Fn(&mut App)>);
  let act = |a: &'static str| move |app: &mut App| app.apply(Command::act(a));
  let page = |s: Section| move |app: &mut App| app.settings_at(s);
  let sized = |id: PanelId, x: f32, w: f32, h: f32| {
    move |app: &mut App| {
      let window = app.size;
      let p = app.settings.board.panel_mut(id);
      (p.shown, p.place) = (Shown::Open, Place::of(Rect::from_min_size(pos2(x, 400.0), vec2(w, h)), window));
      app.apply(Command::Panel(PanelCmd::Raise(id)));
    }
  };
  let scenes: Vec<Scene> = vec![
    ("the window", Box::new(|_| {})),
    ("the engines", Box::new(sized(PanelId::Engines, 700.0, 520.0, 460.0))),
    ("the log", Box::new(sized(PanelId::Log, 700.0, 720.0, 420.0))),
    ("the cursor", Box::new(sized(PanelId::Probe, 700.0, 364.0, 420.0))),
    ("the palette", Box::new(act("keys.palette"))),
    ("the light", Box::new(page(Section::Light))),
    ("the frame rate", Box::new(page(Section::Frames))),
    ("the screen", Box::new(page(Section::Screen))),
    ("the scale", Box::new(page(Section::Scale))),
    ("the dial's settings", Box::new(page(Section::Panel(PanelId::Dial)))),
    ("a visual's settings", Box::new(page(Section::Panel(PanelId::Vis(VisId::Network))))),
    (
      "the question",
      Box::new(|a: &mut App| {
        a.settings.theme.halo = !a.settings.theme.halo;
        a.settings_at(Section::Light);
        a.apply(Command::Setting(SettingCmd::AskAll));
      }),
    ),
    ("the rules", Box::new(act("rules.open"))),
    ("the keys panel", Box::new(act("keys.help"))),
  ];
  let mut mute = Vec::new();
  let mut pressed = std::collections::BTreeSet::new();
  for (name, make) in &scenes {
    let mut a = common::app_shipped(1920.0, 1080.0);
    make(&mut a);
    let (mut h, rs) = harness(a);
    for _ in 0..40 {
      h.run_steps(1);
      std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // (a tip is not the answer of what it is a tip of: none comes)
    h.ctx.all_styles_mut(|s| (s.interaction.tooltip_delay, s.interaction.tooltip_grace_time) = (1e6, 0.0));
    let shot = |h: &mut Harness<'static, World>, at: Pos2| {
      h.hover_at(at);
      h.run_steps(2);
      prepare(h, &rs);
      h.render().expect("a render")
    };
    let all: Vec<(String, Rect)> = h.state().app.controls.iter().map(|c| (c.label.clone(), c.rect)).collect();
    assert!(all.len() > 20, "guard: {name}: {} things to press", all.len());
    for (label, r) in all {
      // (each once, where it comes first: the strip's tools are there in every scene)
      if !pressed.insert(label.clone()) || !Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0)).contains_rect(r) {
        continue;
      }
      // from right beside it, in the same panel, onto it; but for the arrow, which the harness paints itself
      let at = [pos2(r.min.x - 19.0, r.center().y), r.center()];
      let [beside, on] = at.map(|p| shot(&mut h, p));
      let arrows = at.map(|p| Rect::from_min_max(p - vec2(2.0, 2.0), p + vec2(16.0, 22.0)));
      let q = r.expand(2.0);
      let other = (q.min.y.max(0.0) as u32..q.max.y.min(1079.0) as u32)
        .flat_map(|y| (q.min.x.max(0.0) as u32..q.max.x.min(1919.0) as u32).map(move |x| (x, y)))
        .filter(|&(x, y)| !arrows.iter().any(|a| a.contains(pos2(x as f32, y as f32))))
        .filter(|&(x, y)| (0..3).any(|k| beside.get_pixel(x, y).0[k].abs_diff(on.get_pixel(x, y).0[k]) > 5))
        .count();
      // (a setting that cannot be used now has its reason among the page's; what a reader of the screen is told of it has its value too)
      let page = h.state().app.scene().settings.map(|s| s.page.clone());
      let off = page.iter().flat_map(|p| &p.groups).flat_map(|g| &g.rows).any(|(_, r)| label.starts_with(r.setting.name.as_str()) && r.setting.enabled.is_err());
      let still = off
        || h.query_all_by_label_contains(label.as_str()).any(|n| {
          let n = n.accesskit_node();
          let one_of = !matches!(n.role(), Role::CheckBox | Role::Switch);
          n.is_disabled() || one_of && n.toggled() == Some(egui::accesskit::Toggled::True)
        });
      if other < 3 && !still {
        mute.push(format!("{name}: {label} at {r:?}: {other}"));
      }
    }
  }
  assert!(pressed.len() > 200, "guard: {} things pressed", pressed.len());
  assert!(mute.is_empty(), "{} of {} do not answer the pointer: {mute:#?}", mute.len(), pressed.len());
}
