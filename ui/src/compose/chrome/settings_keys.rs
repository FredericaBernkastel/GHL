//! The page of the keys (`own.keys`, ui/spec.html, Making it one's own): the commands in a table, sorted by the head that is pressed, its heads
//! still as the rows scroll under them. A press on a key waits for another, and a key that two want is asked about under the row, drawn as what it
//! is: a change-over switch.

use controls::{wrong, Ask, Bind, Button, Cell, Column, Fold, Keycap, Kind, Of, Pen, Scroll, Stand, Table, Tip};

use super::*;
use crate::app::{
  keys_page::{place_words, ClashScene, KeyField, Sort},
  pages::{Field, Value},
  settings_window::{Hit, Part, RowScene, SettingCmd, SettingsScene},
};

/// A row, as the kit's table has them where a person works it.
const ROW: f32 = 28.0;
/// Over the heads; over a fold, and between one that is open and its first row.
const OVER: f32 = 7.0;
const APART: (f32, f32) = (8.0, 2.0);
/// A line under a row too narrow to have it at its end.
const SAYS: f32 = 18.0;
/// The page's width, from which there is room for what a row says at its end, and for the place of its key.
const ENDS: f32 = 620.0;
const PLACES: f32 = 820.0;
/// The question's plate, and in it the switch with the two names.
const QUESTION: f32 = 470.0;
const SWITCH: f32 = 58.0;

/// The columns of a page so wide: the command's takes what the others leave.
fn columns(w: f32) -> Vec<Column<'static>> {
  let rest: &[(&str, f32)] = match () {
    _ if w >= PLACES => &[("key", 158.0), ("where", 176.0), ("", 222.0)],
    _ if w >= ENDS => &[("key", 158.0), ("", 222.0)],
    _ => &[("key", 158.0), ("", 88.0)],
  };
  let left = w - rest.iter().map(|c| c.1).sum::<f32>();
  std::iter::once(("command", left)).chain(rest.iter().copied()).map(|(head, wide)| Column { head, wide, num: false }).collect()
}

/// What a row says at its end, or under itself: what can be done while its key is waited for, why the one pressed is none, why it stays.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Says<'a> {
  Words(&'a str),
  Wrong(&'a str),
}

impl Says<'_> {
  /// Whether it goes on a line of its own under a row so wide: why a key is none to have is a sentence, and takes the place's column too.
  fn under(self, w: f32) -> bool {
    w < if let Says::Wrong(_) = self { PLACES } else { ENDS }
  }
}

