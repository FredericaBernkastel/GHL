//! What a panel waits for with no telling when it comes: the library's folders, a rule read, its circuit laid out. Where it will stand there is a
//! spinner till then (`.k-spin`), which the renderer turns.

use super::{rules_window::Proof, App, PanelId};

/// Something waited for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Await {
  /// the library's folders, in the drawer of patterns
  Patterns,
  /// the library's rules, in the Rules window's list
  Rules,
  /// of the rule chosen there: its text, its circuit laid out, and the proof of that
  Text,
  Circuit,
  Proof,
}

impl App {
  /// What is waited for in a panel that shows it, in the window or in one of its own.
  fn awaited(&self) -> Vec<Await> {
    let seen = |id: PanelId| self.layout.there().iter().find(|b| b.id == id && b.seen());
    let mut v = Vec::new();
    if seen(PanelId::Drawer).is_some() && !self.library_ready() {
      v.push(Await::Patterns);
    }
    if let (Some(b), Some((ready, page))) = (seen(PanelId::Rules), self.rules_read()) {
      // (a rule's page stands beside the list from the window's second step on, and its circuit is drawn where that has room for it)
      let (beside, net, room) = (b.step >= 1, page.circuit().is_some(), self.rules_room().1 .0 > 0);
      let of = [
        (Await::Rules, !ready),
        (Await::Text, beside && page.at.is_some() && page.written.is_none() && page.failed.is_none()),
        (Await::Circuit, beside && net && room && (page.laid.is_none() || page.picture.is_none())),
        (Await::Proof, beside && net && matches!(page.proof, None | Some(Proof::Running))),
      ];
      v.extend(of.iter().filter(|a| a.1).map(|a| a.0));
    }
    v
  }

  /// Since when each of them is, brought up to now.
  pub(super) fn note_awaits(&mut self) {
    let now = self.awaited();
    self.awaits.retain(|w| now.contains(&w.0));
    for a in now {
      if !self.awaits.iter().any(|w| w.0 == a) {
        self.awaits.push((a, self.now));
      }
    }
  }
}
