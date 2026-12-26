//! The sums the visuals of the cells in view are made of, for a million cells and more at a time, on the thread beside the run
//! (`work::Aside`): which entry of the rule's table each cell's neighbourhood is ([`runs`]), how often each came ([`Tally`]), and
//! the rule's network over their words ([`Wide`]). What the machine does here it does not do for the frames and the engines: a cell
//! or a word at a time these took 50 to 240 ms of a processor for the 1.5 million cells of a whole display, over and over
//! (research/logs/2026-12-27/in-view).

use std::{
  collections::HashMap,
  hash::BuildHasherDefault,
  ops::{BitOr, Range, Shl},
};

use super::{vis_table::Short, visuals::ViewCells};

/// The index of each cell's neighbourhood in rows `rows` of the cells copied, cell after cell: the states of the cells at `places`
/// round it, `bits` of the index each, the first lowest (as `Rule::index` has it). `f` is given each as often as it comes in a row,
/// for most cells have the neighbourhood of the one before. For indices of 64 bits at the most ([`fits`]).
pub fn runs(v: &ViewCells, places: &[ghl::Pos], bits: u32, rows: Range<usize>, f: impl FnMut(u64, u64)) {
  assert!(fits(places.len(), bits), "an index of more than 64 bits");
  match bits as usize * places.len() {
    0..=32 => runs_of::<u32>(v, places, bits, rows, f),
    _ => runs_of::<u64>(v, places, bits, rows, f),
  }
}

/// Whether the states of `n` cells of `bits` each are an index [`runs`] can give.
pub fn fits(n: usize, bits: u32) -> bool {
  n * bits as usize <= 64
}

fn runs_of<T>(v: &ViewCells, places: &[ghl::Pos], bits: u32, rows: Range<usize>, mut f: impl FnMut(u64, u64))
where
  T: Copy + Default + PartialEq + From<u8> + Into<u64> + Shl<u32, Output = T> + BitOr<Output = T>,
{
  let mut row = vec![T::default(); v.rect.w as usize];
  let (mut last, mut n) = (T::default(), 0);
  for y in rows {
    row.fill(T::default());
    // (a place after another over the whole row, and not the places of a cell after those of another: so the compiler takes many at once)
    for (k, p) in places.iter().enumerate() {
      let shift = bits * k as u32;
      for (e, &c) in row.iter_mut().zip(v.row(y, p.offset())) {
        *e = *e | T::from(c) << shift;
      }
    }
    for &e in &row {
      if e != last {
        if n > 0 {
          f(last.into(), n);
        }
        (last, n) = (e, 0);
      }
      n += 1;
    }
  }
  if n > 0 {
    f(last.into(), n);
  }
}

/// How often each index came. Those met most stand in front of the table, a place each by their hash.
pub struct Tally {
  front: Vec<(u64, u64)>,
  all: HashMap<u64, u64, BuildHasherDefault<Short>>,
}

/// The places in front, a power of two.
const FRONT: u32 = 12;

impl Default for Tally {
  fn default() -> Self {
    Tally { front: vec![(0, 0); 1 << FRONT], all: HashMap::default() }
  }
}

impl Tally {
  pub fn add(&mut self, e: u64, n: u64) {
    let at = &mut self.front[(e.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - FRONT)) as usize];
    if at.0 != e {
      if at.1 > 0 {
        *self.all.entry(at.0).or_default() += at.1;
      }
      *at = (e, 0);
    }
    at.1 += n;
  }

  /// Every index that came, and how often.
  pub fn done(mut self) -> HashMap<u64, u64, BuildHasherDefault<Short>> {
    for (e, n) in self.front.into_iter().filter(|a| a.1 > 0) {
      *self.all.entry(e).or_default() += n;
    }
    self.all
  }
}

/// The planes of the cells copied, a word of 32 cells a plane, with the ring's.
pub struct Planes {
  words: Vec<u32>,
  /// words across and rows, the ring's among them
  across: usize,
  rows: usize,
}

impl Planes {
  pub fn of(v: &ViewCells, planes: usize) -> Planes {
    let (across, rows) = (v.rect.w as usize / 32 + 2, v.rect.h as usize + 2);
    let mut words = vec![0u32; planes * across * rows];
    for (i, cells) in v.cells.chunks_exact(32).enumerate() {
      for (j, eight) in cells.chunks_exact(8).enumerate() {
        let c = u64::from_le_bytes(eight.try_into().expect("eight cells"));
        if c == 0 {
          continue;
        }
        for k in 0..planes {
          // (the lowest bits of eight bytes, brought together in the highest)
          let bits = (c >> k & 0x0101_0101_0101_0101).wrapping_mul(0x0102_0408_1020_4080) >> 56;
          words[k * across * rows + i] |= (bits as u32) << (8 * j);
        }
      }
    }
    Planes { words, across, rows }
  }

