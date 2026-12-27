//! The page of a rule's colours (`own.colours`, ui/spec.html, Making it one's own): its states in a honeycomb, the picker of the one in hand beside
//! them, or under them where the page is narrow, and its row; and the picker itself, which a colour of another page opens over it.

use controls::{Colours, Comb, Held, Scroll, Stand, Tip};

use super::*;
use crate::{
  app::{
    pages::{Field, Setting, Value},
    settings_window::{Part, PickerScene, RowScene, SettingCmd, SettingsScene},
  },
  look::{self, Near},
};

/// Over the two, at their left, between them, and between them and the row.
const PAD: (f32, f32) = (10.0, 16.0);
const APART: f32 = 28.0;
const UNDER: f32 = 14.0;
/// The least a row of the honeycomb has beside the picker, in cells.
const LEAST: f32 = 8.0;
/// The row of the state in hand.
const ROW: f32 = 40.0;

impl Build<'_> {
  pub(super) fn settings_colours(&mut self, ui: &mut Ui, r: Rect, edge: f32, s: &SettingsScene) {
    let rows: Vec<(usize, &RowScene)> = s.page.groups.iter().flat_map(|g| g.rows.iter().map(|(i, row)| (*i, row))).collect();
    if rows.is_empty() {
      controls::empty(ui, self.icons, Rect::from_min_size(r.min, vec2(r.width(), r.height().min(180.0))), "check", "No colour is changed here", "All shows the rest");
      return;
    }
    let (w, n) = (r.width(), s.states);
    let picker = s.picker.as_ref().filter(|p| !p.over);
    let beside = w >= PAD.1 + (LEAST + 0.5) * Comb::CELL.x + APART + Colours::SIZE.x;
    let left = if beside { PAD.1 } else { 4.0 };
    let per = Comb::per(w - left - if beside { APART + Colours::SIZE.x } else { 0.0 }, n);
    self.out.per = Some(per);
    let comb = Comb::size(n, per);
    // where each stands, before any is drawn
    let row_y = PAD.0 + if beside { comb.y.max(Colours::SIZE.y) } else { comb.y } + UNDER;
    let picker_at = if beside { vec2(w - Colours::SIZE.x, PAD.0) } else { vec2(left, row_y + ROW + UNDER) };
    let whole = if beside { row_y + ROW } else { picker_at.y + Colours::SIZE.y } + 12.0;
    let bar = Rect::from_min_max(r.min, pos2(edge, r.max.y));
    let seek = self.moved_to("settings: the colours", (s.seek, Some(s.focused)));
    let mut inner = ui.new_child(egui::UiBuilder::new().id_salt("settings: the colours").max_rect(r));
    Scroll::new("the rule's colours").show(&mut inner, r, bar, |ui, _| {
      ui.set_height(whole);
      let origin = pos2(r.min.x, ui.max_rect().min.y.round());
      let colours: Vec<Color32> = (0..n).map(|k| s.colours.get(k).map_or(Color32::WHITE, |c| Color32::from_rgb(c[0], c[1], c[2]))).collect();
      let on = vec![true; n];
      let changed: Vec<usize> = rows.iter().filter(|(_, row)| row.setting.shipped.is_some()).map(|(i, _)| i + 1).collect();
      let stand = Stand::default().focus(s.part == Some(Part::Page));
      let comb = Comb::new("The colours", &colours, &on).fixed(&[0]).hand(s.focused + 1).changed(&changed).stand(stand);
      for (k, resp) in comb.at(ui, origin + vec2(left, PAD.0), per).iter().enumerate().skip(1) {
        let i = k - 1;
        if resp.double_clicked() {
          self.out.intents.push(Command::Setting(SettingCmd::Type(s.section, i)));
        } else if resp.clicked() {
          self.out.intents.push(Command::Setting(SettingCmd::On(s.section, i)));
        }
        let label = format!("State {k}");
        self.lettered(resp, &label, Command::Setting(SettingCmd::On(s.section, i)));
        let said = rows.iter().find(|row| row.0 == i).map_or("", |row| row.1.setting.about.as_str());
        let c = controls::written(colours[k]);
        let body = if said.is_empty() { c } else { format!("{said}, {c}") };
        self.tells(resp, &Tip::new(&label).body(Some(&body)), None);
        if i == s.focused && seek {
          ui.scroll_to_rect(resp.rect.expand(Comb::CELL.y), None);
        }
      }
      if let Some((i, row)) = rows.iter().find(|row| row.0 == s.focused) {
        self.setting_shown(ui, Rect::from_min_size(origin + vec2(0.0, row_y), vec2(w, ROW)), s, *i, row, false, super::settings::Room::of(w));
        if let Some(p) = picker {
          self.picker(ui, origin + picker_at, s, p, &row.setting);
        }
      }
    });
  }

  /// The picker of the colour in hand, its upper left corner at `at`. Under the accent's stands what is held of it: whether its words can be read,
  /// and what it could be taken for.
  pub(super) fn picker(&mut self, ui: &mut Ui, at: Pos2, s: &SettingsScene, p: &PickerScene, st: &Setting) {
    let (id, i) = (s.section, p.i);
    let of = p.state.map(|s| s.to_string()).unwrap_or_default();
    let c = p.now.colour();
    let (words, near) = (look::contrast(c, look::PLATE), look::nearest(c));
    let figures = [format!("{words:.1} to 1"), format!("{:.2}", near.far)];
    let rests = [format!(", of {} at the least", look::WORDS), format!(", of {:.2} at the least", look::APART)];
    let nearest = format!("nearest: {}", near.of);
    let none = controls::read(&p.text).err();
    let mut held = Vec::new();
    if p.state.is_none() {
      held.push(Held { of: None, words: "words", figure: &figures[0], rest: &rests[0], wrong: words < look::WORDS });
      held.push(Held { of: Some(near.colour), words: &nearest, figure: &figures[1], rest: &rests[1], wrong: near.far < look::APART });
    }
    if let Some(why) = &none {
      // (in the place of what is held of a colour, for there is none)
      held.truncate(1);
      match held.last_mut() {
        Some(h) => *h = Held { of: None, words: why, figure: "", rest: "", wrong: true },
        None => held.push(Held { of: None, words: why, figure: "", rest: "", wrong: true }),
      }
    }
    let taken = |c: Color32| Some(look::nearest(c)).filter(|n: &Near| n.far < look::APART).map(|n| n.colour);
    let read = |c: Color32| look::contrast(c, look::PLATE) >= look::WORDS;
    let mut picker = Colours::new(&st.name, p.now, p.shipped.ink(), &p.text).of(&of).wrong(p.wrong.is_some()).typing(p.typing).held(&held);
    if p.state.is_none() {
      picker = picker.taken(&taken).read(&read);
    }
    let done = picker.at(ui, self.icons, at);
    if let Some(to) = done.to {
      self.out.intents.push(Command::Setting(SettingCmd::Colour(id, i, to)));
    }
    self.lettered(&done.typed.resp, &format!("{}, as it is written", st.name), Command::Setting(SettingCmd::Type(id, i)));
    if let Some(at) = done.typed.at {
      if !p.typing {
        self.out.intents.push(Command::Setting(SettingCmd::Type(id, i)));
      }
      self.out.intents.push(Command::Setting(SettingCmd::Caret(at)));
    }
    if c != p.shipped.ink() {
      let label = format!("Put back: {}", st.name);
      self.given(&done.back, &label, Command::Setting(SettingCmd::Set(id, i, Value::Shipped)));
      let was = format!("{} as shipped", p.shipped);
      self.tells(&done.back, &Tip::new(&label).key(self.keys.of("own.reset")).body(Some(&was)), None);
    }
  }

  /// A colour of a page, closed: a press opens its picker over the page, under it and 16 to its right, or over it where there is more room.
  pub(super) fn setting_colour(&mut self, ui: &Ui, at: Pos2, s: &SettingsScene, i: usize, st: &Setting, stand: Stand) {
    let Field::Colour(c) = st.field else { return };
    let picker = s.picker.as_ref().filter(|p| p.i == i);
    let open = picker.filter(|p| p.over);
    let resp = controls::Colour::new(&st.name, c.ink()).open(open.is_some()).stand(stand).at(ui, at);
    // (one whose picker is there already is typed in it)
    let press = if picker.is_some_and(|p| !p.over) { SettingCmd::Type(s.section, i) } else { SettingCmd::Picker(s.section, i) };
    self.given(&resp, &st.name, Command::Setting(press));
    let Some(p) = open else { return };
    let window = self.within();
    let size = Colours::new(&st.name, p.now, p.shipped.ink(), &p.text).held(&[Held { of: None, words: "", figure: "", rest: "", wrong: false }; 2]).size();
    let (under, over) = (resp.rect.max.y + 6.0, resp.rect.min.y - 6.0 - size.y);
    let y = if under + size.y <= window.max.y || over < window.min.y { under.min(window.max.y - size.y) } else { over };
    let at = Rect::from_min_size(pos2((resp.rect.min.x + 16.0).min(window.max.x - size.x), y).max(window.min).round(), size);
    self.over("settings: a colour's picker", at, |b, ui| b.picker(ui, at.min, s, p, st));
    if self.pressed_beside(&[at, resp.rect]) {
      self.out.intents.push(Command::Setting(SettingCmd::Leave));
    }
  }
}
