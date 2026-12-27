//! The screensaver's settings as a window that stands alone, which Windows asks for (ui/spec.html, Fullscreen and screensaver; `full.scr`): the
//! round the playlist plays, each entry as long as it lasts; the entries in a table; under it the fields of the one in hand.

use controls::{fold_head, lanes, Button, Cell, Column, Dialog, Fold, Hangs, Scroll, Switch, Table};

use super::{settings::Room, *};
use crate::app::{pages::Value, saver_dialog::DialogScene, settings_window::SettingCmd};

/// How wide it is, in its own points.
pub const WIDE: f32 = 620.0;
/// How far under its upper edge the round is, and how high; and the heads of the table.
const ROUND: (f32, f32) = (64.0, 20.0);
const HEADS: f32 = 104.0;
/// A row of the table; and how many it has: where the display has little room, as it is drawn, and at the most, more of them scroll.
const ROW: f32 = 24.0;
const ROWS: [usize; 3] = [3, 5, 12];
/// What is under the table: the way to the head of the fields; the fields, each with room for what may be wrong with it; the way to the buttons
/// and they; the way to the breaker and it; the way to the foot.
const UNDER: f32 = 21.0;
const FIELDS: [f32; 5] = [49.0, 49.0, 33.0, 49.0, 50.0];
const BUTTONS: (f32, f32) = (14.0, 23.0);
const BREAKER: (f32, f32) = (13.0, 20.0);
const END: f32 = 17.0;

/// From the last row of the table to the lower edge.
fn below() -> f32 {
  UNDER + Fold::HIGH + FIELDS.iter().sum::<f32>() + BUTTONS.0 + BUTTONS.1 + BREAKER.0 + BREAKER.1 + END + Dialog::FOOT
}

fn high(rows: usize) -> f32 {
  HEADS + Table::HEADS + ROW * rows as f32 + below()
}

/// How large its window is for a list of so many entries, on a display with so much room, both in the display's points: `asked` times its own size,
/// as the settings have the chrome, and no larger than there is room for; and as high as its entries need, up to where they scroll.
pub fn fits(entries: usize, asked: f32, room: Vec2) -> Vec2 {
  let [least, drawn, most] = ROWS;
  let large = asked.min(room.x / WIDE).min(room.y / high(least));
  let rows = (least..=entries.clamp(drawn, most)).rev().find(|&n| high(n) * large <= room.y).unwrap_or(least);
  vec2(WIDE, high(rows)) * large
}

const FOOT: &str = "When Windows starts it, and after how long, stays in its own settings.";

