//! A thing longer than its room: it scrolls, and a pale thumb at its right edge says where it is (`.k-scroll`). The scrolling itself is
//! egui's; the thumb is the kit's, and is dragged.

use egui::{pos2, scroll_area::ScrollBarVisibility, vec2, Id, Rect, Role, ScrollArea, Sense, Ui, UiBuilder, Vec2, WidgetInfo};

use crate::{theme::Ink, Pen};

/// A room something scrolls in.
#[derive(Clone, Copy, Debug)]
pub struct Scroll<'a> {
  name: &'a str,
  /// follow what is added at its foot, while it is at its foot
  follow: bool,
}

/// What a scrolled room hands back.
pub struct Scrolled<R> {
  pub inner: R,
  /// how far down it is, and how long all of it is
  pub at: f32,
  pub whole: f32,
}

impl<'a> Scroll<'a> {
  pub fn new(name: &'a str) -> Self {
    Scroll { name, follow: false }
  }
  pub fn follow(mut self, follow: bool) -> Self {
    self.follow = follow;
    self
  }

  /// `add` in `r`, given what of it is in view: it sets its own height ([`Ui::set_height`]) and draws from `ui.max_rect().min` on. The thumb
  /// stands two from the right edge of `bar`.
  pub fn show<R>(self, ui: &mut Ui, r: Rect, bar: Rect, add: impl FnOnce(&mut Ui, Rect) -> R) -> Scrolled<R> {
    let id = ui.scope_id().with(("scroll", self.name));
    let r = Rect::from_min_size(r.min, r.size().max(Vec2::ZERO));
    let mut inner = ui.new_child(UiBuilder::new().id_salt(id).max_rect(r));
    inner.set_clip_rect(r.intersect(ui.clip_rect()));
    inner.spacing_mut().item_spacing = Vec2::ZERO;
    // where the thumb was dragged to, a pass before: taken from the foot, it is not brought back there
    let asked = Id::unique(("scroll asked", id));
    let to = ui.ctx().data_mut(|d| d.remove_temp::<f32>(asked));
    // (its view is the room it has, however low: egui's own is no lower than 64)
    let mut area = ScrollArea::vertical()
      .id_salt(id)
      .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
      .auto_shrink([false, false])
      .min_scrolled_height(0.0)
      .stick_to_bottom(self.follow && to.is_none());
    if let Some(to) = to {
      area = area.vertical_scroll_offset(to);
    }
    let out = area.show_viewport(&mut inner, |ui, view| add(ui, view));
    let (view, whole) = (out.inner_rect.height(), out.content_size.y);
    let at = out.state.clamped_offset().y;
    if whole > view + 0.5 {
      if let Some(to) = thumb(ui, self.name, bar, at, view, whole) {
        ui.ctx().data_mut(|d| d.insert_temp(asked, to));
        ui.ctx().request_repaint();
      }
    }
    Scrolled { inner: out.inner, at, whole }
  }
}

/// The lowest a thumb is, and so the lowest room that has one.
const LEAST: f32 = 12.0;

/// The thumb of a room `view` high in something `whole` high, `at` down it, at the right edge of `r`; dragged or pressed, where it asks to
/// be. It is held where it was taken; pressed beside it, its middle comes there.
pub fn thumb(ui: &Ui, name: &str, r: Rect, at: f32, view: f32, whole: f32) -> Option<f32> {
  if r.height() <= LEAST {
    return None;
  }
  let track = Rect::from_min_max(pos2(r.max.x - 9.0, r.min.y), r.max);
  let resp = ui.interact(track, Id::unique(("scroll bar", ui.scope_id(), name)), Sense::click_and_drag());
  let name = format!("Scroll {name}");
  resp.widget_info(|| WidgetInfo::labeled(Role::ScrollBar, true, &name));
  let high = (r.height() * view / whole).clamp(LEAST, r.height());
  let free = (r.height() - high).max(1.0);
  let most = (whole - view).max(1.0);
  let on = resp.hovered() || resp.dragged();
  let w = if on { 5.0 } else { 3.0 };
  let y = r.min.y + free * (at / most).clamp(0.0, 1.0);
  let pen = Pen::of(ui);
  pen.rect(Rect::from_min_size(pos2(r.max.x - 2.0 - w, y), vec2(w, high)), pen.mix(Ink::chrome2(), if on { 0.85 } else { 0.55 }));
  // how far under the thumb's upper end it is held, from the pass of the press to that of the release
  let taken = resp.id.with("taken");
  let down = resp.is_pointer_button_down_on();
  let held = ui.ctx().data(|d| d.get_temp::<f32>(taken)).or_else(|| {
    let press = ui.input(|i| i.pointer.press_origin()).filter(|_| down)?;
    Some(if (y..=y + high).contains(&press.y) { press.y - y } else { high / 2.0 })
  });
  ui.ctx().data_mut(|d| match held.filter(|_| down) {
    Some(h) => drop(d.insert_temp(taken, h)),
    None => d.remove::<f32>(taken),
  });
  let q = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked())?;
  Some(((q.y - held.unwrap_or(high / 2.0) - r.min.y) / free).clamp(0.0, 1.0) * most)
}