  /// A row of plane `k`, from the ring's left word on; row 0 is the ring's upper one.
  fn row(&self, k: usize, y: usize) -> &[u32] {
    &self.words[(k * self.rows + y) * self.across..][..self.across]
  }

  /// The word of the cells that lie at `(ox, oy)` from those of word `q` of row `y` of the rect.
  pub fn at(&self, k: usize, q: usize, y: usize, (ox, oy): (i32, i32)) -> u32 {
    let row = self.row(k, (y as i64 + 1 + oy as i64) as usize);
    match ox {
      0 => row[q + 1],
      1 => row[q + 1] >> 1 | row[q + 2] << 31,
      _ => row[q + 1] << 1 | row[q] >> 31,
    }
  }
}

/// The words the network is worked out for at once.
const LANES: usize = 16;
type Lanes = [u32; LANES];

/// A rule's network over many words at once: every signal of it as `Network::trace` gives them, its inputs, then its gates.
pub struct Wide {
  /// the plane of each input, and where the cells it is of lie
  inputs: Vec<(usize, (i32, i32))>,
  /// what each gate does, and to which signals: after the gates two that are 0 and 1 for every cell
  gates: Vec<(ghl::rule::GateOp, usize, usize)>,
  /// what they are where the neighbourhood is empty
  zero: Vec<u32>,
}

/// Of some rows, how many cells each signal is one for; and the words of a gate, one for each of the rows' words, where one was asked for.
pub struct Part {
  pub counts: Vec<u64>,
  pub ones: Vec<u32>,
}

impl Wide {
  pub fn new(net: &ghl::Network) -> Wide {
    let inputs: Vec<_> = net.inputs().iter().map(|&(p, k)| (k as usize, p.offset())).collect();
    let (n, all) = (inputs.len(), inputs.len() + net.gates().len());
    let of = |s: ghl::rule::Signal| match s {
      ghl::rule::Signal::Input(i) => i as usize,
      ghl::rule::Signal::Gate(j) => n + j as usize,
      ghl::rule::Signal::Zero => all,
      ghl::rule::Signal::One => all + 1,
    };
    Wide { gates: net.gates().iter().map(|g| (g.op, of(g.a), of(g.b))).collect(), zero: net.trace(&vec![0; n]), inputs }
  }