impl Build<'_> {
  /// All of it, as large as the window.
  pub(super) fn saver_dialog(&mut self, d: &DialogScene) {
    let (ctx, r) = (self.ctx.clone(), self.window());
    self.area("the screensaver's settings", r.min, Order::Middle).show(&ctx, |ui| {
      ui.set_min_size(r.size());
      self.dialog_in(ui, r, d);
    });
  }

  fn dialog_in(&mut self, ui: &mut Ui, r: Rect, d: &DialogScene) {
    // (the corners its plate has not)
    ui.painter().rect_filled(r, 0.0, Ink::bg());
    let n = d.entries.len();
    let round: u32 = d.entries.iter().map(|e| e.minutes).sum();
    let badges = [if n == 1 { "1 entry".to_string() } else { format!("{n} entries") }, format!("{} min a round", crate::app::values::group(round as u64))];
    let badges = [badges[0].as_str(), badges[1].as_str()];
    let frame = Dialog { title: "Screensaver", icon: "monitor-play", badges: &badges, foot: if d.fault.is_none() { FOOT } else { "" } };
    let (on, close) = frame.show(ui, self.icons, r);
    controls::draw::stand_on(ui, on);
    self.given(&close, "Close the screensaver's settings", Command::Setting(SettingCmd::Close(false)));
    self.tells(&close, &Tip::new("Close: the playlist stays as it was").key(self.keys.of("own.cancel")), None);
    // (its head moves it, as Windows' title bar does)
    let head = Rect::from_min_max(r.min, pos2(close.rect.min.x - 8.0, r.min.y + Dialog::HEAD));
    if Instrument::Strip.at(ui, head, Id::unique("the dialog: its head"), "").drag_started() {
      self.out.intents.push(Command::Window(Request::DragWindow));
    }
    let (l, e) = (r.min.x + 22.0, r.max.x - 22.0);

    let names: Vec<String> = d.entries.iter().enumerate().map(|(i, e)| format!("Entry {}: {} minutes of the round", i + 1, e.minutes)).collect();
    let of: Vec<(&str, f32)> = names.iter().zip(&d.entries).map(|(n, e)| (n.as_str(), e.minutes as f32)).collect();
    let at = Rect::from_min_max(pos2(l, r.min.y + ROUND.0), pos2(e, r.min.y + ROUND.0 + ROUND.1));
    for ((resp, name), entry) in lanes(ui, at, &of, Some(d.at)).iter().zip(&names).zip(&d.entries) {
      self.given(resp, name, Command::Setting(SettingCmd::Go(entry.spot)));
    }

    let mut y = r.max.y - below();
    self.dialog_table(ui, Rect::from_min_max(pos2(l, r.min.y + HEADS), pos2(e, y)), r.max.x - 6.0, d);
    y += UNDER;
    let place = |y: &mut f32, high: f32| {
      *y += high;
      Rect::from_min_max(pos2(l, *y - high), pos2(e, *y))
    };
    fold_head(ui, place(&mut y, Fold::HIGH), &format!("Entry {}", d.at + 1), &format!("of {n}"));
    for (k, ((i, row), high)) in d.fields.iter().zip(FIELDS).enumerate() {
      self.setting_shown(ui, place(&mut y, high), &d.settings, *i, row, k > 0, Room::alone(e - l));
    }
    y += BUTTONS.0;
    let on = |i: usize| Stand::default().focus(d.settings.part == Some(crate::app::settings_window::Part::Page) && i == d.settings.focused);
    let set = |i: usize, v: Value| Command::Setting(SettingCmd::Set(d.settings.section, i, v));
    let mut x = l;
    for (name, (i, st)) in [("Add an entry".to_string(), &d.more), (format!("Take entry {} out", d.at + 1), &d.out)] {
      let why = st.enabled.as_ref().err().map(String::as_str);
      let b = Button::new(&name, &name).small().stand(on(*i).off(why)).at(ui, self.icons, pos2(x, y));
      match why {
        None => self.given(&b, &name, set(*i, Value::Press)),
        Some(_) => drop(self.tells(&b, &Tip::new(&name).why(why), None)),
      }
      x = b.rect.max.x + 8.0;
    }
    y += BUTTONS.1 + BREAKER.0;
    let (i, st) = &d.shuffle;
    if let crate::app::pages::Field::Switch(is) = st.field {
      let b = Switch::new(&st.name, is).stand(on(*i)).at(ui, pos2(l, y));
      self.given(&b, &st.name, set(*i, Value::Bool(!is)));
      let words = theme::job("Shuffle: the entries play in an order of chance", theme::kit_font("--k-t-body"), Ink::ink2());
      Pen::of(ui).text(b.rect.max.x + 11.0, Align::Min, (b.rect.center().y, 14.4), words);
    }

    let foot = r.max.y - Dialog::FOOT;
    let mut x = r.max.x - 24.0;
    for (label, words, action, keep) in [("Cancel: the playlist stays as it was", "Cancel", "own.cancel", false), ("OK: keep the playlist", "OK", "own.ok", true)] {
      let b = Button::new(label, words).kind(if keep { controls::Kind::Main } else { controls::Kind::Plain }).least(96.0);
      let b = b.stand(Stand::default().focus(d.foot == Some(keep))).up_to(ui, self.icons, pos2(x, foot + 11.0));
      self.given(&b, label, Command::Setting(SettingCmd::Close(keep)));
      self.tells(&b, &Tip::new(label).key(self.keys.of(action)), Some(Hangs::From(b.rect)));
      x = b.rect.min.x - 10.0;
    }
    if let Some(why) = &d.fault {
      let line = Rect::from_min_size(pos2(l, foot + 19.0), vec2(x - l, 12.0));
      controls::wrong(ui, self.icons, line.min, why, line.width());
      self.tells(&controls::said(ui, line, why), &Tip::new("The playlist cannot be kept").body(Some(why)), None);
    }
  }

  /// The entries, from the heads of their table down: where there are more than it has room for they scroll, their thumb at `edge`.
  fn dialog_table(&mut self, ui: &mut Ui, r: Rect, edge: f32, d: &DialogScene) {
    let of = [("", 26.0, true), ("pattern", 329.0, false), ("speed", 130.0, false), ("plays for", 91.0, true)].map(|(head, wide, num)| Column { head, wide, num });
    let table = Table::new("the playlist", &of).worked().keys(d.table);
    table.heads(ui, self.icons, r);
    let r = Rect::from_min_max(pos2(r.min.x, r.min.y + Table::HEADS), r.max);
    let seek = self.moved_to("the dialog: the entry in hand", (d.at, d.entries.len()));
    let bar = Rect::from_min_max(r.min, pos2(edge, r.max.y));
    let mut inner = ui.new_child(egui::UiBuilder::new().id_salt("the dialog: the entries").max_rect(r));
    Scroll::new("the entries").show(&mut inner, r, bar, |ui, view| {
      ui.set_height(ROW * d.entries.len() as f32);
      let top = ui.max_rect().min.y;
      for (k, entry) in d.entries.iter().enumerate() {
        let y = ROW * k as f32;
        let row = Rect::from_min_size(pos2(r.min.x, (top + y).round()), vec2(r.width(), ROW));
        if k == d.at && seek {
          ui.scroll_to_rect(row, None);
        }
        if y + ROW <= view.min.y || y >= view.max.y {
          continue;
        }
        let (number, lasts) = ((k + 1).to_string(), format!("{} min", entry.minutes));
        let pattern = if entry.wrong.0 { Cell::NoFile(&entry.pattern) } else { Cell::File(&entry.pattern) };
        let speed = if entry.wrong.1 { Cell::Wrong(&entry.speed) } else { Cell::Words(&entry.speed) };
        let name = format!("Entry {number}: {}", entry.pattern);
        let resp = table.row(ui, self.icons, row, &name, &[Cell::Dim(&number), pattern, speed, Cell::Num(&lasts)], k == d.at, false);
        self.given(&resp, &name, Command::Setting(SettingCmd::Go(entry.spot)));
      }
    });
  }
}
