//! What a turn does to a rule's states ([`Rule::turned`]): checked by running patterns turned and
//! not, for every rule at hand.

#[path = "support/sources.rs"]
mod sources;

use ghl::{Config, Grid, Pattern, Rect, Rule, Turn, Universe};

/// `cells` of a square of side `n` turned, their states by `states`.
fn turned(cells: &[u8], n: usize, turn: Turn, states: &[u8]) -> Vec<u8> {
  let mut out = vec![0; n * n];
  // (twice the place from the middle, which lies between four cells)
  let m = n as i64 - 1;
  for (i, &c) in cells.iter().enumerate() {
    let (x, y) = turn.apply((2 * (i % n) as i64 - m, 2 * (i / n) as i64 - m));
    out[((y + m) / 2) as usize * n + ((x + m) / 2) as usize] = states[c as usize];
  }
  out
}

fn after(rule: &Rule, cells: &[u8], n: usize) -> Vec<u8> {
  let mut u = Universe::new(rule.clone(), Config::cpu()).unwrap();
  let mut g = Grid::new(n, n);
  g.cells.copy_from_slice(cells);
  u.load(&Pattern::Cells(g), (0, 0)).unwrap();
  u.step(1);
  let mut out = vec![0; n * n];
  u.read_region(Rect::new(0, 0, n as u64, n as u64), &mut out);
  out
}

/// Random patterns, turned: a generation later each cell whose state before is not among those
/// apart is the turned pattern's; and the states map one to one, 0 to 0, back to themselves in as many
/// turns as make a whole one.
fn check(rule: &Rule, turn: Turn) -> Option<(usize, usize)> {
  let what = format!("{} {turn:?}", rule.name());
  let t = match rule.turned(turn) {
    Ok(t) => t,
    Err(e) => {
      assert!(e.contains(rule.name()) && !e.contains('\n'), "{e}");
      return None;
    }
  };
  let n = rule.states() as usize;
  assert_eq!((t.states.len(), t.states[0]), (n, 0), "{what}");
  let mut all = t.states.clone();
  all.sort_unstable();
  assert!(all.iter().enumerate().all(|(i, &s)| i == s as usize), "{what}: {:?}", t.states);
  let order = if matches!(turn, Turn::Right | Turn::Left) { 4 } else { 2 };
  assert!((0..n).all(|s| (0..order).fold(s, |s, _| t.states[s] as usize) == s), "{what}: {:?}", t.states);
  assert!(t.apart.windows(2).all(|w| w[0] < w[1]));
  const SIDE: usize = 64;
  let mut r = 0x9E37_79B9_7F4A_7C15u64;
  for density in [15, 40, 80] {
    let cells: Vec<u8> = (0..SIDE * SIDE)
      .map(|_| {
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        if r % 100 < density { ((r >> 20) % n as u64) as u8 } else { 0 }
      })
      .collect();
    let a = turned(&after(rule, &cells, SIDE), SIDE, turn, &t.states);
    let b = after(rule, &turned(&cells, SIDE, turn, &t.states), SIDE);
    let before = turned(&cells, SIDE, turn, &(0..n).map(|s| s as u8).collect::<Vec<_>>());
    for i in 0..SIDE * SIDE {
      assert!(a[i] == b[i] || t.apart.contains(&before[i]), "{what}: a cell of state {} becomes {} turned, {} where the turned pattern runs", before[i], a[i], b[i]);
    }
  }
  Some((t.states.iter().enumerate().filter(|(i, &s)| *i != s as usize).count(), t.apart.len()))
}

/// The von Neumann family: every arrow turns with the pattern, and only the states that spell an
/// arrow in signals (and what makes them) stand apart.
#[test]
fn arrows_turn_with_the_pattern() {
  for name in ["Hutton32b", "Hutton32", "Nobili32", "JvN29"] {
    let rule = Rule::named(name).unwrap();
    for turn in Turn::ALL {
      let t0 = std::time::Instant::now();
      let got = check(&rule, turn);
      let t = rule.turned(turn).unwrap();
      println!("{name} {turn:?}: {got:?} in {:.0} ms, {:?} apart {:?}", t0.elapsed().as_secs_f64() * 1e3, t.states, t.apart);
      assert!(got.is_some_and(|g| g.1 <= 9), "{name} {turn:?}: {got:?}");
    }
    let of = |t: Turn| rule.turned(t).unwrap().states.clone();
    let then = |a: &[u8], b: &[u8]| a.iter().map(|&s| b[s as usize]).collect::<Vec<u8>>();
    let (right, left, mirror) = (of(Turn::Right), of(Turn::Left), of(Turn::MirrorX));
    assert_eq!(then(&right, &right), of(Turn::Half), "{name}");
    assert!(then(&right, &left).iter().enumerate().all(|(i, &s)| i == s as usize), "{name}");
    assert_eq!(then(&then(&right, &mirror), &right), mirror, "{name}: a mirror image turned the other way");
    assert_eq!(then(&mirror, &of(Turn::Half)), of(Turn::MirrorY), "{name}");
  }
}

#[test]
fn rules_without_directions_keep_their_states() {
  for name in ["B3/S23", "B36/S23", "B2/S34H", "B13/S0V", "B03/S23", "B0123478/S01234678"] {
    let rule = Rule::named(name).unwrap();
    for turn in Turn::ALL {
      let got = check(&rule, turn);
      let hexagonal = name.ends_with('H') && turn != Turn::Half;
      assert_eq!(got, (!hexagonal).then_some((0, 0)), "{name} {turn:?}");
    }
  }
}

/// A rule that sees left and right alone, and tells them apart: it has no mirror image, and no
/// quarter turn.
#[test]
fn a_rule_that_has_no_such_symmetry_says_so() {
  let text = "@RULE W110x\n@TABLE\nn_states:2\nneighborhood:oneDimensional\nsymmetries:none\n1,1,1,0\n0,0,1,1\n";
  let rule = Rule::from_rule_text(text, "W110x", "rule").unwrap();
  let got = Turn::ALL.map(|t| check(&rule, t));
  assert_eq!(got, [None, None, None, None, Some((0, 0))]);
  for t in [Turn::Right, Turn::MirrorX] {
    println!("{}", rule.turned(t).unwrap_err());
  }
}

/// Every rule file of Golly's, a line a rule: whatever a rule says of a turn is checked on patterns.
#[test]
fn golly_rules_turn_as_they_say() {
  let dir = sources::golly().join("Rules");
  let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "rule")).collect();
  files.sort();
  assert!(files.len() > 50);
  let next = std::sync::atomic::AtomicUsize::new(0);
  let lines = std::sync::Mutex::new(Vec::new());
  std::thread::scope(|s| {
    for _ in 0..3 {
      s.spawn(|| loop {
        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let Some(f) = files.get(i) else { return };
        let Ok(rule) = Rule::load(f) else { continue };
        let t0 = std::time::Instant::now();
        let got = Turn::ALL.map(|t| check(&rule, t));
        lines.lock().unwrap().push(format!("{:28} {:3} states {:14} {:6.2} s  {got:?}", f.file_stem().unwrap().to_string_lossy(), rule.states(), format!("{:?}", rule.neighbourhood()), t0.elapsed().as_secs_f64()));
      });
    }
  });
  let mut lines = lines.into_inner().unwrap();
  lines.sort();
  println!("{}", lines.join("\n"));
}
