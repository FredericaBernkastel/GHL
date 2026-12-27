//! What comes up over the chrome and goes again: a control's tip, a list, a question; and the chrome's part in every control of the crate's:
//! its letters, and the command a press on it is.

use controls::{draw, Ask, Button, Hangs, Kind, Shelf, Tip, Tipped, Toast};

use super::*;
use crate::app::message::Said;

/// How wide a question is, and how far under the strip it hangs.
const QUESTION: f32 = 460.0;
const HUNG: f32 = 14.0;

/// The colour a float plate comes to on the screen, which the controls on it are mixed with: with the halo of its own cover showing through it
/// (`halo` on), or as a window's that stands apart from the chrome.
pub(super) fn plate_under(halo: bool) -> Color32 {
  let [r, g, b] = crate::compose::halo::plate_shown(halo).map(|v| (v * 255.0).round() as u8);
  Color32::from_rgb(r, g, b)
}

impl Build<'_> {
  /// A control of the crate's: `label` for the letters that name controls, and `command` what a click on it does. (What it is to a reader of
  /// the screen it has said itself.)
  pub(super) fn given(&mut self, r: &egui::Response, label: &str, command: Command) {
    if r.clicked() {
      self.out.intents.push(command.clone());
    }
    self.lettered(r, label, command);
  }

  /// `r` has a letter in the keys' mode, which does `command`, where it is seen: with its middle in view, not scrolled out of it or under a foot.
  pub(super) fn lettered(&mut self, r: &egui::Response, label: &str, command: Command) {
    let seen = r.interact_rect;
    if seen.is_positive() && seen.contains(r.rect.center()) {
      self.out.controls.push(Control { label: label.to_string(), rect: r.rect.intersect(seen), command });
    }
  }

  /// The tip of `resp`, while egui would show one: after the pointer has rested on it, and as long as it stays. It is led from the control, or
  /// `hangs` as asked.
  pub(super) fn tells(&mut self, resp: &egui::Response, tip: &Tip<'_>, hangs: Option<Hangs>) -> Option<Tipped> {
    // (egui's own tooltip says when, and says it to a reader of the screen: the name and the key, two apart, and its lines; it draws nothing)
    let mut tooltip = if resp.enabled() { egui::Tooltip::for_enabled(resp) } else { egui::Tooltip::for_disabled(resp) };
    tooltip.popup = tooltip.popup.frame(egui::Frame::NONE);
    let named = match tip.key {
      Some(k) => format!("{}  {k}", tip.name),
      None => tip.name.to_string(),
    };
    let shown = tooltip.show(|ui| {
      for (role, words) in [(egui::Role::Tooltip, Some(named.as_str())), (egui::Role::Label, tip.why), (egui::Role::Label, tip.body)] {
        if let Some(t) = words {
          let (_, r) = ui.allocate_exact_size(vec2(1.0, 1.0), Sense::hover());
          r.widget_info(|| egui::WidgetInfo::labeled(role, true, t));
        }
      }
    });
    shown?;
    let p = self.ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::unique("a control's tip")));
    Some(tip.draw(&p, hangs.unwrap_or(Hangs::From(resp.rect)), self.window()))
  }

  /// The window this chrome is in.
  pub(super) fn window(&self) -> Rect {
    self.ctx.content_rect()
  }

  /// What of the window there is for what hangs from a control: under the strip, or a panel's own window's head, four from its edges.
  pub(super) fn within(&self) -> Rect {
    let w = self.window();
    let head = match self.scene.dialog {
      Some(_) => controls::Dialog::HEAD,
      None if self.own => controls::TitleBar::HIGH,
      None => STRIP,
    };
    Rect::from_min_max(pos2(w.min.x + 4.0, w.min.y + head + 4.0), pos2(w.max.x - 4.0, w.max.y - 4.0))
  }

  /// `add` in `r`, over the panels and the strip: a list that hangs from its control, a question. It stands apart from the chrome under it.
  pub(super) fn over(&mut self, id: impl std::hash::Hash + std::fmt::Debug, r: Rect, add: impl FnOnce(&mut Self, &mut Ui)) {
    let ctx = self.ctx.clone();
    self.area(id, r.min, Order::Foreground).show(&ctx, |ui| {
      crate::compose::gpu::apart(ui, true, |ui| {
        ui.set_min_size(r.size());
        draw::stand_on(ui, draw::pop());
        add(self, ui);
      })
    });
  }

  /// Whether the pointer was pressed this pass beside all of `rects`: what is open there goes.
  pub(super) fn pressed_beside(&self, rects: &[Rect]) -> bool {
    self.ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.press_origin()).flatten()).is_some_and(|q| !rects.iter().any(|r| r.contains(q)))
  }

  /// How many rows the wheel has turned a list in `r` on by: three a notch.
  pub(super) fn turned(&self, r: Rect) -> isize {
    self.ctx.input(|i| {
      if !i.pointer.latest_pos().is_some_and(|q| r.contains(q)) {
        return 0;
      }
      let notches: f32 = i
        .events
        .iter()
        .filter_map(|e| match e {
          egui::Event::MouseWheel { delta, unit: egui::MouseWheelUnit::Point, .. } => Some(delta.y / 40.0),
          egui::Event::MouseWheel { delta, .. } => Some(delta.y),
          _ => None,
        })
        .sum();
      -(notches * 3.0).round() as isize
    })
  }

  /// Whether what `id` stands for is another than when this was asked last: the keys went somewhere, and that is brought into view.
  pub(super) fn moved_to<T: PartialEq + Clone + Send + Sync + std::any::Any>(&self, id: &'static str, now: T) -> bool {
    let id = Id::unique(id);
    self.ctx.data_mut(|d| {
      let moved = d.get_temp::<T>(id).as_ref() != Some(&now);
      d.insert_temp(id, now);
      moved
    })
  }

  /// A tip of the dial's, hung from the pointer clear of the dial's figure about `c`: above the pointer over the dial's upper half, under it over
  /// the lower (`probe.dial-hover`).
  pub(super) fn dial_tip(&mut self, resp: &egui::Response, label: &str, body: Option<&str>, c: Pos2) {
    let Some(at) = self.ctx.pointer_hover_pos() else { return };
    let hangs = if at.y < c.y { Hangs::Over(at + vec2(12.0, -8.0)) } else { Hangs::At(at + vec2(12.0, 16.0)) };
    self.tells(resp, &Tip::new(label).body(body), Some(hangs));
  }

  /// The panels that are closed while the console, which has a lamp for each, is closed too: a cell each of an island of the honeycomb, in the
  /// lower left corner. A press opens the panel where it was. Whether they are drawn.
  pub(super) fn lamps(&mut self) -> bool {
    let s = self.scene;
    let Some(row) = s.layout.lamps() else { return false };
    let ctx = self.ctx.clone();
    self.area("lamps", row.min, Order::Middle).show(&ctx, |ui| {
      ui.set_min_size(row.size());
      draw::stand_on(ui, Ink::bg());
      let names: Vec<String> = s.closed.iter().map(|id| format!("Open the {}", id.name().to_lowercase())).collect();
      let of: Vec<(&str, &str)> = s.closed.iter().zip(&names).map(|(id, n)| (n.as_str(), id.icon())).collect();
      for ((resp, id), name) in (Shelf { of: &of }).at(ui, self.icons, row.min).iter().zip(&s.closed).zip(&names) {
        self.given(resp, name, Command::Panel(PanelCmd::Open(*id)));
        self.tells(resp, &Tip::new(name), None);
      }
    });
    true
  }

  /// What has to be answered (`edit.unsaved`), let down from the strip in the window's middle: what is asked, what comes of it, and its answers, a key
  /// each. The universe goes on under it.
  pub(super) fn question(&mut self) {
    let s = self.scene;
    let Some(q) = &s.question else { return };
    let ask = Ask { icon: q.icon, title: &q.title, bold: &q.bold, words: &q.words, warn: false, more: 0.0, then: &[] };
    let window = self.window();
    let w = QUESTION.min(window.width() - 16.0);
    let top = if s.clean { 0.0 } else { STRIP };
    let r = Rect::from_min_size(pos2(((window.width() - w) / 2.0).floor(), top + HUNG), vec2(w, ask.high(&self.ctx.debug_painter(), w)));
    self.over("question", r, |b, ui| {
      let pen = Pen::on(ui.painter().clone(), Ink::bg());
      for x in [r.min.x + 30.0, r.max.x - 31.0] {
        pen.v(x, top, r.min.y, pen.mix(Ink::chrome2(), 0.7));
      }
      let parts = ask.show(ui, b.icons, r);
      let mut x = parts.answers.min.x;
      for (i, a) in q.answers.iter().enumerate() {
        let kind = if a.main { Kind::Main } else if a.quiet { Kind::Quiet } else { Kind::Plain };
        let resp = Button::new(a.label, a.label).key(Some(a.key)).kind(kind).at(ui, b.icons, pos2(x, parts.answers.min.y));
        x = resp.rect.max.x + 8.0;
        b.given(&resp, a.label, Command::Answer(i));
      }
    });
  }

  /// The message row (`.k-toast`), let down from the strip while there is something to say (and nothing asked, which has its place).
  pub(super) fn message(&mut self) {
    let s = self.scene;
    let Some(m) = s.message.as_ref().filter(|_| s.question.is_none()) else { return };
    let r = s.layout.message;
    let toast = Toast {
      said: match m.said {
        Said::Word => controls::Said::Word,
        Said::Work => controls::Said::Work,
        Said::Refused => controls::Said::Refused,
      },
      tag: &m.tag,
      icon: m.icon,
      bold: &m.bold,
      words: &m.words,
      then: &m.then,
      key: m.key,
      done: m.done,
    };
    let p = self.ctx.debug_painter();
    let r = Rect::from_min_size(r.min, vec2(r.width(), toast.high(&p, r.width())));
    self.over("message", r, |b, ui| {
      if let (_, Some(at)) = toast.show(ui, b.icons, r, r.min.y - STRIP, &m.text) {
        b.slot_at(ui, at, Slot::Working, FaceId::Cap, Ink::hot(), Align::Min);
      }
    });
  }

  /// The letters that name every control in view, on top of everything (`keys.hints`).
  pub(super) fn hints(&mut self) {
    let Some(typed) = &self.scene.hints else { return };
    let labels = hint_labels(self.out.controls.len());
    let p = self.ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::unique("hints")));
    let window = self.window();
    let near = controls::crowded(&self.out.controls.iter().map(|c| c.rect).collect::<Vec<_>>());
    for ((c, l), within) in self.out.controls.iter().zip(labels).zip(near) {
      if l.starts_with(typed.as_str()) {
        controls::hint(&p, c.rect, &l, typed.len(), window, within);
      }
    }
  }
}
