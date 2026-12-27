//! The interface of roadmap Sections 7 and 8 beyond stepping: time budgets, observers on other
//! threads, maps, traces, rule files.

#[path = "support/sources.rs"]
mod sources;

use std::time::Duration;

use ghl::{inspect::Tile, io::read_rle, Config, Pattern, Rect, Rule, Universe};

fn load(rel: &str) -> (ghl::Grid, Rule) {
  let path = sources::pattern(rel);
  let (g, rule) = read_rle(&ghl::io::read_text(path).unwrap()).unwrap();
  (g, Rule::named(if rule.is_empty() { "Hutton32b" } else { &rule }).unwrap())
}

/// `step_for` runs whole steps within the budget and ends where `step` of as many generations
/// does. (A call during which the recursion's step did not land returns nothing run, the step
/// going on: the calls go on until one returns what was landed.)
#[test]
fn step_for_equals_step() {
  let (g, rule) = load("hutton32-computer/misc/chaotic.rle");
  let mut u = Universe::new(rule.clone(), Config::cpu()).unwrap();
  u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  let mut r = u.step_for(Duration::from_millis(30));
  for _ in 0..1000 {
    if r.generations > 0 {
      break;
    }
    r = u.step_for(Duration::from_millis(30));
  }
  assert!(r.generations > 0);
  assert_eq!(u.generation(), r.generations);
  let mut v = Universe::new(rule, Config::cpu()).unwrap();
  v.load(&Pattern::Cells(g), (0, 0)).unwrap();
  v.step(r.generations);
  assert_eq!(u.fingerprint(), v.fingerprint());
}

/// An observer on another thread reads counters and maps while the universe steps; maps asked for
/// during a step are answered at the next epoch boundary, the others at once.
#[test]
fn observer_on_another_thread() {
  let (g, rule) = load("presets/hutton32b_8bit_counter.rle");
  let mut u = Universe::new(rule, Config { trace: true, ..Config::cpu_step(6) }).unwrap();
  u.load(&Pattern::Cells(g), (0, 0)).unwrap();
  let obs = u.observer();
  let reader = std::thread::spawn(move || {
    let mut answered = 0;
    for _ in 0..50 {
      let p = obs.ids(Rect::new(0, 0, 256, 256), 3);
      if p.wait_timeout(Duration::from_secs(10)).is_some() {
        answered += 1;
      }
      let _ = obs.sample();
      std::thread::sleep(Duration::from_millis(1));
    }
    (answered, obs.history().len())
  });
  for _ in 0..40 {
    u.step(64);
  }
  u.serve();
  let (answered, history) = reader.join().unwrap();
  assert_eq!(answered, 50, "every map request was answered");
  assert!(history >= 40, "a sample per epoch: {history}");
  // at once on a universe that is not stepping
  let obs = u.observer();
  let ids = obs.ids(Rect::new(0, 0, 64, 64), 3).poll().expect("answered at once");
  assert_eq!(ids.len(), 64);
  let id = ids.iter().copied().find(|&i| i != obs.level_info(3).empty.unwrap()).unwrap();
  assert!(matches!(obs.tile(3, id).poll().unwrap(), Some(Tile::Cells { side: 8, .. })));
  let planes = obs.read_planes(5, 5).poll().unwrap();
  assert_eq!(planes.words.len(), 5);
  // the network's signal trace of that word: its outputs are the next generation of its cells
  let rule = u.rule();
  let net = rule.network().unwrap();
  let t = net.trace(&net.trace_inputs(&planes.words));
  let next: Vec<u8> = (0..32).map(|i| (0..5).fold(0u8, |c, k| c | (((net.signal(&t, net.outputs()[k]) >> i) & 1) as u8) << k)).collect();
  u.step(1);
  let mut cells = vec![0u8; 32];
  u.read_region(Rect::new(planes.x, planes.y, 32, 1), &mut cells);
  assert_eq!(next, cells, "the traced network steps the word");
  let st = obs.memo_stats(5);
  assert!(st.entries > 0 && st.slots >= st.entries);
  let trace = u.trace_step();
  assert!(!trace.waves.is_empty());
  let sample = obs.sample();
  let totals = trace.totals();
  for lc in &sample.levels {
    if let Some(t) = totals.iter().find(|t| t.0 == lc.level) {
      assert_eq!((t.1, t.2), (lc.distinct, lc.misses), "the trace's waves sum to the sample's counters at level {}", lc.level);
    }
  }
}

