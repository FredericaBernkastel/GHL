//! The panel of boards (`vis.boards`): a tile for each digit a set of visuals is kept under, the one shown warm, one that keeps none faint; and
//! larger, a row each, with what the board is called and which visuals it is of.

use controls::{Ctl, Tile};

use super::*;
use crate::app::{
  pages::{Section, Value},
  vis_open::BoardTile,
  SettingCmd,
};

/// From the panel's top to the first of the tiles, under its tag head.
const UNDER_HEAD: f32 = 28.0;
/// The least between two tiles.
const APART: f32 = 8.0;
/// How wide the inside of the panel is from which its boards stand three by three.
const IN_THREES: f32 = 540.0;

impl Build<'_> {
  /// The nine tiles with no plate under them, as the main window's drawing has them, large ones where they fit; from the second step on a row a
  /// board on a plate.
  pub(super) fn boards_panel(&mut self, ui: &mut Ui, rect: Rect, step: usize) {
    let s = self.scene;
    if step == 0 {
      let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(ELayout::top_down(Align::Min)));
      self.tag_head(&mut cui, PanelId::Boards.icon(), PanelId::Boards.name());
      let needs = |t: Vec2| vec2(3.0 * t.x + 2.0 * APART, UNDER_HEAD + 3.0 * t.y + 2.0 * APART);
      let size = [Tile::LARGE, Tile::SMALL].into_iter().find(|&t| needs(t).x <= rect.width() && needs(t).y <= rect.height()).unwrap_or(Tile::SMALL);
      let across = size.x + ((rect.width() - 3.0 * size.x) / 2.0).clamp(APART, 18.0).floor();
      for (i, b) in s.boards.iter().enumerate() {
        let at = rect.min + vec2((i % 3) as f32 * across, UNDER_HEAD + (i / 3) as f32 * (size.y + APART));
        self.board_tile(ui, Rect::from_min_size(at, size), i, b);
      }
      return;
    }
    let inner = self.instrument(ui, PanelId::Boards, rect);
    if inner.width() >= IN_THREES {
      self.boards_in_threes(ui, inner);
      return;
    }
    // (rows as far apart as the panel is high, a caption's line further at the most)
    let pitch = ((inner.height() + APART) / s.boards.len().max(1) as f32).floor().clamp(Tile::SMALL.y + 2.0, Tile::SMALL.y + APART + 12.0);
    for (i, b) in s.boards.iter().enumerate() {
      let r = Rect::from_min_size(pos2(inner.min.x, inner.min.y + i as f32 * pitch), vec2(inner.width(), Tile::SMALL.y));
      if r.max.y > inner.max.y + 0.5 {
        break;
      }
      self.board_tile(ui, Rect::from_min_size(r.min, Tile::SMALL), i, b);
      let ctl = pos2(r.max.x - 18.0, r.min.y + 6.0);
      self.board_keeps(ui, ctl, i);
      let pen = controls::Pen::of(ui);
      let (x, room) = (r.min.x + Tile::SMALL.x + 12.0, ctl.x - 10.0 - r.min.x - Tile::SMALL.x - 12.0);
      let (name, of) = board_words(i + 1, b);
      let (name_ink, ink) = board_inks(b);
      let (_, cut) = pen.text_in(x, Align::Min, (r.min.y + 8.5, 15.0), theme::job(&name, name_font(), name_ink), room);
      let (_, more) = pen.text_in(x, Align::Min, (r.min.y + 23.0, 12.0), theme::job(&of, theme::kit_cap(), ink), room);
      self.board_said(ui, Rect::from_min_size(pos2(x, r.min.y), vec2(room, r.height())), (&name, &of), cut || more);
    }
  }

  /// In a wide panel the boards stand as their digits do on a pad, three by three, each with its tile, large where that fits, and its visuals a line
  /// each beside it.
  fn boards_in_threes(&mut self, ui: &Ui, inner: Rect) {
    const LINE: f32 = 12.0;
    let s = self.scene;
    let cell = vec2(((inner.width() - 2.0 * 20.0) / 3.0).floor(), (inner.height() / 3.0).floor());
    let size = if cell.x >= 260.0 && cell.y >= 90.0 { Tile::LARGE } else { Tile::SMALL };
    for (i, b) in s.boards.iter().enumerate() {
      let r = Rect::from_min_size(inner.min + vec2((i % 3) as f32 * (cell.x + 20.0), (i / 3) as f32 * cell.y), cell);
      let (name, of) = board_words(i + 1, b);
      let lines: Vec<&str> = if b.each.is_empty() { vec![&of] } else { b.each.to_vec() };
      // (four visuals of a shipped one and its name: what is free over and under them is shared)
      let y = r.min.y + ((r.height() - 18.0 - 4.0 * LINE) / 2.0).max(0.0).floor();
      self.board_tile(ui, Rect::from_min_size(pos2(r.min.x, y), size), i, b);
      let ctl = pos2(r.max.x - 18.0, y);
      self.board_keeps(ui, ctl, i);
      let pen = controls::Pen::of(ui);
      let x = r.min.x + size.x + 12.0;
      let (name_ink, ink) = board_inks(b);
      let (_, mut cut) = pen.text_in(x, Align::Min, (y + 8.5, 15.0), theme::job(&name, name_font(), name_ink), ctl.x - 10.0 - x);
      let fit = ((r.max.y - y - 18.0) / LINE).max(0.0) as usize;
      cut |= fit < lines.len();
      for (k, l) in lines.iter().take(fit).enumerate() {
        cut |= pen.text_in(x, Align::Min, (y + 23.0 + k as f32 * LINE, LINE), theme::job(l, theme::kit_cap(), ink), r.max.x - x).1;
      }
      self.board_said(ui, Rect::from_min_max(pos2(x, y), pos2(ctl.x - 10.0, (y + 18.0 + lines.len() as f32 * LINE).min(r.max.y))), (&name, &of), cut);
    }
  }

  /// The small button at `at` that keeps the visuals open now as the board `i`.
  fn board_keeps(&mut self, ui: &Ui, at: Pos2, i: usize) {
    let off = self.scene.boards_off;
    let label = format!("Keep the visuals that are open as board {}", i + 1);
    let resp = Ctl::new(&label, "bookmark-plus").stand(Stand::default().off(off)).at(ui, self.icons, at);
    self.given(&resp, &label, Command::Setting(SettingCmd::Give(Section::Visuals, i, Value::Press)));
    self.tells(&resp, &Tip::new(&label).why(off), None);
  }

  /// What a board's words say, for a reader of the screen, and in a tip where they were cut.
  fn board_said(&mut self, ui: &Ui, r: Rect, (name, of): (&str, &str), cut: bool) {
    let resp = controls::said(ui, r, &format!("{name}: {of}"));
    if cut {
      self.tells(&resp, &Tip::new(name).body(Some(of)), None);
    }
  }

  /// A board's tile in `r`: a press on it is F and its digit, and says which board that is.
  fn board_tile(&mut self, ui: &Ui, r: Rect, i: usize, b: &BoardTile) {
    let (name, of) = board_words(i + 1, b);
    let label = format!("Board {}", i + 1);
    let digit = (i + 1).to_string();
    let resp = Tile::new(&label, &digit).on(b.on).empty(b.of.is_empty()).show(ui, r);
    self.given(&resp, &label, Command::arg("vis.board", Arg::Digit(i as u8 + 1)));
    let title = if b.name.is_some() { format!("{label}, {name}") } else { label };
    self.tells(&resp, &Tip::new(&title).key(Some(&Group::Visuals.digit(i + 1))).body(Some(&of)), None);
  }
}

fn name_font() -> egui::FontId {
  egui::FontId::new(theme::size("--k-t-label"), theme::semibold())
}

/// The colours of a board's name and of its visuals'.
fn board_inks(b: &BoardTile) -> (Color32, Color32) {
  match (b.on, b.of.is_empty()) {
    (true, _) => (Ink::hot(), Ink::ink2()),
    (_, true) => (Ink::ink3(), Ink::ink3()),
    _ => (Ink::ink(), Ink::ink2()),
  }
}

/// What a board is called, and which visuals it is of.
fn board_words(d: usize, b: &BoardTile) -> (String, String) {
  if b.of.is_empty() {
    return ("Empty".into(), format!("{} keeps what is open", Group::Visuals.digit(d)));
  }
  (b.name.clone().unwrap_or_else(|| "One's own".into()), b.of.clone())
}
