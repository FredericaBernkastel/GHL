//! The paper's logs as the program ships them (`data/results.json`), held to the logs themselves, read
//! here by other code than the script that wrote the bundle (ui/spec.html, `data-bundle`).

use std::collections::BTreeMap;

use ghl_ui::{
  files,
  results::{packed, paper_runs, results, suite_patterns, universes, unpacked, Boxed, Case, Filmed, First, Pictured, RaceRow, Run, StripRun, With, PICTURE},
};

/// A log of the repository, by its path there.
fn log(path: &str) -> String {
  std::fs::read_to_string(files::repo().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A table of tabs: a row a map from its column's name.
fn tsv(path: &str) -> Vec<BTreeMap<String, String>> {
  let text = log(path);
  let mut lines = text.lines().filter(|l| !l.is_empty());
  let head: Vec<String> = lines.next().expect("a head").split('\t').map(String::from).collect();
  lines.map(|l| head.iter().cloned().zip(l.split('\t').map(|c| c.trim_matches('"').to_string())).collect()).collect()
}

/// Whether two numbers are one, but for the last digit of a decimal read back (the bundle's reader
/// rounds it to one of two neighbours).
fn same_number(a: Option<f64>, b: Option<f64>) -> bool {
  match (a, b) {
    (Some(a), Some(b)) => (a - b).abs() <= 1e-14 * b.abs(),
    (a, b) => a.is_none() && b.is_none(),
  }
}

/// Whether a log's name of a pattern is that of a case: the same file, whichever folder the log was
/// written with; or, of a copy the repository no longer keeps, the file `moved.tsv` names in its place.
fn named(case: &Case, name: &str) -> bool {
  static MOVED: std::sync::OnceLock<BTreeMap<String, String>> = std::sync::OnceLock::new();
  let moved = MOVED.get_or_init(|| {
    let rows = log("research/patterns/moved.tsv");
    let rows = rows.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t'));
    rows.map(|(old, new)| (old.trim_start_matches("research/patterns/").to_string(), new.to_string())).collect()
  });
  let name = name.replace('\\', "/");
  let name = moved.get(&name).unwrap_or(&name);
  let file = |s: &str| s.trim_end_matches(".gz").rsplit('/').next().unwrap_or(s).to_string();
  file(name) == file(&case.name)
}

fn engine(raw: &str) -> &str {
  raw.trim().trim_end_matches("(no state)").trim()
}

/// A run of the bundle's against a row's columns.
fn same_run(run: Option<Run>, time: &str, raw: &str, state: &str, finished: bool, what: &str) {
  let Some(Run(t, first, compared)) = run else {
    assert!(time.is_empty() || !finished, "{what}: left out, though both programs finished: {time}");
    return;
  };
  assert!(same_number(Some(t), time.parse().ok()), "{what}: {t} s for \"{time}\"");
  let engines: &[First] = match engine(raw) {
    "Host" => &[First::Recursion],
    "HostCells" => &[First::Tiles, First::Events],
    "GpuSharedTile" => &[First::Gpu],
    o => panic!("{what}: {o}"),
  };
  assert!(engines.contains(&first), "{what}: {raw} is not {first:?}");
  assert_eq!(compared, !raw.contains("(no state)"), "{what}: whether its state was compared");
  assert!(state == "same" || state == "?", "{what}: {state}");
}

/// The cases of the bundle against the rows of their log, in the log's order.
fn held(cases: &[Case], path: &str, dropped: usize) {
  let rows = tsv(path);
  assert_eq!(rows.len(), cases.len() + dropped, "{path}");
  let mut rows = rows.iter();
  for c in cases {
    // (the rows between that the paper leaves out: patterns no public repository holds)
    let r = rows.find(|r| named(c, &r["pattern"]) && r["generations"].parse() == Ok(c.gens) && r["rule"] == c.rule).unwrap_or_else(|| panic!("{}: no row of {path}", c.name));
    let what = format!("{} for {} generations", c.name, c.gens);
    assert!(same_number(c.golly, r["golly_s"].parse().ok()), "{what}: Golly's time, {:?} for \"{}\"", c.golly, r["golly_s"]);
    assert_eq!(c.config, r["golly_config"], "{what}");
    let (states, engines): (Vec<&str>, Vec<&str>) = (r["state"].split(',').collect(), r["engines"].split(" | ").collect());
    for (k, with, col) in [(0, With::Cpu, "ghl_auto_s"), (1, With::Gpu, "ghl_gpu_s")] {
      same_run(c.run(with), &r[col], engines.get(k).copied().unwrap_or(""), states.get(k).copied().unwrap_or(""), c.golly.is_some(), &format!("{what}, {}", with.words()));
    }
    assert!(!r["golly_config"].is_empty() || c.golly.is_none());
  }
}

/// spec: vis.paper
#[test]
fn every_case_of_the_suite_and_of_bench_xl_is_a_row_of_its_log() {
  let r = results();
  held(&r.suite, &r.logs["suite"].path, 0);
  held(&r.xl, &r.logs["xl"].path, 512 - r.xl.len());
  // the boxes: a pattern's by its name in their own log
  let boxes = tsv(&r.logs["boxes"].path);
  for c in &r.xl {
    let n = |r: &BTreeMap<String, String>, k: &str| r[k].parse::<u64>().unwrap();
    let b = c.boxed.unwrap();
    assert!(boxes.iter().any(|r| named(c, &r["pattern"]) && Boxed(n(r, "width"), n(r, "height"), n(r, "population")) == b), "{}: {b:?}", c.name);
  }
}

#[test]
fn what_the_gpu_costs_is_as_its_log_has_it() {
  let r = results();
  let text = log(&r.logs["gpu"].path);
  let l = r.gpu.latency;
  assert!(text.contains(&format!("chained dispatch {} us, pass {} us, submit {} us, dispatch with read-back {} us", l.dispatch, l.pass, l.submit, l.readback)), "{l:?}");
  let mut rule = "";
  let mut seen = 0;
  for line in text.lines() {
    if let Some((name, tile)) = line.split_once(": shared tile (") {
      rule = name;
      let t: Vec<u32> = tile.trim_end_matches(')').split(", ").map(|v| v.parse().unwrap()).collect();
      assert_eq!(r.gpu.series[rule].tile.to_vec(), t);
    } else if let Some((side, rest)) = line.trim().split_once("^2 ") {
      let w: Vec<&str> = rest.split_whitespace().collect();
      let s = &r.gpu.series[rule];
      let list = if w[0] == "plain" { &s.plain } else { &s.tiles };
      let want = (side.parse().unwrap(), w[1].parse().unwrap(), w[3].parse().unwrap());
      assert!(list.contains(&want), "{rule}, {side}, {}: {want:?}", w[0]);
      seen += 1;
    }
  }
  assert_eq!(seen, r.gpu.series.values().map(|s| s.plain.len() + s.tiles.len()).sum::<usize>());
  assert!(seen >= 28, "guard: {seen}");
}

#[test]
fn the_forms_rates_and_the_compilers_numbers_stand_in_their_logs() {
  let r = results();
  let (gpu, cpu) = (log(&r.logs["forms_gpu"].path), log(&r.logs["forms_cpu"].path));
  // (a rate as the harness prints it, to four digits)
  let rate = |v: f64| {
    let e = v.log10().floor() as i32;
    format!("{:.3}e{e}", v / 10f64.powi(e))
  };
  for m in &r.forms.gpu.marks {
    assert!(gpu.contains(&rate(m.3)), "{m:?}: {}", rate(m.3));
  }
  for m in &r.forms.cpu.marks {
    assert!(cpu.contains(&rate(m.3)), "{m:?}: {}", rate(m.3));
  }
  for v in r.forms.gpu.network.iter() {
    assert!(gpu.contains(&rate(*v)), "{v}");
  }
  for v in r.forms.cpu.network.iter().chain(&r.forms.cpu.scalar) {
    assert!(cpu.contains(&rate(*v)), "{v}");
  }
  let text = log(&r.logs["compile"].path);
  for (rule, s) in &r.compile.rules {
    for w in [
      format!("rule {rule}, {} states", s.states),
      format!("{} nodes | {} gates", s.nodes, s.gates),
      format!("{} transitions, {} with symmetries, {} after simplification", s.transitions, s.transitions, s.simplified),
      s.built.iter().map(|(n, v)| format!("{n} {v}")).collect::<Vec<_>>().join(", "),
    ] {
      assert!(text.contains(&w), "{rule}: \"{w}\"");
    }
  }
  let run = log(&r.logs["run"].path);
  for (t, nodes, _) in &r.compile.run.steps {
    assert!(run.lines().any(|l| l.contains(&format!("{t:.1}s]")) && l.contains(&format!("-> {nodes} nodes"))), "{t} s: {nodes}");
  }
  // the batch: a rule a line of its table, the same numbers
  let batch = tsv(&r.logs["batch"].path.replace("summary.json", "summary.tsv"));
  assert_eq!(batch.len(), r.batch.len());
  for (b, row) in r.batch.iter().zip(&batch) {
    let words = |v: Option<u32>| v.map(|v| v.to_string()).unwrap_or_default();
    assert_eq!((b.rule.as_str(), b.states.to_string(), words(b.transitions)), (row["rule"].as_str(), row["states"].clone(), row["transitions"].clone()));
    assert_eq!(words(b.best_gates), row["best_gates"], "{}", b.rule);
  }
}

/// The memo of Fig. 1 (3) held to the words of the figure itself.
#[test]
fn the_memo_is_the_figures() {
  let m = &results().memo;
  let svg = std::fs::read_to_string(files::repo().join(&results().logs["memo"].path)).unwrap();
  // (the figure's text, its tags left out)
  let mut out = String::new();
  let mut tag = false;
  for c in svg.chars() {
    match c {
      '<' => tag = true,
      '>' => {
        tag = false;
        out.push(' ');
      }
      c if !tag => out.push(c),
      _ => {}
    }
  }
  let text = out.split_whitespace().collect::<Vec<_>>().join(" ");
  let n = |v: u64| ghl_ui::app::values::group(v);
  let [found, made, new] = m.asked.iter().fold([0; 3], |t, l| [t[0] + l.1, t[1] + l.2, t[2] + l.3]);
  let k = m.node.key().map(|k| k.to_string()).join(" ");
  for w in [
    format!("asked the memo {} times and found {}", n(found + made + new), n(found)),
    format!("{} windows of 16×16 cells at the floor were new", n(new)),
    format!("{k} {} value", m.node.result),
    format!("Cells become node IDs {}", m.node.ids.map(|k| k.to_string()).join(" ")),
    format!("The first {} of {} slots of the table of 16×16 nodes after {}", n(m.table.first.len() as u64), n(m.table.slots), n(m.generation + m.step)),
    format!("The {} levels hold {} nodes", m.tables.len(), n(m.tables.iter().map(|t| t.3).sum())),
  ] {
    assert!(text.contains(&w), "\"{w}\"");
  }
  // the first slots, a sample of the whole: as full as it is, and its nodes as far from home
  let t = &m.table;
  assert_eq!(t.far.iter().sum::<u64>(), t.nodes);
  let taken = t.first.chars().filter(|&c| c != '.').count() as f64 / t.first.len() as f64;
  assert!((taken - t.nodes as f64 / t.slots as f64).abs() < 0.03, "{taken}");
}

#[test]
fn the_bundle_names_no_place_of_the_machine_it_was_made_on() {
  let text = std::fs::read_to_string(files::repo().join("ui/data/results.json")).unwrap();
  assert!(!text.contains(":/") && !text.contains(":\\") && !text.contains("Users"));
}

/// The suite's universes as they are pictured: every pattern as it is loaded, in at most
/// [`PICTURE`] pixels a side, each pixel the mean of its cells' light, the brightest at its full light.
fn pictured(k: usize) -> (Pictured, Vec<u8>) {
  let c = &results().suite[k];
  let dirs = ghl_ui::patterns::known_folders().1;
  let rule = ghl_ui::patterns::find_rule(&c.rule, None, &dirs).unwrap_or_else(|r| panic!("{}: {}", c.rule, r.sentence())).0;
  let pattern = match c.soup() {
    Some((side, seed)) => ghl::Pattern::Cells(ghl_ui::results::harness_soup(side, seed)),
    None => {
      let p = c.found().unwrap_or_else(|| panic!("{} is not in the library", c.file));
      ghl_ui::patterns::open_under(&p, Some(&ghl_ui::patterns::Under::Named(c.rule.clone())), &dirs, &Default::default()).unwrap_or_else(|r| panic!("{}", r.sentence())).pattern
    }
  };
  let mut u = ghl::Universe::new(rule.clone(), ghl::Config::cpu()).unwrap();
  u.load(&pattern, (0, 0)).unwrap();
  let b = u.bounding_box().expect("something lives");
  let side = PICTURE as usize;
  let palette = ghl_ui::app::colours::Palettes::default().linear(&rule);
  // (a machine with a long tape would be a line: the end of it with more live cells, a third wider than tall)
  let (r, part) = if b.w > 6 * b.h {
    let (w, h) = ((b.h.max(72) * 4).div_ceil(3), b.h.max(72));
    let y = b.y - (h - b.h) as i64 / 2;
    let ends = [b.x, b.x + (b.w - w) as i64].map(|x| ghl_ui::app::vis_film::raster_in(&mut u, ghl::Rect::new(x, y, w, h), (side, side), &palette));
    let live = |r: &ghl_ui::app::vis_film::Raster| r.live.iter().map(|&n| n as u64).sum::<u64>();
    let [a, z] = ends;
    (if live(&z) > live(&a) { z } else { a }, Some((w, h)))
  } else {
    (ghl_ui::app::vis_film::raster_in(&mut u, b, (side, side), &palette), None)
  };
  let area = 4f32.powi(r.level as i32);
  let px: Vec<[f32; 3]> = r.live.iter().zip(&r.mean).map(|(&n, &m)| ghl::blocks::rgb9e5_to_rgb(m).map(|c| if n == 0 { 0.0 } else { c * (n as f32 / area).min(1.0) })).collect();
  // (a sparse universe made smaller is all but black: its light is raised until the brightest hundredth of
  // what lives is at full light)
  let mut light: Vec<f32> = px.iter().map(|c| c.iter().copied().fold(0.0, f32::max)).filter(|&v| v > 0.0).collect();
  light.sort_by(f32::total_cmp);
  let top = light.get(light.len().saturating_sub(1 + light.len() / 100)).copied().unwrap_or(1.0);
  let up = (1.0 / top.max(1e-6)).max(1.0);
  let enc = |c: f32| {
    let c = (c * up).clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0).round() as u8
  };
  let rgba = px.iter().flat_map(|c| [enc(c[0]), enc(c[1]), enc(c[2]), 255]).collect();
  let live = u64::try_from(u.population()).unwrap();
  (Pictured { name: c.name.clone(), file: c.file.clone(), case: k, boxed: Boxed(b.w, b.h, live), part, y: 0, w: r.w as u32, h: r.h as u32, per: 1 << r.level }, rgba)
}

/// Writes `data/universes.png` and `data/universes.json`, to be run where the suite or the way its
/// pictures are made changes: `cargo test --offline --test all -- --ignored the_universes_are_drawn_again`.
#[test]
#[ignore = "writes the pictures shipped with the program"]
fn the_universes_are_drawn_again() {
  let mut of = Vec::new();
  let (mut rgba, mut y) = (Vec::new(), 0);
  for k in suite_patterns() {
    let (mut p, px) = pictured(k);
    p.y = y;
    for row in px.chunks_exact(p.w as usize * 4) {
      rgba.extend_from_slice(row);
      rgba.extend(std::iter::repeat_n(0, (PICTURE - p.w) as usize * 4));
    }
    y += p.h;
    println!("{:<48} {:>4} × {:<4} of {} × {}, {} live", p.name, p.w, p.h, p.boxed.0, p.boxed.1, p.boxed.2);
    of.push(p);
  }
  let to = files::repo().join("ui").join("data");
  let mut out = Vec::new();
  let mut e = png::Encoder::new(&mut out, PICTURE, y);
  e.set_color(png::ColorType::Rgba);
  e.set_depth(png::BitDepth::Eight);
  e.set_compression(png::Compression::High);
  e.write_header().unwrap().write_image_data(&rgba).unwrap();
  let lines: Vec<String> = of.iter().map(|p| format!("  {}", serde_json::to_string(p).unwrap())).collect();
  std::fs::write(to.join("universes.json"), format!("[\n{}\n]\n", lines.join(",\n"))).unwrap();
  println!("{} universes, {y} rows, {} bytes", of.len(), out.len());
  std::fs::write(to.join("universes.png"), out).unwrap();
}

/// spec: visres.universes
#[test]
fn the_universes_shipped_are_those_of_the_suite_as_the_library_draws_them() {
  let all = universes();
  assert_eq!(all.of.iter().map(|p| p.case).collect::<Vec<_>>(), suite_patterns(), "the suite's patterns, each once");
  let soups = all.of.iter().filter(|p| p.file.is_empty()).count();
  assert_eq!((all.of.len() - soups, soups), (31, 7), "as the paper counts them");
  assert_eq!(all.rgba.len(), (all.w * all.of.iter().map(|p| p.h).sum::<u32>() * 4) as usize);
  // (the small ones made again; the others take the library a while)
  for p in all.of.iter().filter(|p| p.boxed.0 * p.boxed.1 < 1 << 20) {
    let (q, px) = pictured(p.case);
    assert_eq!((&q.name, q.boxed, q.part, q.w, q.h), (&p.name, p.boxed, p.part, p.w, p.h));
    let row = all.w as usize * 4;
    let same = (0..p.h as usize).all(|r| all.rgba[(p.y as usize + r) * row..][..p.w as usize * 4] == px[r * p.w as usize * 4..][..p.w as usize * 4]);
    assert!(same, "{}: its picture is not the library's", p.name);
  }
}

// ---- the runs of the paper's figures -------------------------------------------------------------------

/// The generations of the two runs of Fig. 4.
const RUN: u64 = 65_536;

/// A pattern as the paper ran it: `squares.rle`, or the suite's soup of Life of 256 cells a side.
fn paper_pattern(name: &str) -> (ghl::Rule, ghl::Pattern) {
  let c = results().suite.iter().find(|c| c.short() == name || c.name == name).unwrap_or_else(|| panic!("{name} is in the suite"));
  let dirs = ghl_ui::patterns::known_folders().1;
  let rule = ghl_ui::patterns::find_rule(&c.rule, None, &dirs).unwrap_or_else(|r| panic!("{}: {}", c.rule, r.sentence())).0;
  let pattern = match c.soup() {
    Some((side, seed)) => ghl::Pattern::Cells(ghl_ui::results::harness_soup(side, seed)),
    None => ghl_ui::patterns::open_under(&c.found().expect("in the library"), Some(&ghl_ui::patterns::Under::Named(c.rule.clone())), &dirs, &Default::default()).unwrap_or_else(|r| panic!("{}", r.sentence())).pattern,
  };
  (rule, pattern)
}

/// The strips of a run on the CPU's tiles, a generation at a time, as the engine counts them: the engine
/// alone, as the paper ran it (a universe gives back the tiles left empty now and then, and what is held
/// anew is stepped whole).
fn strips_of(name: &str, gens: u64) -> StripRun {
  let (rule, pattern) = paper_pattern(name);
  let ghl::Pattern::Cells(g) = pattern else { panic!("{name}: a grid of cells") };
  let mut t = ghl::cpu::tiles::Tiles::new(&rule).expect("the CPU's tiles");
  for (i, &s) in g.cells.iter().enumerate().filter(|c| *c.1 != 0) {
    let (x, y) = (i % g.w, i / g.w);
    let id = t.tile_at((x >> 6) as i32, (y >> 6) as i32);
    for k in (0..rule.planes() as usize).filter(|k| s >> k & 1 == 1) {
      t.plane_mut(id, k)[y & 63] |= 1u64 << (x & 63);
    }
  }
  t.prepare();
  let of = (1..=gens)
    .map(|g| {
      assert_eq!(t.run(1, g - 1, 1, None), 1);
      let last = t.last_generation();
      let stepped: u32 = last.iter().map(|t| t.1.count_ones()).sum();
      let changed: u32 = last.iter().map(|t| t.2.count_ones()).sum();
      [stepped, changed, last.len() as u32].map(|v| u16::try_from(v).expect("as many as fit"))
    })
    .collect();
  StripRun { name: name.to_string(), rule: rule.name().to_string(), held: t.len() as u32, of }
}

/// The universe of Fig. 6 at its run lengths, each fitted into the film's side.
fn filmed(lengths: &[u64], engines: ghl::Engines) -> Vec<(Filmed, Vec<u8>)> {
  let (rule, pattern) = paper_pattern("squares");
  let palette = ghl_ui::app::colours::Palettes::default().linear(&rule);
  let mut u = ghl::Universe::new(rule, ghl::Config { engines, ..Default::default() }).unwrap();
  u.load(&pattern, (0, 0)).unwrap();
  lengths
    .iter()
    .map(|&g| {
      while u.generation() < g {
        u.step((g - u.generation()).min(1 << 20));
      }
      let r = ghl_ui::app::vis_film::raster_of(&mut u, &palette);
      let px = r.srgb().iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect();
      let c = r.rect;
      (Filmed { generation: g, population: u.population() as u64, cells: (c.x, c.y, c.w, c.h), per: 1 << r.level, y: 0, w: r.w as u32, h: r.h as u32 }, px)
    })
    .collect()
}

fn encoded(w: u32, rgba: &[u8]) -> Vec<u8> {
  let mut out = Vec::new();
  let mut e = png::Encoder::new(&mut out, w, (rgba.len() / 4) as u32 / w);
  e.set_color(png::ColorType::Rgba);
  e.set_depth(png::BitDepth::Eight);
  e.set_compression(png::Compression::High);
  e.write_header().unwrap().write_image_data(rgba).unwrap();
  out
}

/// Makes the runs shipped with the program: `cargo test --offline --test all -- --ignored
/// the_papers_runs_are_made_again`.
#[test]
#[ignore = "writes the runs shipped with the program; needs the GPU"]
fn the_papers_runs_are_made_again() {
  let lengths: Vec<u64> = results().race.rows.iter().map(|r| r.0).collect();
  let shots = filmed(&lengths, ghl::Engines::Gpu);
  let fw = shots.iter().map(|s| s.0.w).max().unwrap();
  let (mut film, mut rgba, mut y) = (Vec::new(), Vec::new(), 0);
  for (mut f, px) in shots {
    f.y = y;
    for row in px.chunks_exact(f.w as usize * 4) {
      rgba.extend_from_slice(row);
      rgba.extend(std::iter::repeat_n(0, (fw - f.w) as usize * 4));
    }
    y += f.h;
    println!("{:>9} generations: {} × {} of {:?}, {} live", f.generation, f.w, f.h, f.cells, f.population);
    film.push(f);
  }
  let strips = [strips_of("soup:256:1", RUN), strips_of("squares", RUN)];
  // (the paper's own series, where the script that drew the figure left them)
  for (s, f) in strips.iter().zip(["soup_series.bin", "squares_series.bin"]) {
    let mean = s.of.iter().map(|v| v[0] as u64).sum::<u64>() as f64 / s.of.len() as f64;
    println!("{}: {} tiles held, {} strips in the first generation, {} in the last, {mean:.1} on average", s.name, s.held, s.of[0][0], s.of[RUN as usize - 1][0]);
    if let Ok(b) = std::fs::read(files::repo().join("research/out/figparts").join(f)) {
      let at = |g: usize, k: usize| u32::from_le_bytes(b[16 * g + 4 * k..][..4].try_into().unwrap());
      for (g, v) in s.of.iter().enumerate() {
        assert_eq!([at(g, 2), at(g, 3), at(g, 1)], v.map(u32::from), "{f}, generation {}", g + 1);
      }
      assert_eq!(at(RUN as usize - 1, 0), s.held, "{f}");
      println!("  the paper's series, generation by generation");
    }
  }
  let mut px: Vec<u8> = strips.iter().flat_map(|s| packed(&s.of)).collect();
  let w = 1024;
  assert_eq!(px.len() % (4 * w), 0, "whole rows");
  px.shrink_to_fit();
  let to = files::repo().join("ui").join("data");
  let list = |v: Vec<String>| format!("[\n  {}\n]", v.join(",\n  "));
  let runs =
    format!("[{},\n{}]\n", list(film.iter().map(|f| serde_json::to_string(f).unwrap()).collect()), list(strips.iter().map(|f| serde_json::to_string(f).unwrap()).collect()));
  std::fs::write(to.join("runs.json"), runs).unwrap();
  for (f, b) in [("film.png", encoded(fw, &rgba)), ("strips.png", encoded(w as u32, &px))] {
    println!("{f}: {} bytes", b.len());
    std::fs::write(to.join(f), b).unwrap();
  }
}

/// spec: vis.paper
#[test]
fn the_race_shipped_is_the_logs_and_its_universe_and_the_strips_are_the_engines_own() {
  // the times, by the logs' own columns
  let r = &results().race;
  let rows: Vec<_> = tsv("research/logs/2026-11-29/ghl-squares-runlength.tsv").into_iter().chain(tsv("research/logs/2026-11-30/ghl-squares-runlength-4m.tsv")).collect();
  assert_eq!((r.pattern.as_str(), r.rule.as_str(), r.rows.len()), ("squares.rle", "Hutton32", rows.len()));
  for (RaceRow(g, golly, config, gpu, cpu, host, tiles, shared), row) in r.rows.iter().zip(&rows) {
    let num = |k: &str| row[k].parse::<f64>().ok();
    assert_eq!(Some(*g), row["generations"].parse().ok());
    assert!(same_number(*golly, num("golly_s")) && *config == row["golly_config"], "{g}");
    for (v, k) in [(gpu.0, "ghl_gpu_s"), (cpu.0, "ghl_auto_s"), (*host, "ghl_host_s"), (*tiles, "ghl_tiles_s"), (*shared, "ghl_shared_s")] {
      assert!(same_number(Some(v), num(k)), "{g}: {k}");
    }
    let firsts: Vec<&str> = row["engines"].split(" | ").map(engine).collect();
    let is = |f: First| match f {
      First::Recursion => "Host",
      First::Tiles => "HostCells",
      First::Events => "HostCells",
      First::Gpu => "GpuSharedTile",
    };
    assert_eq!((is(gpu.1), is(cpu.1)), (firsts[0], firsts[1]), "{g}: the first finishers");
  }
  // the pictures: the short run lengths made again
  let p = paper_runs();
  assert_eq!(p.film.iter().map(|f| f.generation).collect::<Vec<_>>(), r.rows.iter().map(|r| r.0).collect::<Vec<_>>());
  for (f, (g, px)) in p.film.iter().zip(filmed(&[1 << 10, 1 << 12, 1 << 14], ghl::Engines::Cpu)) {
    assert_eq!(Filmed { y: f.y, ..g }, *f);
    let row = p.film_w as usize * 4;
    let same = (0..f.h as usize).all(|r| p.film_rgba[(f.y as usize + r) * row..][..f.w as usize * 4] == px[r * f.w as usize * 4..][..f.w as usize * 4]);
    assert!(same, "{} generations: its picture is not the library's", f.generation);
  }
  // the strips: the first generations of both runs counted again, and what the paper says of them
  assert_eq!(
    p.strips.iter().map(|s| (s.name.as_str(), s.rule.as_str(), s.of.len())).collect::<Vec<_>>(),
    [("soup:256:1", "B3/S23", RUN as usize), ("squares", "Hutton32", RUN as usize)]
  );
  for s in &p.strips {
    assert!(s.of.starts_with(&strips_of(&s.name, 2048).of), "{}", s.name);
    assert_eq!(unpacked(&packed(&s.of)), s.of);
  }
  let (soup, squares) = (&p.strips[0], &p.strips[1]);
  let most = soup.of.iter().map(|v| v[0]).max();
  assert_eq!((most, soup.of[RUN as usize - 1][0]), (Some(560), 72), "the soup steps every strip of 35 tiles at the start and those round 17 gliders at the end");
  let settled = &squares.of[2..];
  let mean = settled.iter().map(|v| v[0] as f64).sum::<f64>() / settled.len() as f64;
  assert_eq!(
    (settled.iter().map(|v| v[0]).min(), settled.iter().map(|v| v[0]).max(), squares.held, mean.round()),
    (Some(418), Some(736), 72, 497.0),
    "as the paper says of squares.rle"
  );
}
