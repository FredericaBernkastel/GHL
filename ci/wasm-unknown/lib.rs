//! The end-to-end compiles of `ruletable2netlist/tests/compile.rs`, as exports of a WebAssembly
//! module for `wasm32-unknown-unknown`, where libtest does not run. Each export returns a count
//! (gates, cases) when its checks hold and traps when one fails; `run.mjs` calls them all.
//!
//! The test file is included (copied by `build.rs` without its doc comment): its `check`, the
//! network against the table on every neighbourhood, and its tables. Its `#[test]` functions are
//! left out of a build that is not a test, and their bodies are repeated here.

include!(concat!(env!("OUT_DIR"), "/compile.rs"));

const LIFE: &str = "n_states:2\nneighborhood:Moore\nsymmetries:permute\n0,1,1,1,0,0,0,0,0,1\n1,1,1,0,0,0,0,0,0,1\n1,1,1,1,0,0,0,0,0,1\n1,0,0,0,0,0,0,0,0,0\n1,1,0,0,0,0,0,0,0,0\n\
1,1,1,1,1,0,0,0,0,0\n1,1,1,1,1,1,0,0,0,0\n1,1,1,1,1,1,1,0,0,0\n1,1,1,1,1,1,1,1,0,0\n1,1,1,1,1,1,1,1,1,0\n";

/// ca-rule alone: a table parsed and its transitions expanded.
#[no_mangle]
pub extern "C" fn parse_table() -> u32 {
  let table = Table::parse("signals", SIGNALS).unwrap();
  let cases = table.cases().unwrap();
  assert_eq!((table.states, table.cells(), table.bits()), (5, 5, 3));
  cases.len() as u32
}

/// The compiler's clock moves on where the platform has none: it counts its looks.
#[no_mangle]
pub extern "C" fn clock_moves() -> u32 {
  let t = ruletable2netlist::clock::Instant::now();
  let later = ruletable2netlist::clock::Instant::now();
  assert!(later > t);
  (later - t).as_micros() as u32
}

/// `raw_and_optimised_networks_equal_the_table`. Returns the gates after optimisation.
#[no_mangle]
pub extern "C" fn raw_and_optimised() -> u32 {
  let raw = check(SIGNALS, &Options { raw: true, ..Options::default() });
  let small = check(SIGNALS, &Options { seconds: 2.0, ..Options::default() });
  assert!(small <= raw, "{small} gates after optimisation, {raw} before");
  small as u32
}

/// `moore_permute`: Life as a table.
#[no_mangle]
pub extern "C" fn moore_permute() -> u32 {
  let gates = check(LIFE, &Options { seconds: 3.0, ..Options::default() });
  assert!(gates < 400, "{gates} gates for Life");
  gates as u32
}

/// `symmetry_is_found_and_used`.
#[no_mangle]
pub extern "C" fn symmetry_found_and_used() -> u32 {
  use ruletable2netlist::{symmetry, Space, Style};
  let table = Table::parse("arrows", ARROWS).unwrap();
  let cases = table.cases().unwrap();
  let space = Space { n: table.states, k: table.cells(), bits: table.bits() };
  let interp = Interp::new(&cases, space.n, space.k);
  let sym = symmetry::find(space, &interp, 1 << 25, 2).expect("a quarter turn");
  assert_eq!(sym.order, 4);
  assert_eq!(sym.all_oriented().len(), 8);
  for o in &sym.oriented {
    let v: Vec<u8> = o.iter().collect();
    assert_eq!(v.len(), 2);
    assert_eq!(v[0] + 4, v[1], "{v:?}");
  }
  for style in [Style::Fold, Style::Factor, Style::Cover] {
    check(ARROWS, &Options { raw: true, style: Some(style), ..Options::default() });
  }
  let folded = check(ARROWS, &Options { seconds: 2.0, ..Options::default() });
  assert!(folded < 60, "{folded} gates");
  folded as u32
}

/// Four threads asked for where none start: the calling thread does the work.
#[no_mangle]
pub extern "C" fn four_threads() -> u32 {
  check(SIGNALS, &Options { seconds: 2.0, threads: 4, ..Options::default() }) as u32
}

#[link(wasm_import_module = "env")]
extern "C" {
  /// Milliseconds from the host (`performance.now`), given by `run.mjs` as `env.host_now`.
  fn host_now() -> f64;
}

fn host_clock() -> f64 {
  // SAFETY: an imported function of no arguments that returns a number
  unsafe { host_now() }
}

/// The host's clock given to the compiler, as a page would give it: a compile within a second.
#[no_mangle]
pub extern "C" fn host_clock_budget() -> u32 {
  ruletable2netlist::clock::set_clock(Some(host_clock));
  let t = ruletable2netlist::clock::Instant::now();
  let gates = check(SIGNALS, &Options { seconds: 1.0, ..Options::default() });
  let took = t.elapsed();
  ruletable2netlist::clock::set_clock(None);
  // the budget cuts the optimiser's work; the checks after it take a moment more
  assert!(took.as_secs_f64() < 30.0, "{took:?}");
  gates as u32
}
