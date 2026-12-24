//! What phase 4 ends with (ui/spec.html, Phases): every visual of the catalogue opens on the counter and on a soup of
//! Life. That a value each draws is the engine's own is held visual by visual, in the suites of the rule's, the memo's,
//! the engines' and the results' visuals.

use crate::common;

use std::time::Duration;

use common::{e2e::*, vis::*, *};
use egui::vec2;
use ghl::EngineKind;
use ghl_ui::{
  app::{overlays::Ov, App, AppConfig, Command, PanelCmd},
  board::PanelId,
  compose::vis,
  vis::VisId,
};

/// The engine whose doing a visual shows, where it is one's.
fn engine_of(v: VisId) -> Option<EngineKind> {
  use VisId::*;
  match v {
    Quadtree | Computed | MemoEntry | MemoTable | Learning | Waves | Floor => Some(EngineKind::Host),
    Selection | Strips | Tiles => Some(EngineKind::HostCells),
    Epoch | LightCone | Lanes | GpuCost => Some(EngineKind::GpuSharedTile),
    _ => None,
  }
}

/// spec: vis.open
/// spec: vis.rules
#[test]
fn every_visual_of_the_catalogue_opens_on_the_counter_and_on_a_soup_of_life() {
  let size = vec2(1920.0, 1080.0);
  for what in ["the counter", "a soup of Life"] {
    let (rs, mut hooks) = gpu_render_state();
    hooks.today = Some(std::sync::Arc::new(|| "2026-12-23".to_string()));
    let mut a = App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size, engines: ghl::Config::default(), settings: apart(size), hooks, ..Default::default() });
    if what == "a soup of Life" {
      a.apply(Command::value("file.soup", "256 B3/S23 7"));
      assert_eq!(a.doc.rule.name(), "B3/S23");
    }
    wait(&mut a, Duration::from_secs(120), |a, _| matches!(a.session.status().gpu, ghl::live::GpuState::Ready { .. } | ghl::live::GpuState::Failed(_)))
      .expect("the GPU's kernels made, or refused");
    let gpu = matches!(a.session.status().gpu, ghl::live::GpuState::Ready { .. });
    a.apply(Command::value("run.step-n", "512"));
    wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 512).expect("stepped");
    // (a cell that lives, for the visuals about the cursor's)
    a.cursor = a.session.with(|u| {
      let r = u.bounding_box().expect("something lives");
      let mut out = vec![0u8; (r.w * r.h) as usize];
      u.read_region(r, &mut out);
      let i = out.iter().enumerate().filter(|(_, &c)| c != 0).map(|(i, _)| i).nth(out.iter().filter(|&&c| c != 0).count() / 2)?;
      Some((r.x + (i as u64 % r.w) as i64, r.y + (i as u64 / r.w) as i64))
    });
    let (mut h, _rs) = harness_on(a, rs);
    h.run_steps(2);
    let mut seen = Vec::new();
    for i in ghl_ui::vis::ALL.iter() {
      let v = i.id;
      let a = &mut h.state_mut().app;
      // (the machine's is not drawn: where its counters come from is not decided)
      if v == VisId::Machine {
        assert!(a.vis_disabled(v).is_some());
        continue;
      }
      let e = engine_of(v);
      if !gpu && e == Some(EngineKind::GpuSharedTile) {
        eprintln!("no GPU's engines here: {} is passed over", v.name());
        continue;
      }
      // the events evaluate rules without a gate network, which neither of these is: its lamp says so
      if v == VisId::Events {
        let why = a.vis_disabled(v).expect("why");
        assert!(why.contains("gate network"), "{what}: {why}");
        continue;
      }
      assert_eq!(a.vis_disabled(v), None, "{what}: {}", v.name());
      a.session.hold(e);
      let g = a.session.status().generation + 64;
      a.apply(Command::value("run.step-n", "64"));
      wait(a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == g).unwrap_or_else(|| panic!("{what}: stepped for {}", v.name()));
      // by its name, as a person opens it
      a.apply(Command::value("vis.find", v.info().item));
      let text;
      if v.over_cells() {
        let (ov, layer) = match v {
          VisId::Quadtree => (Ov::Nodes, "nodes"),
          VisId::Computed => (Ov::Outcomes, "outcomes"),
          VisId::Epoch => (Ov::Epoch, "epoch"),
          _ => (Ov::Cone, "epoch"),
        };
        assert!(a.overlays.on(ov), "{what}: {} is on", v.name());
        let f = wait(a, Duration::from_secs(20), |_, f| f.generation == g && f.layers.iter().any(|l| l.name.contains(layer) && !l.marks.is_empty())).unwrap_or_else(|| {
          panic!("{what}: {}'s marks over the cells: {:?}", v.name(), a.session.frame().layers.iter().map(|l| (l.name.clone(), l.marks.len())).collect::<Vec<_>>())
        });
        text = format!("{} marks", f.layers.iter().filter(|l| l.name.contains(layer)).map(|l| l.marks.len()).sum::<usize>());
        a.apply(Command::Overlay(ov));
      } else {
        a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max")));
        wait(a, Duration::from_secs(30), |a, _| drawn(a, v).is_some_and(|d| d.got.is_some())).unwrap_or_else(|| panic!("{what}: {}'s data", v.name()));
        run_for(a, 0.6);
        h.run_steps(2);
        let d = drawn(&h.state().app, v).expect("drawn");
        // it has marks that read a number, the engine's or the paper's
        let marks = with_pen(&mut h, |pen| {
          pen.ask_beside(4096);
          vis::draw_body(pen, &d);
          pen.answers()
        });
        let numbers = marks.iter().filter(|m| m.reading.value.chars().any(|c| c.is_ascii_digit())).count();
        text = format!("{numbers} of {} marks read a number", marks.len());
        // (nothing was timed yet; and Life has no table of transitions: each says so in its marks' place)
        let empty = h.state().app.empty_of(v).map(|e| e.why.head().to_string());
        let says_why = v == VisId::RunLengths || (v == VisId::Transitions && what == "a soup of Life");
        assert_eq!(empty.is_some(), says_why, "{what}: {} says {empty:?}", v.name());
        assert!(numbers > 0 || says_why, "{what}: {} draws nothing that reads a number", v.name());
        h.state_mut().app.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "close")));
      }
      seen.push(format!("{}: {text}", v.name()));
    }
    println!("{what}: {} visuals\n  {}", seen.len(), seen.join("\n  "));
    assert!(seen.len() >= if gpu { 34 } else { 30 }, "{what}: {}", seen.len());
  }
}
