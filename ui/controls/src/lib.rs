//! The controls of GHL's interface, as its kit draws them (ui/kit/index.html, Controls and Controls, the rest; ui/kit/kit.css): the pieces a
//! person sets a value with, the lists that come up, the tables and the records, the windows and the words that come and go. They speak the
//! language of the program's own instruments: what is on is a closed contact, a list hangs on a bus, a scale has ticks and a needle, a state
//! is a cell of the honeycomb, the thing in hand is marked as a target is.
//!
//! What is one rule for all of them:
//!
//! - **A control has a name.** It is the first thing each is made with, for a reader of the screen and for the letters that name controls.
//! - **A control is given its state and hands back what was done to it.** It keeps nothing: the value, the focus and whether a list is open
//!   are the program's, and what comes back is the pointer's [`egui::Response`] with the value asked for, never a value changed in place. The
//!   program has the keys to itself, and turns them into the same values.
//! - **One that cannot be used now says why** ([`Stand::off`]): it stands at four tenths, answers to nothing, and its tip has the reason.
//! - **It is drawn where it is told**, in a rectangle or from a corner, and says how large it is before it is drawn.
//!
//! Started from egui_component 0.4.0 (README.md).

pub mod draw;
pub mod edit;
pub mod icons;
pub mod line;
pub mod theme;
pub mod wire;

mod amount;
mod button;
mod colour;
mod comb;
mod field;
mod keyboard;
mod keycap;
mod list;
mod mini;
mod over;
mod page;
mod press;
mod rate;
mod scroll;
mod table;
mod toggle;
mod tree;

pub use amount::*;
pub use button::*;
pub use colour::*;
pub use comb::*;
pub use draw::{Cut, Pen, Tap};
pub use edit::{Edit, Go};
pub use field::*;
pub use keyboard::*;
pub use keycap::*;
pub use list::*;
pub use mini::*;
pub use over::*;
pub use page::*;
pub use press::*;
pub use rate::*;
pub use scroll::*;
pub use table::*;
pub use toggle::*;
pub use tree::*;

use egui::{Id, Rect, Response, Sense, Ui};

/// What the pointer is seen to do with a control: what it does, or, for a picture of the control's states, what it is said to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Seen {
  #[default]
  Live,
  Over,
  Down,
}

/// How a control stands beside its value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stand<'a> {
  /// it has the keyboard's focus
  pub focus: bool,
  /// its value is not the one the program ships
  pub changed: bool,
  /// why it cannot be used now, where it cannot
  pub off: Option<&'a str>,
  pub seen: Seen,
}

impl<'a> Stand<'a> {
  pub fn focus(mut self, is: bool) -> Self {
    self.focus = is;
    self
  }
  pub fn changed(mut self, is: bool) -> Self {
    self.changed = is;
    self
  }
  pub fn off(mut self, why: Option<&'a str>) -> Self {
    self.off = why;
    self
  }
  pub fn seen(mut self, seen: Seen) -> Self {
    self.seen = seen;
    self
  }
}

/// What the pointer does with a control now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Under {
  Rest,
  Over,
  Down,
}

/// The pointer's part in a control: `r` as its place, and what the pointer does with it. One that cannot be used is only hovered.
pub(crate) fn touch(ui: &Ui, r: Rect, id: Id, sense: Sense, stand: &Stand) -> (Response, Under) {
  let resp = ui.interact(r, id, if stand.off.is_some() { Sense::hover() } else { sense });
  let under = match stand.seen {
    _ if stand.off.is_some() => Under::Rest,
    Seen::Over => Under::Over,
    Seen::Down => Under::Down,
    Seen::Live if resp.is_pointer_button_down_on() => Under::Down,
    Seen::Live if resp.hovered() => Under::Over,
    Seen::Live => Under::Rest,
  };
  (resp, under)
}

/// The pen a control is drawn with: at four tenths where it cannot be used now.
pub(crate) fn pen(ui: &Ui, stand: &Stand) -> Pen {
  let p = Pen::of(ui);
  if stand.off.is_some() {
    p.faded(0.4)
  } else {
    p
  }
}

/// The place of a control by its name, in the part of the window it is drawn in.
pub(crate) fn id_of(ui: &Ui, name: &str) -> Id {
  ui.scope_id().with(name)
}

/// Its name for a reader of the screen, and what it is.
pub(crate) fn named(resp: &Response, role: egui::Role, stand: &Stand, name: &str) {
  let on = stand.off.is_none();
  resp.widget_info(|| egui::WidgetInfo::labeled(role, on, name));
}

/// The same of a field: what is written in it too.
pub(crate) fn named_with(resp: &Response, role: egui::Role, stand: &Stand, name: &str, holds: &str) {
  let on = stand.off.is_none();
  resp.widget_info(|| {
    let mut w = egui::WidgetInfo::labeled(role, on, name);
    // (one that is not typed into yet may show its own name)
    w.current_text_value = (holds != name).then(|| holds.to_string());
    w
  });
}

/// Words in `r`, for a reader of the screen: what is drawn there and is no control.
pub fn said(ui: &Ui, r: Rect, words: &str) -> Response {
  let resp = ui.interact(r, ui.scope_id().with(("said", words)), Sense::hover());
  resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
  resp
}

/// The focus's hairline inside the edge of `r` (`.k-focus`).
pub(crate) fn focus_ring(pen: &Pen, r: Rect, cut: Cut) {
  pen.edge(r, cut, pen.ink(theme::Ink::accent()));
}

/// And round one whose own marks are where it would be: `clear` of it.
pub(crate) fn focus_round(pen: &Pen, r: Rect, clear: f32) {
  pen.edge(r.expand(clear + 1.0), Cut::NONE, pen.ink(theme::Ink::accent()));
}

/// The kit's sizes and faces as the controls set their words.
pub(crate) mod face {
  use egui::{text::LayoutJob, Color32, FontFamily, FontId};

  use crate::theme;

  /// `600 var(--k-t-cap)`
  pub fn cap() -> FontId {
    theme::kit_cap()
  }
  /// `500 var(--k-t-cap)`
  pub fn cap500() -> FontId {
    theme::kit_font("--k-t-cap")
  }
  /// `500 var(--k-t-body)`
  pub fn body() -> FontId {
    theme::kit_font("--k-t-body")
  }
  /// `600 var(--k-t-body)`
  pub fn body600() -> FontId {
    FontId::new(theme::size("--k-t-body"), theme::semibold())
  }
  /// `500 var(--k-t-label)`
  pub fn label() -> FontId {
    theme::kit_font("--k-t-label")
  }
  /// `600 var(--k-t-label)`
  pub fn label600() -> FontId {
    FontId::new(theme::size("--k-t-label"), theme::semibold())
  }
  /// the numbers' face at `size`
  pub fn num(size: f32) -> FontId {
    FontId::new(size, theme::numbers())
  }
  /// a file's name, code
  pub fn mono() -> FontId {
    FontId::new(11.5, FontFamily::Monospace)
  }
  /// `text` in one face: a name keeps its digits in its own.
  pub fn plain(text: &str, font: FontId, color: Color32) -> LayoutJob {
    LayoutJob::simple_singleline(text.to_string(), font, color)
  }
}
