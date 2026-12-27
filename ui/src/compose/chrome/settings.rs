//! The settings window as its drawing has it (ui/spec.html, The settings window; ui/tools/mock_settings.py): on a float plate its head; at its
//! left the field that finds a setting and the tree of their groups; at its right the page of the group chosen, a row a setting; at its foot how
//! many were changed, OK and Cancel. Where there is room for one column alone, it shows the tree or the page, whichever has the keys.

use controls::{
  crumbs, empty, wire, wires, Badge, Button, Choice, Comb, Edit, End, Field as Line, Fold, Found, Hangs, Kind, List, Node, Note, Number, Pen, Rate, Row, Rung, Scroll, Seg, Select,
  Selector, SettingRow, Slider, Stand, Switch, Taps, Tint, Tip, Way, TREE_ROW,
};

use super::*;
use crate::{
  app::{
    pages::{Field, Section, Setting, Value},
    settings_tree::Spot,
    settings_window::{in_figures, Hit, PageScene, Part, RowEnd, RowScene, SettingCmd, SettingsScene, TreeRow},
    values,
  },
  vis_set,
};

/// The column of the field and the tree, at the largest step and at the middle one.
const LEFT: [f32; 2] = [344.0, 264.0];
/// The foot: its buttons of 28, 11 over them and 12 under.
const FOOT: f32 = 51.0;
/// Between two rows of a page.
const GAP: f32 = 2.0;
/// The scale of the frames a second, as wide as it is drawn.
const RATE_WIDE: f32 = 800.0;