/// Rule files: `@TABLE` with symmetries and variables, `@TREE`, and a table compiled into a network.
#[test]
fn rule_files() {
  let dir = std::env::temp_dir().join(format!("ghl-rules-{}", std::process::id()));
  std::fs::create_dir_all(&dir).unwrap();
  // WireWorld as a table
  let ww = "@RULE WireWorldT\n@TABLE\nn_states:4\nneighborhood:Moore\nsymmetries:permute\nvar a={0,1,2,3}\nvar b={0,1,2,3}\nvar c={0,1,2,3}\nvar d={0,1,2,3}\nvar e={0,1,2,3}\nvar f={0,1,2,3}\nvar g={0,1,2,3}\nvar h={0,2,3}\nvar i={0,2,3}\nvar j={0,2,3}\nvar k={0,2,3}\nvar l={0,2,3}\nvar m={0,2,3}\nvar n={0,2,3}\n1,a,b,c,d,e,f,g,h,2\n2,a,b,c,d,e,f,g,h,3\n3,1,h,i,j,k,l,m,n,1\n3,1,1,i,j,k,l,m,n,1\n";
  let p = dir.join("WireWorldT.rule");
  std::fs::write(&p, ww).unwrap();
  let rule = Rule::load(&p).unwrap();
  assert_eq!((rule.name(), rule.states()), ("WireWorldT", 4));
  // an electron runs along a wire
  let mut u = Universe::new(rule.clone(), Config::cpu()).unwrap();
  let mut cells: Vec<((i64, i64), u8)> = (0..20).map(|x| ((x, 0), 3u8)).collect();
  cells[1].1 = 1;
  cells[0].1 = 2;
  u.set_cells(&cells);
  u.step(5);
  let mut row = vec![0u8; 20];
  u.read_region(Rect::new(0, 0, 20, 1), &mut row);
  assert_eq!(&row[5..8], &[2, 1, 3]);
  #[cfg(feature = "compile")]
  {
    let c = Rule::load_compiled(&p, 0.0).unwrap();
    assert_eq!(c.network().unwrap().verify(&c), 0);
    let mut v = Universe::new(c, Config::cpu()).unwrap();
    v.set_cells(&cells);
    v.step(5);
    assert_eq!(v.fingerprint(), u.fingerprint());
  }
  // a tree rule: Life as @TREE, round-tripped through the library's own writer
  let life = Rule::named("B3/S23").unwrap();
  let tree = ghl::rule::RuleTree::from_fn(2, 8, &mut |v: &[u8]| {
    let n: u8 = v[..8].iter().sum();
    (n == 3 || (v[8] == 1 && n == 2)) as u8
  });
  let tp = dir.join("LifeTree.tree");
  std::fs::write(&tp, tree.to_text()).unwrap();
  let t = Rule::load(&tp).unwrap();
  assert_eq!(t.table(), life.table());
  std::fs::remove_dir_all(&dir).ok();
}