impl Build<'_> {
  pub(super) fn settings_keys(&mut self, ui: &mut Ui, r: Rect, edge: f32, s: &SettingsScene) {
    let r = Rect::from_min_max(r.min + vec2(0.0, OVER), r.max);
    let w = r.width();
    let of = columns(w);
    let sorted = of.iter().position(|c| c.head == s.sort.name());
    let table = Table::new("Keys", &of).sorted(sorted).line(ROW);
    let mut heads = of.iter().filter(|c| !c.head.is_empty());
    for resp in table.heads(ui, self.icons, r) {
      let Some(by) = heads.next().and_then(|c| Sort::ALL.into_iter().find(|b| b.name() == c.head)) else { continue };
      self.given(&resp, &format!("Keys: sort by {}", by.name()), Command::Setting(SettingCmd::Sort(by)));
    }
    let r = Rect::from_min_max(pos2(r.min.x, r.min.y + Table::HEADS), r.max);
    if s.page.groups.is_empty() {
      controls::empty(ui, self.icons, Rect::from_min_size(r.min + vec2(0.0, 8.0), vec2(w, r.height().min(180.0))), "check", "No key is changed here", "All shows the rest");
      return;
    }
    // where each stands, before any is drawn
    let mut y = 0.0;
    let mut folds = Vec::new();
    let mut rows = Vec::new();
    for g in &s.page.groups {
      if !g.name.is_empty() {
        y += APART.0;
        folds.push((y, g));
        y += Fold::HIGH + if g.open { APART.1 } else { 0.0 };
      }
      for (i, row) in &g.rows {
        let Field::Key(k) = &row.setting.field else { continue };
        let says = says(s, *i, k);
        let high = ROW + if says.is_some_and(|s| s.under(w)) { SAYS } else { 0.0 };
        rows.push((y, high, *i, row, k, says));
        y += high;
      }
    }
    let whole = y + 12.0;
    let seek = self.moved_to("settings: the keys", (s.seek, Some(s.focused), s.sort));
    let bar = Rect::from_min_max(r.min, pos2(edge, r.max.y));
    let mut asked = None;
    let mut inner = ui.new_child(egui::UiBuilder::new().id_salt(("settings: the keys", s.page.path.last().map(|p| p.0))).max_rect(r));
    Scroll::new("the commands").show(&mut inner, r, bar, |ui, view| {
      ui.set_height(whole);
      let origin = ui.max_rect().min;
      let place = |y: f32, high: f32| Rect::from_min_size(pos2(r.min.x, (origin.y + y).round()), vec2(w, high));
      let seen = |y: f32, high: f32| y + high >= view.min.y && y <= view.max.y;
      for &(y, g) in folds.iter().filter(|f| seen(f.0, Fold::HIGH)) {
        let label = format!("{}: {}", if g.open { "Fold" } else { "Unfold" }, g.name);
        let resp = Fold::new(&label, g.name, g.count, g.open).show(ui, self.icons, place(y, Fold::HIGH));
        self.given(&resp, &label, Command::Setting(SettingCmd::Fold(s.section, g.name)));
      }
      for (n, &(y, high, i, row, k, says)) in rows.iter().enumerate() {
        let at = place(y, high);
        if i == s.focused && seek {
          let over = if n == 0 { y } else { 8.0 };
          ui.scroll_to_rect(Rect::from_min_max(pos2(at.min.x, at.min.y - over), pos2(at.max.x, at.max.y + 8.0)), None);
        }
        if seen(y, high) {
          let key = self.key_row(ui, &table, at, s, i, row, k, says);
          if s.clash.as_ref().is_some_and(|c| c.i == i) {
            asked = Some(key);
          }
        }
      }
    });
    if let Some(c) = &s.clash {
      // (its row scrolled out of sight: from the page's upper edge)
      self.key_wanted(asked.unwrap_or(Rect::from_min_size(r.min, vec2(w, 0.0))), c);
    }
  }

  /// A command's row: its name, its key, where that acts, and at the end what there is to say of it. Where the question of its key hangs from.
  #[allow(clippy::too_many_arguments)]
  fn key_row(&mut self, ui: &mut Ui, table: &Table, at: Rect, s: &SettingsScene, i: usize, row: &RowScene, k: &KeyField, says: Option<Says>) -> Rect {
    let st = &row.setting;
    let (id, name) = (s.section, st.title());
    let wide = at.width();
    let on = s.part == Some(Part::Page) && i == s.focused;
    let mut dim = ui.new_child(egui::UiBuilder::new().max_rect(ui.max_rect()));
    if row.found == Some(Hit::Not) {
      dim.set_opacity(0.4);
    }
    let ui = &mut dim;
    let line = Rect::from_min_size(at.min, vec2(wide, ROW));
    let waiting = s.waiting.as_ref().filter(|_| i == s.focused);
    let wanted = s.clash.as_ref().filter(|c| c.i == i).map(|c| c.key.as_str());
    let changed = st.shipped.is_some();
    let of = if changed { Of::Changed } else { Of::Plain };
    // (one that stays is no control: its caps are only read)
    let cap = if k.stays.is_some() { Cell::Key(Keycap::new(&k.key)) } else { Cell::None };
    let place = wide >= PLACES && !matches!(says, Some(Says::Wrong(_)));
    let cells = [Cell::Found(&k.icon, name, &row.lit), cap, if place { Cell::Dim(place_words(k)) } else { Cell::None }, Cell::None];
    let resp = table.row(ui, self.icons, at, name, &cells, on, changed);
    if resp.double_clicked() && k.stays.is_none() {
      self.out.intents.push(Command::Setting(SettingCmd::Type(id, i)));
    } else if resp.clicked() {
      self.out.intents.push(Command::Setting(SettingCmd::On(id, i)));
    }
    let (x0, _) = table.column(at.min.x, 1);
    let (a, b) = table.column(at.min.x, 0);
    let pen = Pen::of(ui);
    let font = theme::kit_font("--k-t-body");
    if pen.width(&theme::job(name, font.clone(), Ink::ink())) > b - a - 29.0 {
      self.tells(&resp, &Tip::new(name).key(Some(k.key.as_str()).filter(|k| !k.is_empty())), None);
    }
    if k.stays.is_none() {
      let label = if k.key.is_empty() { format!("{name}: no key") } else { format!("{name}: its key, {}", k.key) };
      let bind = Bind::new(&label, wanted.unwrap_or(&k.key)).of(if wanted.is_some() { Of::Taken } else { of });
      let bind = bind.waiting(waiting.is_some()).after(waiting.and_then(|w| w.after).map(crate::keys::Group::key));
      let resp = bind.at(ui, pos2(x0 - 6.0, (line.center().y - Bind::HIGH / 2.0).round()));
      self.given(&resp, &label, Command::Setting(SettingCmd::Type(id, i)));
    }
    // its end
    let last = table.columns() - 1;
    let (from, mut end) = table.column(at.min.x, last);
    let mid = line.center().y;
    let own_line = says.filter(|s| s.under(wide));
    if let (Some(says), None) = (says, own_line) {
      match says {
        Says::Words(t) => drop(pen.text_in(end, Align::Max, (mid, 14.4), theme::job(t, font.clone(), Ink::ink3()), end - from)),
        Says::Wrong(t) => {
          let room = end - table.column(at.min.x, 2).0;
          let w = controls::wrong_wide(ui.painter(), t, room);
          wrong(ui, self.icons, pos2(end - w, (mid - 6.0).round()), t, w);
        }
      }
    } else if let Some(was) = st.shipped.as_deref() {
      let label = format!("Put back: {name}");
      let b = Button::new(&label, "Put back").low().up_to(ui, self.icons, pos2(end, (mid - 10.0).round()));
      self.given(&b, &label, Command::Setting(SettingCmd::Set(id, i, Value::Shipped)));
      self.tells(&b, &Tip::new(&label).key(self.keys.of("own.reset")).body(Some(&format!("{was} as shipped"))), None);
      end = b.rect.min.x - 8.0;
      if wide >= ENDS {
        pen.text_in(end, Align::Max, (mid, 12.5), theme::job(&format!("{was} as shipped"), theme::kit_font("--k-t-cap"), Ink::ink3()), end - from);
      }
    }
    if let Some(says) = own_line {
      let (x, y) = (a, line.max.y - 5.0);
      match says {
        Says::Words(t) => drop(pen.text_in(x, Align::Min, (y + 7.2, 14.4), theme::job(t, font, Ink::ink3()), at.max.x - x - 12.0)),
        Says::Wrong(t) => drop(wrong(ui, self.icons, pos2(x, y), t, at.max.x - x - 12.0)),
      }
    }
    Rect::from_min_max(pos2(table.column(at.min.x, 1).0 - 18.0, at.min.y), at.max)
  }

  /// A key that two commands want, asked about under the row of the one that wants it, or over that where there is more room.
  fn key_wanted(&mut self, row: Rect, c: &ClashScene) {
    let window = self.within();
    let then: Vec<(bool, &str)> = c.then.iter().map(|(strong, t)| (*strong, t.as_str())).collect();
    let ask = Ask { icon: "keyboard", title: &c.title, bold: "", words: "", warn: false, more: SWITCH, then: &then };
    let w = QUESTION.min(window.width());
    let h = ask.high(&self.ctx.debug_painter(), w);
    let (under, over) = (row.max.y + 2.0, row.min.y - 2.0 - h);
    let y = if under + h <= window.max.y || over < window.min.y { under.min(window.max.y - h) } else { over };
    let at = Rect::from_min_size(pos2(row.min.x.min(window.max.x - w), y).max(window.min), vec2(w, h));
    let mut answer = None;
    self.over("settings: a key two want", at, |b, ui| {
      let parts = ask.show(ui, b.icons, at);
      let pen = Pen::on(ui.painter().clone(), parts.on);
      let mid = parts.more.center().y;
      let cap = Keycap::new(&c.key).large();
      let size = cap.size(&pen.p);
      cap.draw(&pen, pos2(parts.more.min.x, (mid - size.y / 2.0).round()));
      let switch = Rect::from_min_max(pos2(parts.more.min.x + size.x, parts.more.min.y), parts.more.max);
      controls::change_over(&pen.within(switch), switch.min.x, mid, &c.has, &c.wants);
      controls::said(ui, switch, &format!("{} has it; {} is to have it", c.has, c.wants));
      let mut x = parts.answers.min.x;
      for (k, (words, how)) in c.answers.iter().enumerate() {
        let kind = match (k, how) {
          (0, _) => Kind::Main,
          (_, None) => Kind::Quiet,
          _ => Kind::Plain,
        };
        // (the first is the one Enter takes, and looks it; the ring is where the arrows went from there)
        let stand = Stand::default().focus(k == c.on && c.on > 0);
        let resp = Button::new(words, words).kind(kind).stand(stand).at(ui, b.icons, pos2(x, parts.answers.min.y));
        x = resp.rect.max.x + 8.0;
        let key = if how.is_none() { Some("Esc") } else { (k == c.on).then_some("Enter") };
        b.tells(&resp, &Tip::new(words).key(key), None);
        b.lettered(&resp, words, Command::Setting(SettingCmd::Settle(*how)));
        if resp.clicked() {
          answer = Some(*how);
        }
      }
    });
    if answer.is_some() || self.pressed_beside(&[at]) {
      self.out.intents.push(Command::Setting(SettingCmd::Settle(answer.flatten())));
    }
  }
}

/// What the row of the command `i` says beside its key.
fn says<'a>(s: &'a SettingsScene, i: usize, k: &'a KeyField) -> Option<Says<'a>> {
  if let Some(c) = s.clash.as_ref().filter(|c| c.i == i) {
    return Some(Says::Words(&c.now));
  }
  match s.waiting.as_ref().filter(|_| i == s.focused) {
    Some(w) => Some(match (&w.wrong, w.after.is_none() && !k.key.is_empty()) {
      (Some(why), _) => Says::Wrong(why),
      (None, true) => Says::Words("Esc leaves it, Delete takes it away"),
      (None, false) => Says::Words("Esc leaves it"),
    }),
    None => k.stays.map(Says::Words),
  }
}
