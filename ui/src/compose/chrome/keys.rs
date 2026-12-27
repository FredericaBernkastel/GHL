//! The keys panel (`keys.help`, `keys.prefix`): the keyboard, each key with what it does where the focus is; or, while a group is open, the
//! group's own keys in their places.

use controls::{Button, Keyboard, Kind, OnKey, Pen};

use super::*;
use crate::layout::KEYS_ROUND;

impl Build<'_> {
  /// The keys panel over everything, in the window's middle, while Alt is held or a group is open: gone when that ends.
  pub(super) fn keys_panel(&mut self) {
    let s = self.scene;
    let Some(k) = &s.keys_panel else { return };
    let r = s.layout.keys_panel;
    self.over("keys panel", r, |b, ui| {
      ui.painter().add(egui::epaint::Shadow { offset: [0, 0], blur: 96, spread: 0, color: Color32::BLACK }.as_shape(r, 0.0));
      crate::compose::kit::window_plate(ui.painter(), r, Bar::Right);
      controls::draw::stand_on(ui, plate_under(false));
      let pen = Pen::of(ui);
      let inner = Rect::from_min_max(r.min + vec2(KEYS_ROUND.x / 2.0, 20.0), r.max - vec2(KEYS_ROUND.x / 2.0, 0.0));
      let ppp = b.ctx.pixels_per_point();
      let (head, cap) = (theme::kit_font("--k-t-head"), theme::kit_cap());
      let base = line::base(&head, inner.min.y, head.size, ppp);
      pen.icon(b.icons, "keyboard", pos2(inner.min.x, inner.min.y + (head.size - 24.0) / 2.0), 24.0, Ink::holo2());
      let x = line::put(&pen.p, inner.min.x + 34.0, Align::Min, base, theme::job("Keys", head, Ink::glow())).max.x;
      line::put(&pen.p, x + 18.0, Align::Min, base, theme::job(&k.title, cap.clone(), Ink::ink2()));
      controls::said(ui, Rect::from_min_size(inner.min, vec2(inner.width(), 30.0)), &k.title);

      let unit = ((inner.width() + 4.0) / (Keyboard::size(1.0).x + 4.0)).round();
      let at = pos2(inner.min.x, inner.min.y + 30.0 + 16.0);
      let mut hit = None;
      let of: Vec<OnKey> =
        k.caps.iter().map(|c| OnKey { key: &c.key, words: &c.label, icon: Some(c.icon.as_str()).filter(|i| !i.is_empty()), then: c.then, faint: c.faint }).collect();
      let down: Vec<&str> = k.down.iter().map(String::as_str).collect();
      if let Some(foot) = k.hit.as_deref().and_then(|key| Keyboard::foot(key, at, unit)) {
        // (over its cap, which is drawn first)
        hit = Some(foot);
      }
      for (c, resp) in k.caps.iter().zip(Keyboard { of: &of, held: &k.held, down: &down }.show(ui, b.icons, at, unit)) {
        let Some(resp) = resp else { continue };
        b.tells(&resp, &Tip::new(&c.label).key(Some(&c.key)), None);
        if resp.clicked() {
          b.out.intents.push(Command::Key(c.press));
          resp.surrender_focus();
        }
      }
      if let Some(foot) = hit {
        b.slot_at(ui, foot, Slot::Hit, FaceId::Cap, Color32::WHITE, Align::Min);
      }

      let y = at.y + Keyboard::size(unit).y + 12.0;
      let (label, words, key, icon, command) = match k.group {
        Some(_) => ("Close the group of keys", "Close the group", Some("Esc"), "x", Command::key(crate::keys::Key::Escape)),
        None => ("Every action by its name", "Every action by its name", b.keys.of("keys.palette"), "search", Command::act("keys.palette")),
      };
      let more = Button::new(label, words).icon(icon).key(key).kind(Kind::Quiet).up_to(ui, b.icons, pos2(inner.max.x + 16.0, y));
      b.given(&more, label, command);
      let mut left = more.rect.min.x;
      if k.stays {
        let away = Button::new("Close the keys", "Close").icon("x").key(Some("Esc")).kind(Kind::Quiet).up_to(ui, b.icons, pos2(left, y));
        b.given(&away, "Close the keys", Command::act("keys.help"));
        left = away.rect.min.x;
      }
      let note = match k.group {
        Some(_) => "the group's keys have the board until one of them is pressed",
        None => "a warm bar: a key that opens a group, whose second keys then take the board\u{2019}s place · with Shift or Ctrl held too, their keys",
      };
      pen.text_in(inner.min.x, Align::Min, (y + 14.0, 12.0), theme::job(note, cap, Ink::ink2()), left - 12.0 - inner.min.x);
      controls::said(ui, Rect::from_min_size(pos2(inner.min.x, y), vec2(left - 12.0 - inner.min.x, 28.0)), note);
    });
    if k.stays && self.pressed_beside(&[r]) {
      self.out.intents.push(Command::act("keys.help"));
    }
  }
}