/// What a page is made of, from its top down.
enum Piece<'a> {
  Note(&'a Setting),
  Fold(&'a str, usize, bool),
  /// a setting; whether one of its group stands before it
  Row(usize, &'a RowScene, bool),
  /// a button by its own name, with what it does beside it
  Press(usize, &'a RowScene),
  /// a place under one that has no settings
  Into(usize, &'a TreeRow, usize),
}

/// The control a setting is set with.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
  Switch,
  Number,
  States,
  Seg,
  Selector,
  Taps,
  List,
  Text,
  Words,
  Colour,
  Press,
  Rate,
}

/// From one of a row of figures to the next.
const TAP: f32 = 48.0;

fn figure(v: f32) -> String {
  values::decimal(v as f64, 2)
}

/// The ways of a selector: its options, the colours that carry no meaning each in its own.
fn ways(options: &[String]) -> Vec<Way<'_>> {
  let colours = vis_set::are_colours(options);
  options.iter().enumerate().map(|(k, o)| Way { words: o, colour: colours.then(|| crate::compose::vis::free_colour(k as i32)), ..Default::default() }).collect()
}

/// The room a page's row has for its control: beside the name, and under it; none beside it in a row too narrow for the two. Whether it is a row
/// of a window that stands alone.
#[derive(Clone, Copy)]
pub(super) struct Room {
  beside: Option<f32>,
  under: f32,
  alone: bool,
}

impl Room {
  /// The least a row is wide with its control beside the name.
  const LEAST: f32 = 640.0;

  pub(super) fn of(w: f32) -> Room {
    Room { beside: (w >= Self::LEAST).then(|| SettingRow::room(w)), under: w - 52.0, alone: false }
  }
  pub(super) fn alone(w: f32) -> Room {
    Room { beside: Some(SettingRow::ALONE), under: w, alone: true }
  }
}

/// The control of `st`: what it is, how large, and whether it stands under the name.
fn held(p: &egui::Painter, st: &Setting, r: Room) -> (Held, Vec2, bool) {
  let (all, under) = (r.under, r.beside.is_none());
  let room = r.beside.unwrap_or(all.min(SettingRow::CONTROL));
  let least = |held: Held, size: Vec2| (held, size, under || size.x > room);
  match &st.field {
    // (a key and an arrangement have pages of their own: `settings_keys`, `settings_tiles`)
    Field::Switch(_) | Field::Note | Field::Key(_) | Field::Tile(_) => (Held::Switch, Switch::SIZE, under),
    Field::Colour(c) => (Held::Colour, controls::Colour::new(&st.name, c.ink()).size(p), under),
    Field::Words(_) => (Held::Words, vec2(room, WORDS), under),
    Field::Number { .. } => (Held::Number, vec2(room, Slider::ENDS), under),
    Field::States(on) => (Held::States, Comb::size(on.len(), Comb::per(all, on.len())), true),
    Field::Text(_) => (Held::Text, vec2(room, Line::HIGH), under),
    Field::Rate(_) => (Held::Rate, vec2(all.min(RATE_WIDE), Rate::HIGH), true),
    Field::Button => least(Held::Press, Button::new(&st.name, st.press).kind(Kind::Line).size(p)),
    Field::Choice { index, options } => {
      if let Some((figures, _)) = in_figures(&st.field) {
        return least(Held::Taps, vec2(13.0 + TAP * figures.len() as f32, Taps::HIGH));
      }
      if st.field.listed() || options.len() < 2 {
        let now = options.get(*index).map_or("", String::as_str);
        let size = Select::new(&st.name, now, (*index, options.len())).size(p, 150.0);
        return (Held::List, vec2(size.x.min(room), size.y), under);
      }
      if options.len() == 2 {
        let choices: Vec<Choice> = options.iter().map(|o| Choice::from(o.as_str())).collect();
        let size = Seg::new(&st.name, &choices, *index).size(p);
        if size.x <= room {
          return (Held::Seg, size, under);
        }
      }
      let ways = ways(options);
      least(Held::Selector, Selector::new(&st.name, &ways, *index).size(p))
    }
  }
}

/// A line of words that is read where another setting has its control.
const WORDS: f32 = 14.4;

/// Under a field whose words cannot be taken: how far, and how high, what is wrong with them (`.k-why`).
const WHY: (f32, f32) = (4.0, 12.0);

fn why_high(row: &RowScene) -> f32 {
  // (what is wrong with a colour, its picker says)
  if row.wrong.is_some() && !matches!(row.setting.field, Field::Colour(_)) {
    WHY.0 + WHY.1
  } else {
    0.0
  }
}

/// How wide a page's rows are in the window as it is drawn.
const DRAWN: f32 = 1280.0 - LEFT[0] - 24.0 - 26.0;

/// Which control `st` has on a page as wide as the drawing's, by its name: the drawing is told it (`ui/data/settings.json`).
pub fn control_of(p: &egui::Painter, st: &Setting) -> String {
  format!("{:?}", held(p, st, Room::of(DRAWN)).0).to_lowercase()
}

impl Build<'_> {
  /// The settings window (`own.window`) in `rect`, at a step of its detail.
  pub(super) fn settings_panel(&mut self, ui: &mut Ui, rect: Rect, step: usize) {
    let Some(s) = self.scene.settings.clone() else { return };
    self.plate(ui, PanelId::Settings, rect, Bar::None);
    let head = Rect::from_min_max(pos2(rect.min.x + 22.0, rect.min.y + 14.0), pos2(rect.max.x - 100.0, rect.min.y + 44.0));
    self.kit_head(&mut ui.new_child(egui::UiBuilder::new().max_rect(head).layout(ELayout::top_down(Align::Min))), PanelId::Settings.icon(), "SETTINGS");
    if rect.height() <= HEAD {
      return; // minimized: its head on its plate, all there is of it
    }
    let body = Rect::from_min_max(pos2(rect.min.x, rect.min.y + 56.0), pos2(rect.max.x, rect.max.y - FOOT));
    // a press where nothing is takes what is typed, and gives the window the keys
    let still = Instrument::Page.at(ui, Rect::from_min_max(body.min, rect.max), Id::unique("settings: nothing"), "");
    if still.clicked() {
      self.out.intents.push(Command::Setting(SettingCmd::Leave));
    }
    // (its thumbs stand clear of the band along its edge that sizes it)
    let edge = rect.max.x - crate::layout::GRAB_IN + 2.0;
    if step == 0 {
      if s.shows == Part::Page {
        self.settings_page(ui, Rect::from_min_max(pos2(rect.min.x + 22.0, body.min.y), pos2(rect.max.x - 14.0, body.max.y)), edge, &s);
      } else {
        self.settings_left(ui, body, edge, &s, true);
      }
    } else {
      let left = LEFT[2 - step.min(2)];
      let line = Pen::of(ui).mix(Ink::chrome2(), 0.25);
      Pen::of(ui).v(rect.min.x + left - 1.0, body.min.y, body.max.y, line);
      self.settings_left(ui, Rect::from_min_size(body.min, vec2(left, body.height())), edge, &s, false);
      self.settings_page(ui, Rect::from_min_max(pos2(rect.min.x + left + 24.0, body.min.y), pos2(rect.max.x - 26.0, body.max.y)), edge, &s);
    }
    self.settings_foot(ui, Rect::from_min_max(pos2(rect.min.x, rect.max.y - FOOT), rect.max), &s, step);
  }

  /// The field that finds a setting (`own.find`), the switch that leaves the changed ones alone (`own.changed`), the way back for all of them,
  /// and the tree (`own.tree`), its thumb no further right than `edge`; `alone`, where a row leads on to its page.
  fn settings_left(&mut self, ui: &mut Ui, r: Rect, edge: f32, s: &SettingsScene, alone: bool) {
    let act = |c: SettingCmd| Command::Setting(c);
    let name = "Find a setting by its name";
    let field = Rect::from_min_size(pos2(r.min.x + 22.0, r.min.y), vec2(r.width() - 35.0, Line::LARGE));
    let count = s.found.map(|(i, n)| if n == 0 { "none".to_string() } else { format!("{i} of {n}") }).unwrap_or_default();
    let mut f = Line::new(name, &s.find).hint(name).icon("list-filter").large().stand(Stand::default().focus(s.part == Some(Part::Find)));
    f = if s.find.is_empty() { self.keys.of("own.find").map_or(f, |k| f.key(k)) } else { f.count(&count).steps(s.found.is_some_and(|f| f.1 > 1)).clears(true) };
    let t = f.show(ui, self.icons, field);
    self.given(&t.resp, name, act(SettingCmd::Find(None)));
    if let Some(at) = t.at {
      self.out.intents.push(act(SettingCmd::Find(Some(at))));
    }
    for (b, label, key, cmd) in [
      (&t.before, "The setting found before", "Shift+Enter", SettingCmd::Step(false)),
      (&t.after, "The setting found after", "Enter", SettingCmd::Step(true)),
      (&t.clear, "Take the words away", "Esc", SettingCmd::Clear),
    ] {
      if let Some(b) = b {
        self.given(b, label, act(cmd));
        self.tells(b, &Tip::new(label).key(Some(key)), None);
      }
    }
    let y = field.max.y + 8.0;
    let n = s.changed.to_string();
    let of = [Choice::from("All"), Choice { words: "Changed", changed: true, count: Some(&n), ..Default::default() }];
    let seg = Seg::new("Settings shown", &of, usize::from(s.only_changed)).small().at(ui, self.icons, pos2(field.min.x, y));
    for ((resp, only), label) in seg.iter().zip([false, true]).zip(["Show every setting", "Show only the settings changed"]) {
      self.given(resp, label, act(SettingCmd::Only(only)));
    }
    if s.changed > 0 {
      let label = "Put every setting back as shipped";
      let b = Button::new(label, "Put all back").kind(Kind::Quiet).low().up_to(ui, self.icons, pos2(field.max.x, y));
      self.given(&b, label, act(SettingCmd::AskAll));
      if s.asking {
        self.settings_ask(ui, b.rect, s);
      }
    }
    let tree = Rect::from_min_max(pos2(r.min.x + 12.0, y + 20.0 + 10.0), pos2(r.max.x - 1.0, r.max.y - 12.0));
    if s.tree.is_empty() {
      let what = format!("No setting has \u{201c}{}\u{201d} in its name", s.find.trim());
      let (icon, what, way) =
        if s.found.is_some() { ("list-filter", what.as_str(), "Esc takes the words away") } else { ("check", "No setting is changed", "Every one is as the program ships it") };
      empty(ui, self.icons, Rect::from_min_size(tree.min, vec2(tree.width() - 12.0, tree.height().min(180.0))), icon, what, way);
      return;
    }
    let seek = self.moved_to("settings: the tree", (s.seek, s.tree.iter().position(|t| t.on)));
    let on = wires(s.tree.iter().map(|t| t.depth));
    Scroll::new("the settings' groups").show(ui, tree, Rect::from_min_max(tree.min, pos2(tree.max.x.min(edge), tree.max.y)), |ui, view| {
      ui.set_height(TREE_ROW * s.tree.len() as f32);
      let origin = ui.max_rect().min;
      for (i, t) in s.tree.iter().enumerate() {
        let row = Rect::from_min_size(pos2(tree.min.x, origin.y + TREE_ROW * i as f32), vec2(tree.width() - 5.0, TREE_ROW));
        if t.on && seek {
          ui.scroll_to_rect(row.expand2(vec2(0.0, 2.0 * TREE_ROW)), None);
        }
        if row.max.y - origin.y < view.min.y || row.min.y - origin.y > view.max.y {
          continue;
        }
        self.settings_node(ui, row, t, on[i], s.part == Some(Part::Tree) && t.on, alone);
      }
    });
  }

  /// A row of the tree. A press on its chevron, or two on the row, shows its groups or puts them away; else it is chosen.
  fn settings_node(&mut self, ui: &Ui, row: Rect, t: &TreeRow, wires: u64, focus: bool, alone: bool) {
    let label = settings_label(t.spot);
    let holds;
    let end = match t.end {
      RowEnd::None => End::None,
      RowEnd::Holds(n) => {
        holds = n.to_string();
        End::Words(&holds)
      }
      RowEnd::Found(n) => End::Found(n),
      RowEnd::Changed => End::Changed,
    };
    let node = Node { name: &label, words: t.name, depth: t.depth, can: t.can, open: t.open, icon: t.icon, mono: false, lit: &t.lit, end, on: t.on, focus, ..Default::default() };
    let (resp, cut) = node.show(ui, self.icons, row, wires);
    if cut {
      self.tells(&resp, &Tip::new(t.name), None);
    }
    let chevron = row.min.x + 14.0 * t.depth as f32 + 24.0;
    let folds = t.can && (resp.double_clicked() || resp.clicked() && resp.interact_pointer_pos().is_some_and(|q| q.x < chevron));
    let go = if alone { SettingCmd::Into(t.spot) } else { SettingCmd::Go(t.spot) };
    self.lettered(&resp, &label, Command::Setting(go.clone()));
    if folds {
      self.out.intents.push(Command::Setting(SettingCmd::Open(t.spot)));
    } else if resp.clicked() {
      self.out.intents.push(Command::Setting(go));
    }
  }

  /// The page of the group chosen: where it lies, its name and how much of it is changed, and under these its settings, which scroll, their thumb
  /// at `edge`.
  fn settings_page(&mut self, ui: &mut Ui, r: Rect, edge: f32, s: &SettingsScene) {
    let page = &s.page;
    let pen = Pen::of(ui);
    let names: Vec<&str> = page.path.iter().map(|p| p.1).collect();
    let mut y = r.min.y + 2.0;
    for (resp, (spot, name)) in crumbs(ui, self.icons, pos2(r.min.x, y), &names, r.width()).iter().zip(&page.path) {
      self.given(resp, &format!("Up to {name}"), Command::Setting(SettingCmd::Go(*spot)));
    }
    y += 12.0 + 8.0;
    // its name with its badges, and the way back for what is changed on it
    let mid = y + 12.0;
    let (_, changed, found) = page.counts;
    let mut end = r.max.x;
    let spot = page.path.last().map(|p| p.0);
    if changed > 0 && page.into.is_empty() {
      let words = if matches!(spot, Some(Spot::Group(..))) { "Put the group back" } else { "Put the section back" };
      let b = Button::new(words, words).kind(Kind::Quiet).small().up_to(ui, self.icons, pos2(end, mid - 11.5));
      self.given(&b, words, Command::Setting(SettingCmd::Back));
      end = b.rect.min.x - 10.0;
    }
    pen.icon(self.icons, page.icon, pos2(r.min.x, y + 1.0), 22.0, Ink::holo2());
    let words = |n: usize, one: &str| format!("{n} {one}");
    let badges = [
      (page.holds.is_some(), page.holds.clone().unwrap_or_default(), Tint::Plain),
      (changed > 0, words(changed, "changed"), Tint::Hot),
      (s.found.is_some() && found > 0, words(found, "found"), Tint::Cool),
    ];
    let shown: Vec<Badge> = badges.iter().filter(|b| b.0).map(|(_, t, tint)| Badge::new(t, *tint)).collect();
    let taken: f32 = shown.iter().map(|b| b.wide(&pen.p) + 10.0).sum();
    let title = egui::FontId::new(24.0, egui::FontFamily::Proportional);
    let name = names.last().copied().unwrap_or_default();
    let mut x = pen.text_in(r.min.x + 32.0, Align::Min, (mid, 24.0), theme::job(name, title, Ink::glow()), (end - taken - 16.0 - r.min.x - 32.0).max(60.0)).0.max.x + 16.0;
    for b in shown {
      if x + b.wide(&pen.p) <= end {
        x = b.draw(&pen, x, mid).max.x + 10.0;
      }
    }
    let all: Vec<&str> = std::iter::once(name).chain(badges.iter().filter(|b| b.0).map(|b| b.1.as_str())).collect();
    ui.interact(Rect::from_min_max(pos2(r.min.x, y), pos2(x, y + 24.0)), Id::unique("settings: the page"), Sense::hover())
      .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, all.join(", ")));
    y += 24.0;
    if let Some([of, name, shows]) = &page.of {
      y += 8.0;
      let body = theme::kit_font("--k-t-body");
      let mut job = theme::piece(of, body.clone(), Ink::ink2());
      controls::append(&mut job, theme::piece(name, egui::FontId::new(body.size, theme::semibold()), Ink::ink()));
      controls::append(&mut job, theme::piece(shows, body, Ink::ink2()));
      pen.text_in(r.min.x, Align::Min, (y + 7.2, 14.4), job, r.width());
      controls::said(ui, Rect::from_min_size(pos2(r.min.x, y), vec2(r.width(), 14.4)), &format!("{of}{name}{shows}"));
      y += 14.4;
    }
    let rows = Rect::from_min_max(pos2(r.min.x, (y + 12.0).round()), r.max);
    match s.section {
      _ if !page.into.is_empty() => self.settings_rows(ui, rows, edge, s, spot),
      Section::Keys => self.settings_keys(ui, rows, edge, s),
      Section::Colours => self.settings_colours(ui, rows, edge, s),
      Section::Arrangements => self.settings_tiles(ui, rows, edge, s),
      _ => self.settings_rows(ui, rows, edge, s, spot),
    }
  }

  /// The settings of a page, from the top of `r` down, as far as they are in view.
  fn settings_rows(&mut self, ui: &mut Ui, r: Rect, edge: f32, s: &SettingsScene, spot: Option<Spot>) {
    let pieces = pieces(&s.page);
    if pieces.is_empty() {
      let shut = !s.page.groups.is_empty();
      if !shut {
        empty(ui, self.icons, Rect::from_min_size(r.min, vec2(r.width(), r.height().min(180.0))), "check", "Nothing is changed here", "All shows the rest");
      }
      return;
    }
    // where each stands, before any is drawn: how far they scroll is known at once
    let w = r.width();
    let p = ui.painter().clone();
    let room = Room::of(w);
    let mut at = Vec::with_capacity(pieces.len());
    let mut y = 3.0;
    for piece in &pieces {
      let (over, high) = match piece {
        Piece::Note(st) => (2.0, note(st, self.keys, |n| n.high(&p, w))),
        Piece::Fold(..) => (6.0, Fold::HIGH),
        Piece::Row(_, row, _) => {
          let (_, size, wide) = held(&p, &row.setting, room);
          (0.0, setting_row(row, true, wide, &about(&row.setting, self.keys)).high(&p, w, size.y + why_high(row)))
        }
        Piece::Press(..) => (8.0, 28.0),
        Piece::Into(..) => (0.0, TREE_ROW),
      };
      y += over;
      at.push((y, high));
      y += high + if matches!(piece, Piece::Note(_)) { 6.0 } else { GAP };
    }
    let seek = self.moved_to("settings: the page", (s.seek, Some(s.focused)));
    let whole = y + 8.0;
    let bar = Rect::from_min_max(r.min, pos2(edge, r.max.y));
    let mut inner = ui.new_child(egui::UiBuilder::new().id_salt(("settings: the page of", spot)).max_rect(r));
    let ui = &mut inner;
    Scroll::new("the settings").show(ui, r, bar, |ui, view| {
      ui.set_height(whole);
      let origin = ui.max_rect().min;
      let place = |&(y, high): &(f32, f32)| Rect::from_min_size(pos2(r.min.x, (origin.y + y).round()), vec2(w, high));
      // (from the page up: the ground of what a search found, the wires, the rows)
      for (piece, at) in pieces.iter().zip(&at) {
        if matches!(piece, Piece::Row(_, set, _) if set.found == Some(Hit::This)) {
          SettingRow::ground(ui, place(at));
        }
      }
      if room.beside.is_some() {
        self.settings_wires(ui, &pieces, |i| place(&at[i]));
      }
      for (piece, &(y, high)) in pieces.iter().zip(&at) {
        let row = place(&(y, high));
        let has = match piece {
          Piece::Row(i, ..) | Piece::Press(i, _) | Piece::Into(i, ..) => *i == s.focused,
          _ => false,
        };
        if has && seek {
          // (the first of them with all that stands over it: the page begins at its beginning, whether or not there is room for both)
          let first = pieces.iter().find(|p| !matches!(p, Piece::Note(_) | Piece::Fold(..))).is_some_and(|p| std::ptr::eq(p, piece));
          let over = if first { y } else { 8.0 };
          ui.scroll_to_rect(Rect::from_min_max(pos2(row.min.x, row.min.y - over), pos2(row.max.x, row.max.y + 8.0)), None);
        }
        if y + high < view.min.y || y > view.max.y {
          continue;
        }
        match piece {
          Piece::Note(st) => drop(note(st, self.keys, |n| n.show(ui, self.icons, row))),
          Piece::Fold(name, count, open) => {
            let label = format!("{}: {name}", if *open { "Fold" } else { "Unfold" });
            let resp = Fold::new(&label, name, *count, *open).show(ui, self.icons, row);
            if let Some(g) = s.page.groups.iter().find(|g| g.name == *name) {
              self.given(&resp, &label, Command::Setting(SettingCmd::Fold(s.section, g.name)));
            }
          }
          Piece::Row(i, set, after) => self.setting_shown(ui, row, s, *i, set, *after, room),
          Piece::Press(i, set) => self.setting_press(ui, row, s, *i, set),
          Piece::Into(i, t, n) => {
            let label = settings_label(t.spot);
            let words = if *n == 1 { "1 setting".to_string() } else { format!("{n} settings") };
            let end = if t.end == RowEnd::Changed { End::Changed } else { End::Words(&words) };
            let label = format!("{label}, its page");
            let icon = t.icon.or(t.spot.section().and_then(Section::icon)).or(Some(s.page.icon));
            let node = Node { name: &label, words: t.name, can: false, icon, end, focus: s.part == Some(Part::Page) && *i == s.focused, lit: &t.lit, ..Default::default() };
            let (resp, _) = node.show(ui, self.icons, row, 0);
            self.given(&resp, &label, Command::Setting(SettingCmd::Into(t.spot)));
          }
        }
      }
    });
  }

  /// A setting's row, and the control it is set with.
  #[allow(clippy::too_many_arguments)]
  pub(super) fn setting_shown(&mut self, ui: &mut Ui, r: Rect, s: &SettingsScene, i: usize, row: &RowScene, after: bool, room: Room) {
    let st = &row.setting;
    let id = s.section;
    let set = |v: Value| Command::Setting(SettingCmd::Set(id, i, v));
    let (kind, size, wide) = held(ui.painter(), st, room);
    let why = why_high(row);
    let about = about(st, self.keys);
    let shown = SettingRow { alone: room.alone, ..setting_row(row, after, wide, &about) };
    let c = shown.draw(ui, self.icons, r).control;
    if let Some(b) = shown.back(ui, self.icons, r, &format!("Put back: {}", st.name)) {
      self.given(&b, &format!("Put back: {}", st.name), set(Value::Shipped));
    }
    let focus = s.part == Some(Part::Page) && i == s.focused;
    let stand = Stand::default().focus(focus).changed(st.shipped.is_some()).off(st.enabled.as_ref().err().map(String::as_str));
    let able = st.enabled.is_ok();
    let mut dim = ui.new_child(egui::UiBuilder::new().max_rect(ui.max_rect()));
    if row.found == Some(Hit::Not) {
      dim.set_opacity(0.4);
    }
    let ui = &mut dim;
    // (where it stands beside the name, it stands in the middle of the row)
    let at = |h: f32| if wide { c.min } else { pos2(c.min.x, (c.center().y - (h + why) / 2.0).round()) };
    if let Some(w) = row.wrong.as_ref().filter(|_| why > 0.0) {
      controls::wrong(ui, self.icons, pos2(c.min.x, at(size.y).y + size.y + WHY.0), w, c.width());
    }
    let off = |b: &mut Self, resp: &egui::Response| {
      if let Err(why) = &st.enabled {
        b.tells(resp, &Tip::new(st.title()).why(Some(why)), None);
      }
    };
    match (&st.field, kind) {
      (Field::Switch(on), _) => {
        // (its wires to the others of the page are the page's: `settings_wires`)
        let (hangs, feeds) = (!wide && s.page.feeds(st), !wide && s.page.fed_by(&st.name));
        let resp = Switch::new(&st.name, *on).hangs(hangs).feeds(feeds).stand(stand).at(ui, at(size.y));
        off(self, &resp);
        let pen = Pen::of(ui).faded(if able { 1.0 } else { 0.4 });
        pen.text(c.min.x + size.x + 8.0, Align::Min, (resp.rect.center().y, 14.4), theme::job(if *on { "on" } else { "off" }, theme::kit_font("--k-t-body"), Ink::ink2()));
        self.given(&resp, &st.name, set(Value::Bool(!on)));
      }
      (Field::Number { value: kept, min, max, step, unit }, _) => {
        let typing = s.typing.as_ref().filter(|_| i == s.focused);
        // (one that moves what the hand is on is set as that lets go: until then it is in the hand)
        let hand = Id::unique(("settings: in the hand", &st.name));
        let held = if st.let_go { self.ctx.data(|d| d.get_temp::<f32>(hand)) } else { None };
        let value = &held.unwrap_or(*kept);
        let now = figure(*value);
        let n = Number::new(&st.name, &now, unit).typing(typing).stand(stand);
        let wide = n.size(ui.painter()).x;
        let bar = Rect::from_min_size(at(Slider::ENDS), vec2(size.x - wide - 14.0, Slider::ENDS));
        if bar.width() > 60.0 {
          let ends = [figure(*min), figure(*max)];
          let (a, b) = st.ends.unwrap_or_default();
          let was = if let Some(Field::Number { value, .. }) = st.was { Some(value) } else { None };
          let name = format!("{}, its scale", st.name);
          // (the focus is the figure's, which is typed into)
          let scale = Slider::new(&name, *value, *min, *max).step(*step).shipped(was).ends(if a.is_empty() { &ends[0] } else { a }, if b.is_empty() { &ends[1] } else { b });
          let (resp, asked) = scale.stand(stand.focus(false)).show(ui, bar);
          off(self, &resp);
          let asked = match (st.let_go, resp.is_pointer_button_down_on() || resp.dragged()) {
            (true, true) => {
              if let Some(v) = asked {
                self.ctx.data_mut(|d| d.insert_temp(hand, v));
                self.ctx.request_repaint(); // (its figure is drawn before it)
              }
              None
            }
            (true, false) if held.is_some() => {
              self.ctx.data_mut(|d| d.remove::<f32>(hand));
              held
            }
            _ => asked,
          };
          if let Some(v) = asked.filter(|v| v != kept) {
            self.out.intents.push(set(Value::Num(v)));
          }
        }
        let stepped = n.at(ui, pos2(c.min.x + size.x - wide, (at(size.y).y + (size.y - Number::HIGH) / 2.0).round()));
        off(self, &stepped.resp);
        self.given(&stepped.resp, &st.name, Command::Setting(SettingCmd::Type(id, i)));
        for (resp, up) in [(&stepped.up, true), (&stepped.down, false)] {
          // (from what is typed into the figure, where something is)
          if able && (typing.is_some() || st.step(up).is_some()) {
            self.given(resp, &format!("{}: {}", st.name, if up { "more" } else { "less" }), Command::Setting(SettingCmd::Nudge(id, i, up)));
          }
        }
      }
      (Field::States(on), _) => {
        let colours: Vec<Color32> = (0..on.len()).map(|k| s.colours.get(k).map_or(Color32::WHITE, |c| Color32::from_rgb(c[0], c[1], c[2]))).collect();
        let comb = Comb::new(&st.name, &colours, on).fixed(&[0]).keys_on(Some(s.sub.max(1))).stand(stand);
        for (k, resp) in comb.at(ui, c.min, Comb::per(room.under, on.len())).iter().enumerate().skip(1) {
          self.given(resp, &format!("{}: state {k}", st.name), set(Value::Toggle(k as u8)));
        }
      }
      (Field::Choice { index, options }, Held::Seg) => {
        let of: Vec<Choice> = options.iter().map(|o| Choice::from(o.as_str())).collect();
        let seg = Seg::new(&st.name, &of, *index).stand(stand).at(ui, self.icons, at(size.y));
        self.chosen(&seg, st, options, &set);
      }
      (Field::Choice { index, options }, Held::Selector) => {
        self.chosen(&Selector::new(&st.name, &ways(options), *index).stand(stand).at(ui, at(size.y)), st, options, &set);
      }
      (Field::Choice { index, options }, Held::Taps) => {
        let Some((figures, unit)) = in_figures(&st.field) else { return };
        let of: Vec<Way> = figures.iter().map(|f| Way::from(*f)).collect();
        let at = at(size.y);
        self.chosen(&Taps::new(&st.name, &of, *index, TAP).unit(unit).stand(stand).at(ui, at), st, options, &set);
        if at.x + size.x + 50.0 < r.max.x {
          Pen::of(ui).text(at.x + size.x + 2.0, Align::Min, (at.y + Taps::WORDS, 14.4), theme::job(unit, theme::kit_font("--k-t-body"), Ink::ink3()));
        }
      }
      (Field::Choice { index, options }, _) => self.setting_list(ui, Rect::from_min_size(at(size.y), vec2(size.x, Select::HIGH)), c.width(), s, i, st, (*index, options), stand),
      (Field::Text(t), _) => {
        let r = Rect::from_min_size(at(Line::HIGH), vec2(size.x, Line::HIGH));
        let kept = Edit::new(t.as_str());
        let typing = s.typing.as_ref().filter(|_| i == s.focused);
        let mut f =
          Line::new(&st.name, typing.unwrap_or(&kept)).hint(st.empty.trim_matches(['(', ')'])).typing(typing.is_some()).wrong(row.wrong.is_some()).stand(stand.focus(focus));
        if t.contains(['\\', '/']) {
          f = f.mono(); // (a path, a rule)
        }
        let typed = f.show(ui, self.icons, r);
        off(self, &typed.resp);
        self.lettered(&typed.resp, &st.name, Command::Setting(SettingCmd::Type(id, i)));
        if let Some(at) = typed.at.filter(|_| able) {
          if typing.is_none() {
            self.out.intents.push(Command::Setting(SettingCmd::Type(id, i)));
          }
          self.out.intents.push(Command::Setting(SettingCmd::Caret(at)));
        }
      }
      (Field::Words(w), _) => {
        // (a file's place in the letters a path is in; all of it where it is cut short)
        let mono = w.contains(['\\', '/']);
        let y = at(WORDS).y + WORDS / 2.0;
        let job = if mono { egui::text::LayoutJob::simple_singleline(w.clone(), egui::FontId::new(11.5, egui::FontFamily::Monospace), Ink::ink2()) } else { theme::job(w, theme::kit_font("--k-t-body"), Ink::ink2()) };
        let (r, cut) = Pen::of(ui).text_in(c.min.x, Align::Min, (y, WORDS), job, size.x);
        let resp = controls::said(ui, r, &format!("{}: {w}", st.name));
        if cut {
          self.tells(&resp, &if mono { Tip::new(w).mono() } else { Tip::new(w) }, None);
        }
      }
      (Field::Colour(_), _) => self.setting_colour(ui, at(size.y), s, i, st, stand),
      (Field::Button, _) => {
        let resp = Button::new(&st.name, st.press).kind(Kind::Line).stand(stand).at(ui, self.icons, at(size.y));
        off(self, &resp);
        self.given(&resp, &st.name, set(Value::Press));
      }
      (Field::Rate(rate), _) => {
        let at = |fps: u32| rate.scale.at(fps);
        let says = |t: &crate::app::rate::RateStop| {
          let name = t.name.as_deref().unwrap_or_default();
          if t.fps >= crate::settings::Fps::MOST.get() {
            "No cap on the frames".to_string()
          } else {
            format!("{name} frames a second")
          }
        };
        let labels: Vec<String> = rate.stops.iter().map(says).collect();
        let rungs: Vec<Rung> =
          rate.stops.iter().zip(&labels).map(|(t, l)| Rung { at: at(t.fps), name: t.name.as_deref(), cost: t.loss.as_deref(), label: l, off: t.off }).collect();
        let (left, there) = (|p: f32| rate.left(p), |p: f32| (rate.scale.fps(p) != rate.fps).then(|| rate.said(p)));
        let done = Rate::new(crate::app::rate::FRAMES, rate.fps as f64, at(rate.fps))
          .said(&rate.name, &rate.beside, &rate.cost)
          .own(at(rate.own), "display")
          .most(at(rate.most))
          .rungs(&rungs, "a second", "slower")
          .left(&left, rate.elsewhere)
          .there(&there)
          .stand(stand)
          .show(ui, Rect::from_min_size(c.min, size));
        off(self, &done.scale);
        if let Some(p) = done.asked.filter(|&p| rate.scale.fps(p) != rate.fps) {
          self.out.intents.push(set(Value::Num(p)));
        }
        for (k, resp) in done.rungs.iter().filter(|r| !rungs[r.0].off) {
          self.given(resp, &labels[*k], set(Value::Num(rungs[*k].at)));
        }
      }
      // (the keys and the arrangements have pages of their own: `settings_keys`, `settings_tiles`)
      (Field::Note | Field::Key(_) | Field::Tile(_), _) => {}
    }
  }

  /// The wires under the page from each switch to the settings that hang on it (`Setting::needs`), of the page's `pieces` as `place` has them: a
  /// warm one that carries, with the light that runs along it ([`Slot::Wires`]), or a dead one, as faint as what hangs on it.
  fn settings_wires(&mut self, ui: &Ui, pieces: &[Piece], place: impl Fn(usize) -> Rect) {
    let rows = || pieces.iter().enumerate().filter_map(|(i, p)| if let Piece::Row(_, row, _) = p { Some((i, *row)) } else { None });
    for (i, row) in rows() {
      let Field::Switch(on) = row.setting.field else { continue };
      let on = on && row.setting.enabled.is_ok();
      let switch = |r: Rect| {
        let c = SettingRow::beside(r);
        pos2(c.min.x, (c.center().y - Switch::SIZE.y / 2.0).round())
      };
      let hang: Vec<wire::Tap> = rows()
        .filter(|(_, r)| r.setting.needs == Some(&row.setting.name))
        .map(|(k, r)| {
          let c = SettingRow::beside(place(k));
          let at = if matches!(r.setting.field, Field::Switch(_)) { switch(place(k)) + Switch::HOLES[0] } else { pos2(c.min.x - 6.5, c.center().y.floor() + 0.5) };
          wire::Tap { at, fade: if r.setting.enabled.is_ok() { 1.0 } else { 0.4 } * if r.found == Some(Hit::Not) { 0.4 } else { 1.0 } }
        })
        .collect();
      if hang.is_empty() {
        continue;
      }
      let r = place(i);
      let pen = Pen::of(ui);
      let c = SettingRow::beside(r);
      let ink = if on { Ink::hot() } else { Ink::chrome2() };
      let of = wire::feed(&pen, switch(r) + Switch::HOLES[1], r.max.y, c.min.x - 16.5, &hang, ink);
      // (what has no hole of its own has one before it, and a short way on the page from there)
      for t in hang.iter().filter(|t| t.at.x < c.min.x) {
        let pen = pen.clone().faded(t.fade);
        let ink = if on { pen.ink(ink) } else { pen.mix(ink, 0.9) };
        let page = wire::Board::PAGE;
        page.hole(&pen, t.at, ink);
        page.parted(&pen, t.at, pos2(c.min.x, t.at.y));
        page.wire(&pen, t.at, pos2(c.min.x - 1.0, t.at.y), ink);
        pen.dot(t.at, 1.5, ink);
      }
      if on {
        self.slot_at(ui, ui.clip_rect(), Slot::Wires, FaceId::Cap, Ink::hot(), Align::Min);
        self.out.wires = of;
      }
    }
  }

  /// What a press on each of a choice's options asks for.
  fn chosen(&mut self, of: &[egui::Response], st: &Setting, options: &[String], set: &dyn Fn(Value) -> Command) {
    for (k, (resp, o)) in of.iter().zip(options).enumerate() {
      match &st.enabled {
        Ok(()) => self.given(resp, &format!("{}: {o}", st.name), set(Value::Index(k))),
        Err(why) => drop(self.tells(resp, &Tip::new(st.title()).why(Some(why)), None)),
      }
    }
  }

  /// A choice from a list: closed what is chosen; open the list under it, and where it is typed into what is typed in its place.
  #[allow(clippy::too_many_arguments)]
  fn setting_list(&mut self, ui: &Ui, r: Rect, room: f32, s: &SettingsScene, i: usize, st: &Setting, (index, options): (usize, &[String]), stand: Stand) {
    let open = s.list.as_ref().filter(|_| i == s.focused);
    let press = Command::Setting(SettingCmd::List(s.section, i));
    let resp = match open.filter(|(l, _)| !l.typed.is_empty()) {
      Some((l, left)) => {
        let count = format!("{} left", left.len());
        Line::new(&st.name, &l.typed).count(&count).stand(Stand::default().focus(true)).show(ui, self.icons, Rect::from_min_size(r.min, vec2(room.max(r.width()), r.height()))).resp
      }
      None => {
        let now = options.get(index).map_or("", String::as_str);
        Select::new(&st.name, now, (index, options.len())).open(open.is_some()).stand(stand).show(ui, self.icons, r)
      }
    };
    if let Err(why) = &st.enabled {
      self.tells(&resp, &Tip::new(st.title()).why(Some(why)), None);
      return;
    }
    self.given(&resp, &st.name, press.clone());
    let Some((l, left)) = open else { return };
    let found: Vec<Vec<std::ops::Range<usize>>> = left.iter().map(|&k| crate::app::settings_tree::found_in(&options[k], &l.typed).unwrap_or_default()).collect();
    let tap = |k: usize| if k == index { controls::Tap::Closed } else { controls::Tap::Open };
    let rows: Vec<Row> = left.iter().zip(&found).map(|(&k, lit)| Row { words: &options[k], lit, tap: tap(k), ..Default::default() }).collect();
    let name = format!("{}: its choices", st.name);
    let on = left.iter().position(|&k| k == l.on);
    // under it where there is room for it, else on the side of it with more, as many of its rows as fit there
    let window = self.within();
    let (over, under) = (r.min.y - 3.0 - window.min.y, window.max.y - r.max.y - 3.0);
    let none = rows.is_empty().then_some(("Nothing found", "no choice has these letters in their order"));
    let list = List::new(&name, &rows).on(on).head(none).most(12);
    let below = list.high() <= under || under >= over;
    let list = list.most(list.fits(if below { under } else { over }).min(12));
    let size = list.size(ui.painter(), if none.is_some() { r.width().max(320.0) } else { r.width() });
    let y = if below { r.max.y + 3.0 } else { r.min.y - 3.0 - size.y };
    let at = Rect::from_min_size(pos2(r.min.x.min(window.max.x - size.x).max(window.min.x), y), size);
    let mut picked = None;
    self.over("settings: a list", at, |b, ui| {
      for (k, resp) in list.show(ui, b.icons, at) {
        b.lettered(&resp, &format!("{}: {}", st.name, rows[k].words), Command::Setting(SettingCmd::Pick(left[k])));
        if resp.clicked() {
          picked = Some(left[k]);
        }
      }
    });
    let turned = self.turned(at);
    if turned != 0 {
      self.out.intents.push(Command::Setting(SettingCmd::Along(turned)));
    }
    if let Some(k) = picked {
      self.out.intents.push(Command::Setting(SettingCmd::Pick(k)));
    } else if self.pressed_beside(&[at, resp.rect]) {
      self.out.intents.push(Command::Setting(SettingCmd::Leave));
    }
  }

  /// A button by its own name, with what it does beside it.
  fn setting_press(&mut self, ui: &Ui, r: Rect, s: &SettingsScene, i: usize, row: &RowScene) {
    let st = &row.setting;
    let stand = Stand::default().focus(s.part == Some(Part::Page) && i == s.focused).off(st.enabled.as_ref().err().map(String::as_str));
    let resp = Button::new(&st.name, &st.name).stand(stand).at(ui, self.icons, pos2(r.min.x + 14.0, r.min.y));
    match &st.enabled {
      Ok(()) => self.given(&resp, &st.name, Command::Setting(SettingCmd::Set(s.section, i, Value::Press))),
      Err(why) => drop(self.tells(&resp, &Tip::new(&st.name).why(Some(why)), None)),
    }
    let x = resp.rect.max.x + 14.0;
    Pen::of(ui).text_in(x, Align::Min, (r.center().y, 14.4), theme::job(&about(st, self.keys), theme::kit_font("--k-t-body"), Ink::ink3()), r.max.x - x);
  }

  /// Whether to put every setting back, asked under the button that does (`own.reset`).
  fn settings_ask(&mut self, ui: &Ui, from: Rect, s: &SettingsScene) {
    let (n, goes) = if s.changed == 1 { ("1 setting".to_string(), "goes") } else { (format!("{} settings", s.changed), "go") };
    let words = format!(
      "{goes} to what the program ships. So do the colours you gave any rule's states, the arrangements you kept, the overlays of your own, the boards and the overlays' sets under the digits and the screensaver's list. Until the window is closed, Cancel takes this back too."
    );
    let ask = controls::Ask { icon: "rotate-ccw", title: "Put every setting back?", bold: &n, words: &words, warn: true, more: 0.0, then: &[] };
    let window = self.within();
    let w = 410.0f32.min(window.width());
    let h = ask.high(ui.painter(), w);
    let x = from.min.x.min(window.max.x - w).max(window.min.x);
    let at = Rect::from_min_size(pos2(x, (from.max.y + 6.0).min(window.max.y - h).max(window.min.y)), vec2(w, h));
    let answers = [("Put all of them back", "Yes: put every setting back as shipped", "Enter", true), ("Keep them", "No: leave the settings as they are", "Esc", false)];
    let mut answer = None;
    self.over("settings: a question", at, |b, ui| {
      let parts = ask.show(ui, b.icons, at);
      let mut x = parts.answers.min.x;
      for (words, name, key, yes) in answers {
        let resp = Button::new(name, words).kind(if yes { Kind::Warn } else { Kind::Quiet }).at(ui, b.icons, pos2(x, parts.answers.min.y));
        x = resp.rect.max.x + 8.0;
        b.tells(&resp, &Tip::new(name).key(Some(key)), None);
        b.lettered(&resp, name, Command::Setting(SettingCmd::All(yes)));
        if resp.clicked() {
          answer = Some(yes);
        }
      }
    });
    if answer.is_some() || self.pressed_beside(&[at, from]) {
      self.out.intents.push(Command::Setting(SettingCmd::All(answer == Some(true))));
    }
  }

  /// The foot: how many settings were changed since the window opened, OK and Cancel (`own.ok`, `own.cancel`).
  fn settings_foot(&mut self, ui: &Ui, r: Rect, s: &SettingsScene, step: usize) {
    let pen = Pen::of(ui);
    pen.h(r.min.x, r.max.x, r.min.y, pen.mix(Ink::chrome2(), 0.25));
    let y = r.min.y + 11.0;
    let mut x = r.max.x - 18.0;
    for (label, words, action, kind, keep) in [
      ("Cancel: take back what was changed since the settings opened", "Cancel", "own.cancel", Kind::Plain, false),
      ("OK: close the settings and keep what was changed", "OK", "own.ok", Kind::Main, true),
    ] {
      let b = Button::new(label, words).kind(kind).least(96.0).up_to(ui, self.icons, pos2(x, y));
      self.given(&b, label, Command::Setting(SettingCmd::Close(keep)));
      self.tells(&b, &Tip::new(label).key(self.keys.of(action)), Some(Hangs::From(b.rect)));
      x = b.rect.min.x - 10.0;
    }
    let made = if s.made == 0 { "none".to_string() } else { s.made.to_string() };
    let words = if step == 0 { format!("{made} changed since it opened") } else { format!("Every change is in force at once: {made} made since the window opened.") };
    let (at, _) = pen.text_in(r.min.x + 22.0, Align::Min, (y + 14.0, 14.4), theme::job(&words, theme::kit_font("--k-t-body"), Ink::ink3()), x - r.min.x - 22.0);
    controls::said(ui, at, &words);
  }
}

