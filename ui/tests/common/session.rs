//! The session the visuals' drawings play (`ui/mock/vis/data/w.js`: squares.rle at full speed, and
//! the timing of its run lengths), as the session's visuals draw it.

#![allow(dead_code)]

use std::{
  sync::Arc,
  time::{Duration, Instant},
};

use ghl::{Contender, EngineKind, RaceRecord};
use ghl_ui::app::{
  scene::{Circuit, CircuitEngine},
  vis_film::{Film, FilmFrame, Raster},
  vis_lengths::{Copied, Current, LengthsView, Phase, Timing, Who},
  vis_race::{Race, SesData, SesLog, SesPoint},
};

/// The engines of the drawings' pack, by its index (`pack_w`'s `eng`).
pub fn engine_of(i: u64) -> EngineKind {
  match i {
    0 => EngineKind::Host,
    1 | 3 => EngineKind::HostCells,
    2 => EngineKind::GpuSharedTile,
    _ => EngineKind::GpuMemo,
  }
}

/// Every race engine on, `holder` holding the state.
pub fn all_on(holder: EngineKind) -> Circuit {
  Circuit { engines: ghl::RACE_ENGINES.iter().map(|&k| CircuitEngine { kind: k, off: None, member: true }).collect(), held: None, holder }
}

/// Base64 as the drawings' packs write it.
pub fn b64(s: &str) -> Vec<u8> {
  let val = |c: u8| match c {
    b'A'..=b'Z' => c - b'A',
    b'a'..=b'z' => c - b'a' + 26,
    b'0'..=b'9' => c - b'0' + 52,
    b'+' => 62,
    _ => 63,
  };
  let b: Vec<u8> = s.bytes().filter(|c| *c != b'=' && !c.is_ascii_whitespace()).collect();
  let mut out = Vec::with_capacity(b.len() * 3 / 4);
  for ch in b.chunks(4) {
    let v: Vec<u32> = ch.iter().map(|&c| val(c) as u32).collect();
    let n = v.iter().enumerate().fold(0u32, |a, (i, &x)| a | x << (18 - 6 * i));
    for i in 0..ch.len().saturating_sub(1) {
      out.push((n >> (16 - 8 * i)) as u8);
    }
  }
  out
}

/// A pack of the drawings' data (`ui/mock/vis/data/NAME.js`): its data, and its binaries inflated.
pub fn pack(name: &str) -> (serde_json::Value, std::collections::HashMap<String, Vec<u8>>) {
  use std::io::Read;
  let text = std::fs::read_to_string(ghl_ui::files::repo().join(format!("ui/mock/vis/data/{name}.js"))).expect("the drawings' pack");
  let head = format!("V.pack(\"{name}\",");
  let at = text.find(&head).expect("its head") + head.len();
  let mut it = serde_json::Deserializer::from_str(&text[at..]).into_iter::<serde_json::Value>();
  let j = it.next().expect("its data").expect("json");
  let rest = &text[at + it.byte_offset()..];
  let bins: serde_json::Value = serde_json::Deserializer::from_str(rest.trim_start_matches(',')).into_iter().next().expect("its binaries").expect("json");
  let bins = bins
    .as_object()
    .map(|o| {
      o.iter()
        .map(|(k, v)| {
          let mut out = Vec::new();
          flate2::read::ZlibDecoder::new(&b64(v.as_str().unwrap())[..]).read_to_end(&mut out).expect("inflated");
          (k.clone(), out)
        })
        .collect()
    })
    .unwrap_or_default();
  (j, bins)
}

/// The strip the drawings' run kept (pack w's `film`), each raster fitted as the app fits one:
/// blocks of `2^level` cells, each its live cells and the mean of their colours (pack a's palette).
pub fn drawings_film() -> Film {
  let (w, bins) = pack("w");
  let (a, _) = pack("a");
  let lin = |u: f64| {
    let c = u / 255.0;
    if c <= 0.04045 {
      c / 12.92
    } else {
      ((c + 0.055) / 1.055).powf(2.4)
    }
  };
  let pal: Vec<[f64; 3]> = a["palette"]
    .as_array()
    .unwrap()
    .iter()
    .map(|c| {
      let c = c.as_array().unwrap();
      [lin(c[0].as_f64().unwrap()), lin(c[1].as_f64().unwrap()), lin(c[2].as_f64().unwrap())]
    })
    .collect();
  let fr: Vec<i64> = w["frame"].as_array().unwrap().iter().map(|v| v.as_i64().unwrap()).collect();
  let (fw, fh) = (fr[2] as usize, fr[3] as usize);
  let mut level = 0;
  while (fw >> level).max(fh >> level) > ghl_ui::app::vis_film::FILM_SIDE as usize {
    level += 1;
  }
  let (bw, bh) = (fw.div_ceil(1 << level), fh.div_ceil(1 << level));
  let mut frames = Vec::new();
  for f in w["film"].as_array().unwrap() {
    let k = f["k"].as_u64().unwrap() as u32;
    let cells = &bins[&format!("s{k}")];
    let (mut live, mut sum) = (vec![0u32; bw * bh], vec![[0f64; 3]; bw * bh]);
    for y in 0..fh {
      for x in 0..fw {
        let s = cells[y * fw + x] as usize;
        if s != 0 {
          let i = (y >> level) * bw + (x >> level);
          live[i] += 1;
          for c in 0..3 {
            sum[i][c] += pal[s][c];
          }
        }
      }
    }
    let mean =
      live.iter().zip(&sum).map(|(&n, s)| if n == 0 { 0 } else { ghl::blocks::rgb9e5([(s[0] / n as f64) as f32, (s[1] / n as f64) as f32, (s[2] / n as f64) as f32]) }).collect();
    let raster = Arc::new(Raster { rect: ghl::Rect::new(fr[0], fr[1], (bw << level) as u64, (bh << level) as u64), level, w: bw, h: bh, live, mean, given: Vec::new() });
    let engine = match f["holder"].as_str().unwrap() {
      "recursion" => EngineKind::Host,
      "cells" => EngineKind::HostCells,
      _ => EngineKind::GpuSharedTile,
    };
    let seconds = f["seconds"].as_f64().unwrap();
    frames.push(FilmFrame {
      k,
      generation: f["generation"].as_u64().unwrap(),
      at: seconds,
      seconds,
      stride: (f["stride"].as_u64().unwrap(), f["stride_seconds"].as_f64().unwrap()),
      engine,
      population: f["population"].as_u64().unwrap(),
      raster,
    });
  }
  Film { frames }
}