  /// Rows `rows` of the rect, `gate`'s words with them where one is given.
  pub fn over(&self, p: &Planes, rows: Range<usize>, gate: Option<usize>) -> Part {
    use ghl::rule::GateOp;
    let (n, all, words) = (self.inputs.len(), self.zero.len(), p.across - 2);
    let mut part = Part { counts: vec![0; all], ones: Vec::with_capacity(gate.map_or(0, |_| rows.len() * words)) };
    let mut s: Vec<Lanes> = vec![[0; LANES]; all + 2];
    s[all + 1] = [!0; LANES];
    let mut empty = 0;
    for y in rows {
      for from in (0..words).step_by(LANES) {
        let here = LANES.min(words - from);
        let mut any = 0;
        for (s, &(k, at)) in s[..n].iter_mut().zip(&self.inputs) {
          // (past the row's end the lanes are of nothing: their words are not looked at)
          for (l, w) in s[..here].iter_mut().enumerate() {
            *w = p.at(k, from + l, y, at);
            any |= *w;
          }
        }
        if any == 0 {
          empty += here as u64;
          if let Some(g) = gate {
            part.ones.extend(std::iter::repeat_n(self.zero[g], here));
          }
          continue;
        }
        for (j, &(op, a, b)) in self.gates.iter().enumerate() {
          let (a, b) = (s[a], s[b]);
          let of = |f: fn(u32, u32) -> u32| std::array::from_fn(|l| f(a[l], b[l]));
          s[n + j] = match op {
            GateOp::Not => of(|a, _| !a),
            GateOp::And => of(|a, b| a & b),
            GateOp::Or => of(|a, b| a | b),
            GateOp::Xor => of(|a, b| a ^ b),
          };
        }
        for (c, s) in part.counts.iter_mut().zip(&s) {
          *c += s[..here].iter().map(|w| w.count_ones()).sum::<u32>() as u64;
        }
        if let Some(g) = gate {
          part.ones.extend_from_slice(&s[g][..here]);
        }
      }
    }
    for (c, z) in part.counts.iter_mut().zip(&self.zero) {
      *c += empty * z.count_ones() as u64;
    }
    part
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// Cells of `states` states over `w × h`, with their ring: some empty, some alike, some not.
  fn cells(w: u64, h: u64, states: u32) -> ViewCells {
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let mut next = |n: u64| {
      x ^= x << 13;
      x ^= x >> 7;
      x ^= x << 17;
      x % n
    };
    let mut cells = Vec::new();
    while cells.len() < ((w + 64) * (h + 2)) as usize {
      let (n, kind, s) = (1 + next(90), next(3), next(states as u64) as u8);
      cells.extend((0..n).map(|_| match kind {
        0 => 0,
        1 => s,
        _ => next(states as u64) as u8,
      }));
    }
    cells.truncate(((w + 64) * (h + 2)) as usize);
    ViewCells { rule: ghl::Rule::named("Hutton32").expect("Hutton32"), generation: 0, rect: ghl::Rect::new(-64, 7, w, h), cells }
  }

  #[test]
  fn every_cells_neighbourhood_is_told_once_and_by_its_own_index() {
    // (an index of 5 × 5 bits, and one that fills a word of 64)
    for (places, bits) in [(ghl::Neighbourhood::VonNeumann.fields(), 5), (&ghl::Neighbourhood::Moore.fields()[..8], 8)] {
      let v = cells(96, 11, 1 << bits);
      let mut want = Vec::new();
      let mut often: HashMap<u64, u64> = HashMap::new();
      for (y, x) in (0..11).flat_map(|y| (0..96).map(move |x| (y, x))) {
        let e = places.iter().enumerate().fold(0, |e, (k, p)| e | (v.at(x + p.offset().0 as i64, y + p.offset().1 as i64) as u64) << (bits * k as u32));
        want.push(e);
        *often.entry(e).or_default() += 1;
      }
      let (mut got, mut tally) = (Vec::new(), Tally::default());
      for rows in [0..4, 4..11] {
        runs(&v, places, bits, rows, |e, n| {
          got.extend(std::iter::repeat_n(e, n as usize));
          tally.add(e, n);
        });
      }
      assert!(got == want, "{} places of {bits} bits", places.len());
      assert_eq!(tally.done().into_iter().collect::<HashMap<_, _>>(), often);
    }
  }

  #[test]
  fn a_network_worked_out_for_many_words_is_the_one_worked_out_word_by_word() {
    let planes = 5;
    // (a row that ends within the lanes, and rows whose words are all empty)
    let mut v = cells(32 * 21, 9, 1 << planes);
    let rule = v.rule.clone();
    let net = rule.network().expect("the rule's network");
    let across = v.rect.w as usize + 64;
    v.cells[3 * across..7 * across].fill(0);
    let p = Planes::of(&v, planes);
    let (wide, gate) = (Wide::new(net), net.inputs().len() + 3);
    let (mut counts, mut ones) = (vec![0u64; wide.zero.len()], Vec::new());
    for y in 0..9 {
      for q in 0..21 {
        let of = |k: usize| {
          ghl::Pos::ALL.map(|pos| {
            let (ox, oy) = pos.offset();
            let w = (0..32).fold(0, |w, i| w | (v.at(q as i64 * 32 + i + ox as i64, y as i64 + oy as i64) as u32 >> k & 1) << i);
            assert_eq!(p.at(k, q, y, (ox, oy)), w, "plane {k} of word {q} of row {y}, {pos:?}");
            w
          })
        };
        let t = net.trace(&net.trace_inputs(&(0..planes).map(of).collect::<Vec<_>>()));
        counts.iter_mut().zip(&t).for_each(|(c, w)| *c += w.count_ones() as u64);
        ones.push(t[gate]);
      }
    }
    let parts = [wide.over(&p, 0..5, Some(gate)), wide.over(&p, 5..9, Some(gate))];
    assert_eq!(parts[0].counts.iter().zip(&parts[1].counts).map(|(a, b)| a + b).collect::<Vec<_>>(), counts);
    assert_eq!([&parts[0].ones[..], &parts[1].ones[..]].concat(), ones);
    assert!(wide.over(&p, 0..9, None).ones.is_empty());
  }
}