/// What a page's rows are, in their order.
fn pieces(page: &PageScene) -> Vec<Piece<'_>> {
  let mut v = Vec::new();
  for g in &page.groups {
    if !g.name.is_empty() {
      v.push(Piece::Fold(g.name, g.count, g.open));
    }
    let mut after = false;
    for (i, row) in &g.rows {
      v.push(match &row.setting.field {
        Field::Note => Piece::Note(&row.setting),
        Field::Button if row.setting.press.is_empty() => Piece::Press(*i, row),
        _ => Piece::Row(*i, row, after),
      });
      after = matches!(v.last(), Some(Piece::Row(..)));
    }
  }
  v.extend(page.into.iter().enumerate().map(|(i, (t, n))| Piece::Into(i, t, *n)));
  v
}

/// A line that says something, given to `f`: what it is about, stronger, and what it says of that; or its words alone.
fn note<R>(st: &Setting, keys: &Printed, f: impl FnOnce(Note) -> R) -> R {
  let icon = st.icon.unwrap_or("settings");
  let bar = match (st.warns, st.said) {
    (true, _) => Tint::Warn,
    (_, true) => Tint::Hot,
    _ => Tint::Plain,
  };
  if st.about.is_empty() {
    f(Note { icon, bold: "", words: &keys.said(&st.name), bar })
  } else {
    f(Note { icon, bold: &format!("{}:", st.name), words: &keys.said(&st.about), bar })
  }
}

