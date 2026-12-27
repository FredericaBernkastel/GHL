//! The drawer of patterns (ui/spec.html, Files and settings; `file.library`) and its tab.

use controls::{wires, Column, End, Field, Node, Pen, Scroll, Table, TREE_ROW};

use super::*;

/// The columns past a file's name, at the drawer's largest step: its rule, its size, the day it was last written.
const RULE: f32 = 128.0;
const SIZE: f32 = 74.0;
const DAY: f32 = 84.0;
/// The least a name keeps beside them.
const NAME: f32 = 180.0;

impl Build<'_> {
  /// The library of patterns (`file.library`), as the main window's drawing has it (`.drawer`): on a float plate cut at two corners with its bar,
  /// the head, the field that narrows the list, and the tree (`.k-tree`), a row of 24 points a folder or a file on its wires, the open pattern's
  /// marked. At its smallest step the open pattern's folder alone, its field only while it is typed in; at its largest each file's rule, size and
  /// day in columns, under heads that sort by them.
  pub(super) fn drawer(&mut self, ui: &mut Ui, rect: Rect, step: usize) {
    let s = self.scene;
    self.plate(ui, PanelId::Drawer, rect, Bar::Right);
    // (`.drawer`: 14 4 14 0; its head and its field 20 in from the left and 12 from the right)
    let inner = Rect::from_min_max(pos2(rect.min.x, rect.min.y + 14.0), pos2(rect.max.x - 4.0, rect.max.y - 14.0));
    let (left, right) = (inner.min.x + 20.0, inner.max.x - 12.0);
    let mut hui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(left, inner.min.y), pos2(right, inner.min.y + 30.0))).layout(ELayout::top_down(Align::Min)));
    self.kit_head(&mut hui, "library", "Patterns");
    if rect.height() <= HEAD {
      return; // minimized: its head on its plate, all there is of it
    }
    let mut y = inner.min.y + 30.0 + 8.0;
    if step >= 1 || s.drawer_typing || !s.drawer_filter.is_empty() {
      let f = Field::new("Narrow the patterns", &s.drawer_filter).icon("list-filter").hint("type to narrow").stand(Stand::default().focus(s.drawer_typing));
      let t = f.show(ui, self.icons, Rect::from_min_max(pos2(left, y), pos2(right, y + Field::HIGH)));
      self.lettered(&t.resp, "Narrow the patterns", Command::Drawer(DrawerCmd::Field));
      if let Some(at) = t.at {
        self.out.intents.extend([Command::Drawer(DrawerCmd::Field), Command::Caret(at)]);
      }
      y += Field::HIGH + 8.0;
    }
    let wide = step >= 2 && inner.width() >= NAME + RULE + SIZE + DAY;
    let heads = ["name", "rule", "size", "date"].into_iter().zip([inner.width() - RULE - SIZE - DAY, RULE, SIZE, DAY]);
    let of: Vec<Column> = heads.map(|(head, wide)| Column { head, wide, num: head == "size" }).collect();
    if wide && s.drawer_ready {
      let heads =
        Table::new("Patterns", &of).sorted(Some(s.drawer_sort as usize)).heads(ui, self.icons, Rect::from_min_size(pos2(inner.min.x, y), vec2(inner.width(), Table::HEADS)));
      for (i, resp) in heads.iter().enumerate() {
        self.given(resp, &format!("Patterns: sort by {}", of[i].head), Command::Drawer(DrawerCmd::Sort(i as u8)));
      }
      y += Table::HEADS;
    }
    let tree = Rect::from_min_max(pos2(inner.min.x, y), inner.max);
    let none = Rect::from_min_size(tree.min, vec2(tree.width(), tree.height().min(170.0)));
    if !s.drawer_ready {
      self.waits(ui, none, Await::Patterns, "Reading the library", "A moment, the first time");
      return;
    }
    if s.drawer.is_empty() && !s.drawer_filter.is_empty() {
      controls::empty(ui, self.icons, none, "list-filter", "Nothing found", &format!("No pattern's name holds \u{201c}{}\u{201d}", s.drawer_filter));
      return;
    }
    // the row chosen by the keys kept in view as it moves, and the open pattern's as it opens, two rows from the list's ends where it can be, so
    // that its neighbours show
    let chosen = (s.focus == Focus::Panel(PanelId::Drawer)).then_some(s.drawer_selected);
    let current = s.drawer.iter().position(|l| l.current);
    let goal = self.moved_to("drawer-in-view", (chosen, current, s.drawer.len())).then(|| chosen.or(current)).flatten();
    let on = wires(s.drawer.iter().map(|l| l.row.depth));
    Scroll::new("the patterns").show(ui, tree, tree, |ui, view| {
      ui.set_height(TREE_ROW * s.drawer.len() as f32);
      let origin = ui.max_rect().min;
      for (i, l) in s.drawer.iter().enumerate() {
        let row = Rect::from_min_size(pos2(tree.min.x, origin.y + TREE_ROW * i as f32), vec2(tree.width(), TREE_ROW));
        if goal == Some(i) {
          ui.scroll_to_rect(row.expand2(vec2(0.0, (2.0 * TREE_ROW).min(((tree.height() - TREE_ROW) / 2.0).max(0.0)))), None);
        }
        if row.max.y - origin.y >= view.min.y && row.min.y - origin.y <= view.max.y {
          self.drawer_row(ui, row, (i, l), on[i], step, wide.then_some(&of[..]), chosen == Some(i));
        }
      }
    });
  }

  /// A row of the drawer's tree: a folder, with how many patterns it holds; a file, with its rule, or with its columns `of`.
  #[allow(clippy::too_many_arguments)]
  fn drawer_row(&mut self, ui: &Ui, row: Rect, (i, l): (usize, &DrawerLine), wires: u64, step: usize, of: Option<&[Column]>, focus: bool) {
    let holds = crate::app::values::group(l.row.count as u64);
    let end = match (l.row.folder, of) {
      (true, _) => End::Words(&holds),
      (false, Some(of)) => End::Room(of[1..].iter().map(|c| c.wide).sum()),
      (false, None) => l.rule.as_deref().filter(|_| step >= 1 && self.scene.drawer_rules).map_or(End::None, End::Words),
    };
    let lit = crate::app::settings_tree::found_in(&l.row.name, &self.scene.drawer_filter).unwrap_or_default();
    let node = Node {
      name: &l.row.name,
      nth: i,
      words: &l.row.name,
      depth: l.row.depth,
      can: l.row.folder,
      open: l.row.open,
      icon: Some(if l.row.folder { "folder" } else { "file" }),
      mono: !l.row.folder,
      lit: &lit,
      end,
      on: l.current,
      focus,
      ..Default::default()
    };
    let (resp, _) = node.show(ui, self.icons, row, wires);
    if let (false, Some(of)) = (l.row.folder, of) {
      let mut pen = Pen::of(ui);
      if l.current {
        pen = pen.over(pen.mix(Ink::chrome(), 0.2));
      }
      let mid = row.center().y;
      let (cap, num) = (theme::kit_cap(), egui::FontId::new(theme::size("--k-t-cap"), theme::numbers()));
      let mut x = row.min.x + of[0].wide;
      if let Some(rule) = &l.rule {
        pen.text_in(x + 18.0, Align::Min, (mid, cap.size), one_face(rule, &cap), of[1].wide - 22.0);
      }
      x += of[1].wide + of[2].wide;
      pen.text(x, Align::Max, (mid, num.size), one_face(&format!("{} KB", crate::app::values::group(l.row.size.div_ceil(1024))), &num));
      pen.text(x + 18.0, Align::Min, (mid, num.size), one_face(&date(l.row.modified), &num));
    }
    let body = match (l.size, l.population) {
      (Some((w, h)), Some(p)) => Some(format!("{} × {} cells · population {}", crate::app::values::group(w), crate::app::values::group(h), crate::app::values::group(p))),
      _ => None,
    };
    self.tells(&resp, &Tip::new(&l.row.name).body(body.as_deref()), None);
    self.given(&resp, &l.row.name, Command::Drawer(DrawerCmd::Row(i)));
  }

  /// The drawer's tab (`.k-grip`): the chrome at 30 % on the drawer's edge, its outer corners cut by 8, the
  /// drawer's icon of 12 in its middle in the second ink. A click puts the drawer away; the tab then stands at
  /// the window's edge, and a click brings the drawer back. Whether there is one.
  pub(super) fn tab(&mut self) -> bool {
    let Some(t) = self.scene.layout.tab else { return false };
    let away = self.scene.layout.panel(PanelId::Drawer).is_none_or(|p| p.shown == Shown::Closed);
    let ctx = self.ctx.clone();
    self.area("drawer tab", t.rect.min, Order::Middle).show(&ctx, |ui| {
      controls::draw::stand_on(ui, self.under());
      let (r, _) = ui.allocate_exact_size(t.rect.size(), Sense::hover());
      let label = "Grip: the drawer of patterns";
      let resp = controls::Grip::new(label, "panel-left").mirrored(t.mirrored).show(ui, self.icons, r);
      let tip = Tip::new(if away { "Bring the drawer of patterns back" } else { "Put the drawer of patterns away" }).key(self.keys.of("frame.left"));
      self.tells(&resp, &tip, None);
      self.given(&resp, label, Command::act("frame.left"));
    });
    true
  }
}

/// `text` in one face, faint: a file's rule and its figures.
fn one_face(text: &str, font: &egui::FontId) -> egui::text::LayoutJob {
  egui::text::LayoutJob::simple_singleline(text.to_string(), font.clone(), Ink::ink3())
}

/// A day, from seconds since 1970: `2026-12-06`.
fn date(secs: u64) -> String {
  if secs == 0 {
    return String::new();
  }
  // civil from days (Howard Hinnant's algorithm)
  let z = (secs / 86_400) as i64 + 719_468;
  let era = z.div_euclid(146_097);
  let doe = z - era * 146_097;
  let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
  let y = yoe + era * 400;
  let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
  let mp = (5 * doy + 2) / 153;
  let d = doy - (153 * mp + 2) / 5 + 1;
  let m = if mp < 10 { mp + 3 } else { mp - 9 };
  format!("{}-{m:02}-{d:02}", if m <= 2 { y + 1 } else { y })
}