/// A rule's table as its rows: the row a neighbourhood takes gives the state the rule's own table
/// gives it (its new state, or the state of the position its bound variable names), and a
/// neighbourhood no row holds keeps its state. JvN29 has the 102 rows of its file.
#[test]
fn a_rules_rows_give_its_table() {
  use ghl::rule::Next;
  let wire = "@RULE WireWorldP\n@TABLE\nn_states:4\nneighborhood:Moore\nsymmetries:permute\nvar a={0,1,2,3}\nvar b={0,1,2,3}\nvar c={0,1,2,3}\nvar d={0,1,2,3}\nvar e={0,1,2,3}\nvar f={0,1,2,3}\nvar g={0,1,2,3}\nvar h={0,2,3}\nvar i={0,2,3}\nvar j={0,2,3}\nvar k={0,2,3}\nvar l={0,2,3}\nvar m={0,2,3}\nvar n={0,2,3}\n1,a,b,c,d,e,f,g,h,2\n2,a,b,c,d,e,f,g,h,3\n3,1,h,i,j,k,l,m,n,1\n3,1,1,i,j,k,l,m,n,1\n";
  let turn = "@RULE Turn\n@TABLE\nn_states:3\nneighborhood:vonNeumann\nsymmetries:rotate4\nvar a={0,1,2}\nvar b={0,1,2}\n0,1,a,b,a,2\n2,a,a,b,0,a\n1,0,0,0,0,0\n";
  let rules = [
    (Rule::named("JvN29").unwrap(), 102),
    (Rule::named("Hutton32b").unwrap(), 0),
    (Rule::named("Nobili32").unwrap(), 0),
    (Rule::from_rule_text(wire, "w", "rule").unwrap(), 4),
    (Rule::from_rule_text(turn, "t", "rule").unwrap(), 3),
  ];
  assert!(Rule::named("B3/S23").unwrap().transitions().is_none(), "a Life-like rule has no rows");
  for (rule, rows) in rules {
    let t = rule.transitions().unwrap_or_else(|| panic!("{}: its rows", rule.name()));
    if rows > 0 {
      assert_eq!(t.rows.len(), rows, "{}", rule.name());
    }
    assert_eq!(t.states, rule.states());
    let order = t.order();
    let fields = rule.neighbourhood().fields();
    let n = order.len();
    let (mut r, mut matched) = (0x9E37_79B9_7F4A_7C15u64, 0);
    let total = 200_000;
    for i in 0..total {
      // random neighbourhoods, half of them made from a random row's own states so that rows match
      let mut cells: Vec<u8> = (0..n).map(|_| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; (r % rule.states() as u64) as u8 }).collect();
      if i % 2 == 0 {
        let row = &t.rows[(r % t.rows.len() as u64) as usize];
        for (j, f) in row.cells.iter().enumerate() {
          let states: Vec<u8> = f.states.iter().collect();
          r ^= r << 13; r ^= r >> 7; r ^= r << 17;
          cells[j] = states[(r % states.len() as u64) as usize];
        }
      }
      let by_fields: Vec<u8> = fields.iter().map(|p| cells[order.iter().position(|q| q == p).unwrap()]).collect();
      let want = rule.next(&by_fields);
      let taken = t.taken(&cells);
      let got = match taken {
        Some(k) => {
          matched += 1;
          match t.rows[k.row].next {
            Next::State(s) => s,
            // (the bound variable's state: under a symmetry it sits where the row lies)
            Next::Same(p) => cells[k.at[p] as usize],
          }
        }
        None => cells[0],
      };
      assert_eq!(got, want, "{}: neighbourhood {cells:?} (table order), {taken:?}", rule.name());
      assert_eq!(t.row_of(&cells), taken.map(|k| k.row));
    }
    assert!(matched > total / 10, "{}: {matched} of {total} neighbourhoods took a row", rule.name());
  }
}