/// The session the drawings play, as it stood at its second `t`: its status twenty times a second,
/// and its races where its count of them changed (`racesOf`), each with the engines of its first
/// run length as contenders (how far each had come when the first finished, as the drawing's bars
/// have them) and the longest hold as its copy.
pub fn drawings_session(t: f64) -> SesData {
  let text = std::fs::read_to_string(ghl_ui::files::repo().join("ui/mock/vis/data/w.js")).expect("the drawings' pack w");
  let at = text.find("V.pack(\"w\",").expect("pack w") + "V.pack(\"w\",".len();
  let j: serde_json::Value = serde_json::Deserializer::from_str(&text[at..]).into_iter().next().expect("its data").expect("json");
  let s = &j["session"];
  let rows: Vec<Vec<f64>> = s["rows"].as_array().unwrap().iter().map(|r| r.as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect()).collect();
  let l0 = &j["lengths"][0];
  let gens = l0["generations"].as_f64().unwrap();
  let times =
    [(EngineKind::GpuSharedTile, l0["gpu"].as_f64().unwrap()), (EngineKind::Host, l0["recursion"].as_f64().unwrap()), (EngineKind::HostCells, l0["cells"].as_f64().unwrap())];
  let best = times.iter().map(|t| t.1).fold(f64::INFINITY, f64::min);
  let copy = Duration::from_secs_f64(s["longest_hold_ms"].as_f64().unwrap() / 1e3);
  let mut log = SesLog { began: 0.0, gpu_ready: Some(s["gpu_ready"].as_f64().unwrap()), ..Default::default() };
  let mut prev: Option<&Vec<f64>> = None;
  for r in rows.iter().filter(|r| r[0] <= t + 1e-9) {
    log.points.push_back(SesPoint {
      at: r[0],
      generation: r[1] as u64,
      holder: engine_of(r[3] as u64),
      rate: r[2],
      stride: (r[4] as u64, r[5]),
      frame_rate: r[8],
      held: r[6] as u64,
      changed: r[7] as u64,
    });
    if let Some(p) = prev {
      if r[6] != p[6] {
        let rec = RaceRecord {
          seq: r[6] as u64,
          at: Instant::now(),
          duel: true,
          from: r[1] as u64,
          king: engine_of(p[3] as u64),
          contenders: times.iter().map(|&(e, s)| Contender { engine: e, generations: (gens * best / s).round() as u64, ran: Duration::from_secs_f64(best) }).collect(),
          copy,
          winner: Some(engine_of(r[3] as u64)),
          held: true,
          why: String::new(),
        };
        log.last_seq = rec.seq;
        log.races.push_back(Arc::new(Race { at: r[0], rec }));
      }
    }
    prev = Some(r);
  }
  let holder = log.points.back().expect("a point").holder;
  let mut film = drawings_film();
  film.frames.retain(|f| f.seconds <= t);
  SesData {
    now: t,
    log: Arc::new(log),
    film: Arc::new(film),
    lengths: Some(Arc::new(drawings_lengths(t))),
    circuit: all_on(holder),
    gpu: ghl::live::GpuState::Ready { seconds: 0.31 },
    not_held: 0,
  }
}

/// The timing of squares.rle's run lengths the drawings play (pack w's `lengths`), as it stood at
/// its second `t`: the timings taken in the order they are taken, each as long as the pack has it,
/// and the one being taken (`plan` and `state` in Run lengths' drawing).
pub fn drawings_lengths(t: f64) -> LengthsView {
  let (w, _) = pack("w");
  let mut plan = Vec::new();
  let mut at = 0.0;
  let mut lengths = Vec::new();
  for l in w["lengths"].as_array().unwrap() {
    let k = l["generations"].as_f64().unwrap().log2().round() as u32;
    lengths.push(k);
    for who in Who::ALL {
      let key = match who {
        Who::Recursion => "recursion",
        Who::Cells => "cells",
        Who::Gpu => "gpu",
        Who::Race => "race",
      };
      let s = l[key].as_f64().unwrap();
      plan.push((k, who, at, s));
      at += s;
    }
  }
  let total = at;
  let done: Vec<Timing> = plan.iter().filter(|p| p.2 + p.3 <= t).map(|&(k, who, _, s)| Timing { k, who, took: Ok(s), population: 0 }).collect();
  let current = plan.get(done.len()).map(|&(k, who, t0, _)| Current { k, who, seconds: t - t0, generations: 0 });
  let spent = t.min(total);
  LengthsView {
    lengths,
    done,
    current,
    copy: Some(Copied { name: "squares.rle".into(), generation: 0, population: 0, among: vec![EngineKind::Host, EngineKind::HostCells, EngineKind::GpuSharedTile] }),
    phase: if current.is_some() { Phase::Timing } else { Phase::Done },
    spent,
    left: Some(total - spent),
    why: None,
    limit: 300.0,
  }
}
