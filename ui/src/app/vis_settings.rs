//! A visual's section of the settings (ui/spec.html, Making it one's own; `vis.settings`), made from
//! what it declares (`vis_set`): what it shows, its scales, its labels, the colours that carry no
//! meaning, how often its data are fetched, and its step of detail. A change is in the drawing with the
//! next frame, on every board that has the visual, and each setting is put back alone.

use super::pages::{Field, Setting, Value};
use super::vis_lengths::{LIMITS, LIMIT_SHIPPED};
use super::*;
use crate::{
  vis::VisId,
  vis_set::{self, Decl, Group, Kind},
};

/// A row of a visual's section.
#[derive(Clone, Copy)]
enum Row {
  Of(&'static Decl),
  /// how long Run lengths may take, all of it; and what it times
  Limit,
  Times,
}

/// The rows of a visual's section, its groups in their order.
fn rows(v: VisId) -> Vec<Row> {
  let mut r: Vec<Row> = vis_set::of(v).into_iter().map(Row::Of).collect();
  if v == VisId::RunLengths {
    let at = r.iter().position(|r| matches!(r, Row::Of(d) if d.group > Group::Rate)).unwrap_or(r.len());
    r.splice(at..at, [Row::Limit, Row::Times]);
  }
  r
}

fn limit_words(minutes: u32) -> String {
  if minutes == 1 {
    "1 minute".to_string()
  } else {
    format!("{minutes} minutes")
  }
}

impl App {
  /// A visual's section, as its settings are now.
  pub(super) fn vis_page(&self, v: VisId, st: &crate::settings::Settings) -> Vec<Setting> {
    let own = st.vis.own(v);
    rows(v)
      .into_iter()
      .map(|r| match r {
        Row::Of(d) => {
          let now = own.get(d);
          let field = match d.kind {
            Kind::Switch => Field::Switch(now == 1),
            Kind::Choice(o) => Field::Choice { index: now as usize, options: o.iter().map(|w| w.to_string()).collect() },
            Kind::Number { min, max, unit } => Field::Number { value: now as f32, min: min as f32, max: max as f32, step: 1.0, unit },
          };
          Setting::new(d.name, d.about, field).in_group(d.group.name()).changed_from((now != d.shipped).then(|| d.words(d.shipped)))
        }
        Row::Limit => {
          let m = st.vis.lengths_minutes;
          Setting::new(
            "Stop the timing after",
            "All of it, every engine and the race at every run length; what was timed by then is kept. Started again [vis.time], it times the universe as it then is.",
            Field::Choice { index: LIMITS.iter().position(|&l| l == m).unwrap_or(0), options: LIMITS.iter().map(|&l| limit_words(l)).collect() },
          )
          .in_group(Group::Rate.name())
          .changed_from((m != LIMIT_SHIPPED).then(|| limit_words(LIMIT_SHIPPED)))
        }
        Row::Times => {
          Setting::new("What it times", "each engine alone and the race, on a copy of the universe as the timing began; the universe on screen runs on beside it.", Field::Note)
            .in_group(Group::Rate.name())
        }
      })
      .collect()
  }

  pub(super) fn set_vis_page(&mut self, v: VisId, i: usize, value: Value) {
    match (rows(v).get(i), value) {
      (Some(Row::Of(d)), value) => {
        let to = match value {
          Value::Bool(b) => b as i32,
          Value::Index(k) => k as i32,
          Value::Num(n) => n.round() as i32,
          Value::Shipped => d.shipped,
          _ => return,
        };
        self.settings.vis.set(v, d, to);
        // (the step a panel draws is the layout's)
        if **d == vis_set::DETAIL {
          self.relayout();
        }
      }
      (Some(Row::Limit), Value::Index(k)) => self.set_lengths_minutes(LIMITS[k.min(LIMITS.len() - 1)]),
      (Some(Row::Limit), Value::Shipped) => self.set_lengths_minutes(LIMIT_SHIPPED),
      _ => {}
    }
  }

  pub(super) fn set_lengths_minutes(&mut self, m: u32) {
    self.settings.vis.lengths_minutes = m;
    if let Some(t) = &self.visuals.lengths {
      t.set_limit(std::time::Duration::from_secs(60 * u64::from(m)));
    }
  }
}