/// A word of the counter: its cells and their next states as the universe has them a generation
/// later, the paths of a branching kernel partitioning its lanes, each lane's row of the table and
/// its LUT entry (W, S, E, N, C at five bits each); the LUT footprint of a rectangle holds them.
#[test]
fn a_word_as_a_kernel_takes_it() {
  let (g, rule) = load("presets/hutton32b_8bit_counter.rle");
  let mut u = Universe::new(rule, Config::cpu()).unwrap();
  u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  u.step(40);
  // the first word of the pattern with the most distinct states
  let mut best = (0, 0, 0);
  for y in 0..g.h as i64 {
    for x0 in (0..g.w as i64 - 32).step_by(32) {
      let w = u.word(x0, y);
      if w.paths.len() > best.0 {
        best = (w.paths.len(), x0, y);
      }
    }
  }
  let (paths, x, y) = best;
  assert!(paths >= 3, "a word of several states: {best:?}");
  let w = u.word(x, y);
  let mut row = vec![0u8; 32];
  u.read_region(Rect::new(x, y, 32, 1), &mut row);
  assert_eq!(w.cells, row);
  let lanes = w.paths.iter().fold(0u32, |m, p| {
    assert_eq!(m & p.1, 0, "paths share no lane");
    assert!((0..32).filter(|i| p.1 >> i & 1 == 1).all(|i| w.cells[i] == p.0));
    m | p.1
  });
  assert_eq!(lanes, u32::MAX);
  assert_eq!(w.rows.as_ref().map(|r| r.len()), Some(32));
  assert_eq!(w.lut_bytes, 32 << 20);
  let mut around = vec![0u8; 34 * 3];
  u.read_region(Rect::new(x - 1, y - 1, 34, 3), &mut around);
  let at = |dx: i64, dy: i64| around[((dy + 1) * 34 + dx + 1) as usize] as u64;
  let entries = w.entries.clone().unwrap();
  for (i, &e) in entries.iter().enumerate() {
    let i = i as i64;
    assert_eq!(e, at(i - 1, 0) | at(i, 1) << 5 | at(i + 1, 0) << 10 | at(i, -1) << 15 | at(i, 0) << 20);
  }
  let rect = Rect::new(x - 8, y - 4, 64, 9);
  let f = u.lut_footprint(rect).unwrap();
  assert!(entries.iter().all(|e| f.entries.binary_search(e).is_ok()));
  assert!(f.entries.windows(2).all(|p| p[0] < p[1]) && f.lines <= f.entries.len() as u64 && f.pages <= f.lines && f.lut_bytes == 32 << 20);
  // the reads that do not wait: on the host they are read at once, and are the same reads
  let (read, word, foot) = (u.read_later(Rect::new(x, y, 32, 1)), u.word_later(x, y), u.lut_footprint_later(rect));
  assert!(read.is_ready() && word.is_ready() && foot.is_ready(), "nothing waits on the host");
  assert_eq!((read.generation(), read.rect()), (u.generation(), Rect::new(x, y, 32, 1)));
  assert_eq!(word.rect(), Rect::new(x - 1, y - 1, 34, 3));
  assert_eq!(read.finish().ok(), Some(row.clone()));
  assert_eq!(word.finish().ok(), Some(w.clone()));
  assert_eq!(foot.wait(), Some(f));
  assert_eq!(u.lut_footprint_later(Rect::new(x, y, 0, 3)).wait(), None, "an empty rectangle has no footprint");
  u.step(1);
  u.read_region(Rect::new(x, y, 32, 1), &mut row);
  assert_eq!(w.next, row, "the word's next states are the next generation's");
}

/// A word of a rule whose index is too wide for a table (Golly's Display256: 8 bits a state on
/// Moore's nine cells, 72 bits) is read without an index: its cells, next states and paths, but no
/// entries, and no table's footprint.
#[test]
fn a_word_of_a_rule_too_wide_for_a_table() {
  let rule = Rule::load(sources::golly().join("Rules/Display256.rule")).unwrap();
  assert_eq!((rule.states(), rule.planes()), (256, 8));
  let mut u = Universe::new(rule, Config::cpu()).unwrap();
  let mut s = 7u32;
  let cells: Vec<((i64, i64), u8)> = (0..48i64 * 8)
    .map(|i| {
      s ^= s << 13;
      s ^= s >> 17;
      s ^= s << 5;
      ((i % 48, i / 48), (s >> 8) as u8)
    })
    .collect();
  u.set_cells(&cells);
  let (x, y) = (4, 3);
  let w = u.word(x, y);
  let mut row = vec![0u8; 32];
  u.read_region(Rect::new(x, y, 32, 1), &mut row);
  assert_eq!(w.cells, row);
  assert!(w.paths.len() > 8, "a word of many states: {}", w.paths.len());
  assert_eq!((w.entries, w.lut_bytes), (None, u64::MAX));
  assert_eq!(u.lut_footprint(Rect::new(x, y, 32, 1)), None);
  assert_eq!(u.word_later(x, y).finish().ok(), Some(u.word(x, y)));
  u.step(1);
  u.read_region(Rect::new(x, y, 32, 1), &mut row);
  assert_eq!(w.next, row, "the word's next states are the next generation's");
}

