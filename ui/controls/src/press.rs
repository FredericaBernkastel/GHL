//! What a person works with the pointer that is none of this crate's controls: the window's own parts, and the instruments drawn in it.

use egui::{Id, Rect, Response, Role, Sense, Ui, WidgetInfo};

/// A part of a window that is pressed or dragged and is no control. These are all there are: a program that uses this crate asks egui for no press
/// itself (`ui/tests/lint.rs`), so that whatever a person can press in it is a control of the kit's, or one of these, each drawn as [`Self::drawn`]
/// says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Instrument {
  /// The universe's cells: dragged along, and pressed to put the cursor there.
  Cells,
  /// A visual's picture, whose marks are read and picked.
  Marks,
  /// What a panel is moved by: its head, or all of it where it has none.
  Head,
  /// The same of a panel that has the whole window, and is not moved.
  FixedHead,
  /// An edge or a corner a panel is sized by.
  Edge,
  /// The strip over the window, which is moved by it.
  Strip,
  /// A window's page where there is nothing on it: a press there takes what is being typed, and gives the window the keys.
  Page,
  /// A lamp of the console: what it stands for is shown, or put away.
  Lamp,
  /// The dial's scale: a press asks for the speed there.
  Scale,
  /// A breaker of the dial's circuit, a switch, a source, or an engine by its pictogram.
  Breaker,
}

impl Instrument {
  pub const ALL: [Instrument; 10] = [
    Instrument::Cells,
    Instrument::Marks,
    Instrument::Head,
    Instrument::FixedHead,
    Instrument::Edge,
    Instrument::Strip,
    Instrument::Page,
    Instrument::Lamp,
    Instrument::Scale,
    Instrument::Breaker,
  ];

  /// The item of the specification it answers, whose drawing it is (`ui/spec.html`).
  pub const fn drawn(self) -> &'static str {
    match self {
      Instrument::Cells => "view.cells",
      Instrument::Marks => "vis.hover",
      Instrument::Head | Instrument::FixedHead => "frame.panel-move",
      Instrument::Edge => "frame.panel-resize",
      Instrument::Strip => "frame.toolbar",
      Instrument::Page => "own.window",
      Instrument::Lamp => "vis.lamps",
      Instrument::Scale => "probe.dial-set",
      Instrument::Breaker => "probe.circuit",
    }
  }

  fn sense(self) -> Sense {
    match self {
      Instrument::Cells | Instrument::Head | Instrument::Strip | Instrument::Scale => Sense::click_and_drag(),
      Instrument::Edge => Sense::drag(),
      Instrument::Marks | Instrument::FixedHead | Instrument::Page | Instrument::Lamp | Instrument::Breaker => Sense::click(),
    }
  }

  /// What it is to a reader of the screen; none for one whose place has a node of its own.
  fn role(self) -> Option<Role> {
    Some(match self {
      Instrument::Cells => Role::Canvas,
      Instrument::Head | Instrument::FixedHead => Role::TitleBar,
      Instrument::Edge => Role::Splitter,
      Instrument::Scale => Role::Slider,
      Instrument::Lamp | Instrument::Breaker => Role::Button,
      Instrument::Marks | Instrument::Strip | Instrument::Page => return None,
    })
  }

  /// It at `r`, by `name` for a reader of the screen, where it is not named by what it is given to.
  pub fn at(self, ui: &Ui, r: Rect, id: Id, name: &str) -> Response {
    let resp = ui.interact(r, id, self.sense());
    if let Some(role) = self.role().filter(|_| !name.is_empty()) {
      let movable = self != Instrument::FixedHead;
      resp.widget_info(|| WidgetInfo::labeled(role, movable, name));
    }
    resp
  }
}