/// What a setting changes, and why it cannot be changed now, the commands it names with their keys.
fn about(st: &Setting, keys: &Printed) -> String {
  let words = match &st.enabled {
    Err(why) if st.about.is_empty() => format!("({why})"),
    Err(why) => format!("{} ({why})", st.about),
    Ok(()) => return keys.said(&st.about).into_owned(),
  };
  keys.said(&words).into_owned()
}

fn setting_row<'a>(row: &'a RowScene, after: bool, wide: bool, about: &'a str) -> SettingRow<'a> {
  let st = &row.setting;
  let found = match row.found {
    None | Some(Hit::Another) => Found::Idle,
    Some(Hit::This) => Found::Hit,
    Some(Hit::Not) => Found::Dim,
  };
  SettingRow { name: st.title(), about, icon: st.icon, found, lit: &row.lit, shipped: st.shipped.as_deref(), wide, after, alone: false }
}

/// What a press on a place of the tree is called: "Settings: light", "Settings: overlays, events", "Settings: network, colours".
fn settings_label(spot: Spot) -> String {
  let of = |s: Section| match s {
    Section::Overlay(_) => format!("overlays, {}", s.name()),
    _ => s.name().to_string(),
  };
  let name = match spot {
    Spot::Head(n) => n.to_string(),
    Spot::Page(s) => of(s),
    Spot::Group(s, g) => format!("{}, {g}", of(s)),
  };
  format!("Settings: {}", name.to_lowercase())
}