/// A rectangle of any size is emptied and nothing beside it changes, whoever holds the state: small
/// ones, ones that cut through tiles, ones that hold the universe, are empty, lie beside it or
/// reach farther than any universe does.
#[test]
fn a_rectangle_of_any_size_is_cleared() {
  let mut rand = 0x2545_F491_4F6C_DD1Du64;
  let mut next = |n: u64| {
    rand ^= rand << 13;
    rand ^= rand >> 7;
    rand ^= rand << 17;
    rand % n
  };
  for name in ["B3/S23", "Hutton32b"] {
    let rule = Rule::named(name).unwrap();
    let states = rule.states() as u64;
    let mut g = ghl::Grid::new(900, 700);
    for c in g.cells.iter_mut() {
      *c = if next(4) == 0 { next(states) as u8 } else { 0 };
    }
    let whole = Rect::new(-1000, -900, 2600, 2300);
    for round in 0..24u64 {
      let mut u = Universe::new(rule.clone(), Config::cpu()).unwrap();
      u.load(&Pattern::Cells(g.clone()), (-333, -100)).unwrap();
      if round % 3 == 1 {
        // (plain cells hold it)
        u.step(1);
      }
      let mut want = vec![0u8; whole.area() as usize];
      u.read_region(whole, &mut want);
      let r = match round % 6 {
        0 => Rect::new(-400 + next(300) as i64, -200 + next(300) as i64, 1 + next(40), 1 + next(40)),
        1 | 2 => Rect::new(-400 + next(900) as i64, -200 + next(700) as i64, 1025 + next(900), 1025 + next(900)),
        3 => Rect::new(-50_000 + next(900) as i64, -50_000, 100_000, 50_000 + next(500)),
        4 => Rect::new(-(1 << 61), next(500) as i64, 1 << 62, 1 << 60),
        _ => [Rect::new(i64::MIN, i64::MIN, u64::MAX, u64::MAX), Rect::new(5000, 5000, 1 << 40, 1 << 40), Rect::new(0, 0, 0, 1 << 50), Rect::new(10, 10, 1 << 50, 1)][round as usize / 6],
      };
      u.clear_rect(r);
      let inside = |x: i64, y: i64| {
        let (dx, dy) = (x as i128 - r.x as i128, y as i128 - r.y as i128);
        dx >= 0 && dy >= 0 && dx < r.w as i128 && dy < r.h as i128
      };
      for (i, c) in want.iter_mut().enumerate() {
        if inside(whole.x + (i as u64 % whole.w) as i64, whole.y + (i as u64 / whole.w) as i64) {
          *c = 0;
        }
      }
      let mut got = vec![0u8; whole.area() as usize];
      u.read_region(whole, &mut got);
      assert!(got == want, "{name}: round {round}, {r:?}");
      assert_eq!(u.population(), want.iter().filter(|&&c| c != 0).count() as u128, "{name}: round {round}, {r:?}");
      // (and it runs on)
      u.step(3);
    }
  }
}

/// Half of a universe that fills 2^40 cells a side by repeating itself is cut out at the cost of what
/// is distinct along the cut.
#[test]
fn a_rectangle_is_cut_out_of_a_universe_that_repeats() {
  let mc = "[M2] (golly)\n#R B3/S23\n$..**$..**$\n".to_string() + &(1..38).map(|l| format!("{} {l} {l} {l} {l}\n", l + 3)).collect::<String>();
  let p = Pattern::Macrocell(ghl::Macrocell::parse(&mc).unwrap());
  let mut u = Universe::new(Rule::named("B3/S23").unwrap(), Config::cpu()).unwrap();
  u.load(&p, (0, 0)).unwrap();
  let before = u.population();
  assert_eq!(before, 4u128 << (2 * 37));
  let b = u.bounding_box().unwrap();
  let t = std::time::Instant::now();
  u.clear_rect(Rect::new(b.x - 2, b.y - 10, 1 << 39, 1 << 41));
  assert_eq!(u.population(), before / 2);
  assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
}
