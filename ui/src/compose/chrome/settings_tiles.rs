//! The page of the arrangements (`own.layout`, ui/spec.html, Making it one's own): each as a small window, as many side by side as fit; and under
//! them a line for the one in hand, its name and what can be done with it.

use controls::{icons::Icon, Button, Field as Line, Kind, Mini, MiniPanel, Pic, Scroll, Stand, Stands, Tip};

use super::*;
use crate::app::{
  arrangements_page::{Laid, Tile},
  pages::{Field, Setting, Value},
  settings_window::{Hit, Part, RowScene, SettingCmd, SettingsScene},
};

/// Over the tiles and at their left; and between them and the line under them.
const PAD: (f32, f32) = (10.0, 4.0);
const UNDER: f32 = 24.0;
/// The line's field, what lies between its parts, and how high it is.
const NAME: f32 = 208.0;
const GAP: f32 = 10.0;
const LINE: f32 = 28.0;

impl Build<'_> {
  pub(super) fn settings_tiles(&mut self, ui: &mut Ui, r: Rect, edge: f32, s: &SettingsScene) {
    let rows = || s.page.groups.iter().flat_map(|g| g.rows.iter().map(|(i, row)| (*i, row)));
    let tiles: Vec<(usize, &RowScene, &Tile)> = rows().filter_map(|(i, row)| if let Field::Tile(t) = &row.setting.field { Some((i, row, t)) } else { None }).collect();
    let done: Vec<(usize, &RowScene)> = rows().filter(|(_, row)| !matches!(row.setting.field, Field::Tile(_))).collect();
    if tiles.is_empty() {
      let way = "What is kept here is a person's own: nothing of it is changed from what the program ships";
      controls::empty(ui, self.icons, Rect::from_min_size(r.min, vec2(r.width(), r.height().min(180.0))), "check", "Nothing is changed here", way);
      return;
    }
    let w = r.width() - PAD.1;
    let per = Mini::per(w);
    self.out.per = Some(per);
    let y = PAD.0 + Mini::place(tiles.len() - 1, per).y + Mini::SIZE.y + UNDER;
    // (its parts one after another, on as many lines as they take)
    let line = self.line_of(ui.painter(), &done, w);
    let whole = y + line.last().map_or(0.0, |p| p.max.y) + 12.0;
    let seek = self.moved_to("settings: the arrangements", (s.seek, Some(s.focused)));
    let bar = Rect::from_min_max(r.min, pos2(edge, r.max.y));
    let mut inner = ui.new_child(egui::UiBuilder::new().id_salt("settings: the arrangements").max_rect(r));
    Scroll::new("the arrangements").show(&mut inner, r, bar, |ui, view| {
      ui.set_height(whole);
      let origin = pos2(r.min.x + PAD.1, ui.max_rect().min.y.round());
      for &(i, row, tile) in &tiles {
        let from = Mini::place(i, per) + vec2(0.0, PAD.0);
        let at = Rect::from_min_size(origin + from, Mini::SIZE);
        if i == s.focused && seek {
          ui.scroll_to_rect(if i < per { Rect::from_min_max(at.min - vec2(0.0, PAD.0), at.max) } else { at }.expand2(vec2(0.0, 6.0)), None);
        }
        if from.y + Mini::SIZE.y >= view.min.y && from.y <= view.max.y {
          self.tile(ui, at.min, s, i, row, tile);
        }
      }
      for ((i, row), at) in done.iter().zip(&line) {
        let at = at.translate(origin.to_vec2() + vec2(0.0, y));
        if *i == s.focused && seek {
          ui.scroll_to_rect(at.expand2(vec2(0.0, 12.0)), None);
        }
        self.tile_line(ui, at, s, *i, row);
      }
    });
  }

  /// A tile of the page: a press takes it in hand, two bring it back. That of one more asks for its name at once.
  fn tile(&mut self, ui: &mut Ui, at: Pos2, s: &SettingsScene, i: usize, row: &RowScene, tile: &Tile) {
    let st = &row.setting;
    let stand = Stand::default().focus(s.part == Some(Part::Page) && i == s.focused);
    let nothing = Laid::default();
    let laid = s.minis.get(i).unwrap_or(&nothing);
    let panels: Vec<MiniPanel> = laid
      .panels
      .iter()
      .map(|&(id, rect, middle)| {
        let picture = Mini::side(laid.window, rect).and_then(|side| self.picture_of(id, side));
        let of = match id {
          _ if middle => Stands::Middle,
          PanelId::Vis(_) => Stands::Visual,
          _ => Stands::Panel,
        };
        MiniPanel { rect, picture, of }
      })
      .collect();
    let mini = if tile.kept.is_some() { Mini::new(&st.name, &st.about, laid.window, STRIP, &panels) } else { Mini::more(&st.name, &st.about) };
    let mut dim = ui.new_child(egui::UiBuilder::new().max_rect(ui.max_rect()));
    if row.found == Some(Hit::Not) {
      dim.set_opacity(0.4);
    }
    let (resp, cut) = mini.hand(i == s.tile).here(tile.here).lit(&row.lit).stand(stand).at(&dim, self.icons, at);
    let take = Command::Setting(SettingCmd::Tile(tile.kept.clone(), false));
    if resp.double_clicked() && tile.kept.is_some() {
      self.out.intents.push(Command::Setting(SettingCmd::Tile(tile.kept.clone(), true)));
    } else if resp.clicked() {
      self.out.intents.push(take.clone());
    }
    self.lettered(&resp, &st.name, take);
    if cut {
      self.tells(&resp, &Tip::new(&st.name).body(Some(&st.about)), None);
    }
  }

  /// A panel's pictogram, `side` points a side: a visual's is its lamp's.
  fn picture_of(&mut self, id: PanelId, side: f32) -> Option<Icon> {
    match self.pic_of(id) {
      Pic::Icon(name) => self.icon_at(name, side),
      Pic::Svg(key, svg) => self.icons.get_svg(&self.ctx, key, svg, side),
    }
  }

  /// Where the parts of the line lie in a room `w` wide, from its beginning.
  fn line_of(&self, p: &egui::Painter, done: &[(usize, &RowScene)], w: f32) -> Vec<Rect> {
    let mut at = Pos2::ZERO;
    done
      .iter()
      .map(|(_, row)| {
        let size = match &row.setting.field {
          Field::Text(_) => vec2(NAME.min(w), Line::HIGH + if row.wrong.is_some() { 16.0 } else { 0.0 }),
          _ => press_of(&row.setting, Stand::default()).size(p),
        };
        if at.x > 0.0 && at.x + size.x > w {
          at = pos2(0.0, at.y + LINE + GAP + if done.iter().any(|d| d.1.wrong.is_some()) { 12.0 } else { 0.0 });
        }
        // (the field in the middle of the buttons)
        let r = Rect::from_min_size(at + vec2(0.0, if size.y < LINE { ((LINE - Line::HIGH) / 2.0).floor() } else { 0.0 }), size);
        at.x += size.x + GAP;
        r
      })
      .collect()
  }

  /// A part of the line for the tile in hand: its name's field, or a button.
  fn tile_line(&mut self, ui: &mut Ui, r: Rect, s: &SettingsScene, i: usize, row: &RowScene) {
    let st = &row.setting;
    let id = s.section;
    let focus = s.part == Some(Part::Page) && i == s.focused;
    let stand = Stand::default().focus(focus).off(st.enabled.as_ref().err().map(String::as_str));
    let resp = match &st.field {
      Field::Text(name) => {
        let kept = controls::Edit::new(name.as_str());
        let typing = s.typing.as_ref().filter(|_| i == s.focused);
        let field = Line::new(&st.name, typing.unwrap_or(&kept)).hint(st.empty).typing(typing.is_some()).wrong(row.wrong.is_some()).stand(stand);
        let typed = field.show(ui, self.icons, Rect::from_min_size(r.min, vec2(r.width(), Line::HIGH)));
        if let Some(why) = &row.wrong {
          controls::wrong(ui, self.icons, pos2(r.min.x, r.min.y + Line::HIGH + 4.0), why, r.width().max(300.0));
        }
        self.lettered(&typed.resp, &st.name, Command::Setting(SettingCmd::Type(id, i)));
        if let Some(at) = typed.at.filter(|_| st.enabled.is_ok()) {
          if typing.is_none() {
            self.out.intents.push(Command::Setting(SettingCmd::Type(id, i)));
          }
          self.out.intents.push(Command::Setting(SettingCmd::Caret(at)));
        }
        typed.resp
      }
      _ => {
        let resp = press_of(st, stand).show(ui, self.icons, r);
        if st.enabled.is_ok() {
          self.given(&resp, &st.name, Command::Setting(SettingCmd::Set(id, i, Value::Press)));
        }
        resp
      }
    };
    self.tells(&resp, &Tip::new(&st.name).body(Some(&st.about)).why(st.enabled.as_ref().err().map(String::as_str)), None);
  }
}

/// The button of a part of the line; the first of them is the one that is mostly wanted.
fn press_of<'a>(st: &'a Setting, stand: Stand<'a>) -> Button<'a> {
  let first = st.press == crate::app::arrangements_page::DONE[1];
  Button::new(&st.name, st.press).kind(if first { Kind::Plain } else { Kind::Line }).stand(stand)
}
