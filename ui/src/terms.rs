//! The paper's terms, each once (ui/spec.html, Visuals, in general: every term a visual uses gives
//! its definition where it is used, in the paper's words): the words it is written in, what it
//! means, and where the paper says it.
//!
//! A word can mean one thing to the engine of plain cells and another to the GPU's or to the
//! recursion: a tile is 64 × 64 cells, 64 × 48 or a base tile. Which one is meant is told by the
//! visual that uses it ([`Among::of`]). `tests/terms.rs` holds every term to the words of the paper
//! it is from ([`Term::said`]), and every visual to the terms its words use.

use std::ops::Range;

use crate::vis::VisId;

/// Whose words a term is among.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Among {
  /// everyone's, unless a narrower one says otherwise
  All,
  /// the GPU's: its grid, its epochs, a workgroup, the machine
  Gpu,
  /// the recursion's: its quadtree, its memo, its waves
  Memo,
}

impl Among {
  /// The words a visual speaks in.
  pub fn of(v: VisId) -> Among {
    match v {
      VisId::Lanes | VisId::Epoch | VisId::LightCone | VisId::Machine => Among::Gpu,
      VisId::Quadtree | VisId::Computed | VisId::MemoEntry | VisId::MemoTable | VisId::Learning | VisId::Waves | VisId::Floor => Among::Memo,
      _ => Among::All,
    }
  }
}

/// A term: its name, the words it is found by, what it means.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Term {
  pub name: &'static str,
  /// in lower case, one form of it a word or words
  pub forms: &'static [&'static str],
  pub means: &'static str,
  /// where it is from: the document, and words that stand in it as they are here
  pub said: (&'static str, &'static str),
  pub among: Among,
}

impl Term {
  /// As the visuals' lists of terms take it.
  pub const fn pair(&self) -> (&'static str, &'static str) {
    (self.name, self.means)
  }
}

const PAPER: &str = "paper.md";

pub const TILE: Term = Term {
  name: "Tile",
  forms: &["tile", "tiles"],
  means: "A square of 64 × 64 cells, held twice: this generation and the one before. Plain cells keep the universe as the tiles that hold a live cell or lie beside one.",
  said: (PAPER, "A tile is a square of $64 \\times 64$ cells held twice"),
  among: Among::All,
};
pub const GPU_TILE: Term = Term {
  name: "GPU tile",
  forms: &["gpu tile", "gpu tiles", "tile", "tiles"],
  means: "A rectangle of 64 × 48 cells of the GPU's grid. A workgroup steps it 16 generations at a time, from the tile and the cells around it.",
  said: (PAPER, "A workgroup advances a tile of 64×48 cells"),
  among: Among::Gpu,
};
pub const BASE_TILE: Term = Term {
  name: "Base tile",
  forms: &["base tile", "base tiles", "tile", "tiles"],
  means: "The smallest square of the quadtree, its cells held as bit-planes: 8 × 8 cells for the rules of 29 and 32 states, 16 × 16 for Life-like rules.",
  said: (PAPER, "8×8 cells for rules whose form on the CPU is a compiled gate network"),
  among: Among::Memo,
};
pub const STRIP: Term = Term {
  name: "Strip",
  forms: &["strip", "strips"],
  means: "Four rows of a tile, sixteen to a tile. A generation steps a strip only if it, a strip beside it or the facing strip of a neighbouring tile changed against two generations before.",
  said: (PAPER, "a strip is stepped only if it, an adjacent strip or the facing strip of a neighbouring tile changed"),
  among: Among::All,
};
pub const FLOOR: Term = Term {
  name: "Floor",
  forms: &["floor"],
  means: "Where the recursion ends. Nothing is memoized below twice a base tile: a window of 16 × 16 cells of a 32-state rule, or 32 × 32 of a Life-like rule, is stepped by the gate network in registers.",
  said: (PAPER, "Nothing is memoized below twice a base tile"),
  among: Among::All,
};
pub const MEMO: Term = Term {
  name: "Memo",
  forms: &["memo", "memoized"],
  means: "The results of the recursion, kept with the nodes they are of. A node met again has its result by one read, however many generations it leaps.",
  said: (PAPER, "A hit is one node read"),
  among: Among::All,
};
pub const QUADTREE: Term = Term {
  name: "Quadtree",
  forms: &["quadtree"],
  means: "The universe as squares of four squares each, down to the base tiles. Squares that hold the same cells are one node, kept once.",
  said: (PAPER, "A universe's state is a hash-consed quadtree over"),
  among: Among::All,
};
pub const RECURSION: Term = Term {
  name: "Recursion",
  forms: &["recursion"],
  means: "Gosper's HashLife: a square's middle some generations on is put together from the results of smaller squares, each computed once and kept in the memo.",
  said: (PAPER, "The memo engine runs Gosper's recursion"),
  among: Among::All,
};
pub const PLAIN_CELLS: Term = Term {
  name: "Plain cells",
  forms: &["plain cells"],
  means: "An engine that steps the cells themselves, generation by generation, and leaves out what cannot have changed: strips of rows on the CPU, tiles on the GPU.",
  said: (PAPER, "where a place's surroundings equal those of one period ago, its next state is what memory already holds"),
  among: Among::All,
};
pub const EVENT: Term = Term {
  name: "Event",
  forms: &["event", "events"],
  means: "A cell whose neighbourhood changed in the generation before. For a rule without a gate network the engine evaluates those cells and no others.",
  said: (PAPER, "only cells whose neighbourhood changed in the previous one"),
  among: Among::All,
};
pub const EPOCH: Term = Term {
  name: "Epoch",
  forms: &["epoch", "epochs"],
  means: "Up to 1,024 dispatches sent to the GPU as one submission. It ends in a read of 32 bytes: the box of the tiles that changed, from which the next begins.",
  said: (PAPER, "An epoch of up to 1,024 dispatches is one submission, ending in a read of 32 bytes"),
  among: Among::All,
};
pub const DISPATCH: Term = Term {
  name: "Dispatch",
  forms: &["dispatch", "dispatches"],
  means: "One call of the GPU's kernel: every tile that is awake is stepped 16 generations by its own workgroup.",
  said: (PAPER, "64×48-cell tiles advanced 16 generations per dispatch"),
  among: Among::All,
};
pub const WORKGROUP: Term = Term {
  name: "Workgroup",
  forms: &["workgroup", "workgroups"],
  means: "The GPU's unit of work for one tile: it loads the tile with the cells around it, steps them on its own, and writes the tile back.",
  said: (PAPER, "To step a tile, a workgroup loads"),
  among: Among::All,
};
pub const LIGHT_CONE: Term = Term {
  name: "Light cone",
  forms: &["light cone", "light-cone"],
  means: "Influence spreads one cell a generation. What a dispatch can have reached lies within as many cells of the live ones as generations have passed, and nothing beyond has to be looked at.",
  said: (PAPER, "Influence spreads one cell per generation"),
  among: Among::All,
};
pub const NETWORK: Term = Term {
  name: "Gate network",
  forms: &["gate network", "gate networks", "network"],
  means: "The rule compiled to AND, OR, XOR and NOT of the bit-planes of a cell and its neighbours. Each gate combines whole words of them: one pass computes 32 cells.",
  said: (PAPER, "of AND, OR, XOR and NOT gates"),
  among: Among::All,
};
pub const GATE: Term = Term {
  name: "Gate",
  forms: &["gate", "gates"],
  means: "One AND, OR, XOR or NOT of the rule's network. Its output is a word: bit i is its value for cell i.",
  said: (PAPER, "each gate combines whole words of those planes"),
  among: Among::All,
};
pub const PLANE: Term = Term {
  name: "Bit-plane",
  forms: &["bit-plane", "bit-planes", "plane", "planes"],
  means: "One bit of every cell's state. A cell takes as many planes as its states need bits: one for Life, five for a rule of 32 states. Plane 0 is the lowest bit.",
  said: (PAPER, "A cell occupies as many bit-planes as its states need bits, one for Life and five for the 32-state rules"),
  among: Among::All,
};
pub const WORD: Term = Term {
  name: "Word",
  forms: &["word", "words"],
  means: "Thirty-two cells of one row, a bit each of one plane: a gate works on all of them at once.",
  said: (PAPER, "32 cells per `u32` operation on the GPU"),
  among: Among::All,
};
pub const VECTOR_LANE: Term = Term {
  name: "Lane",
  forms: &["lane", "lanes"],
  means: "One place of a word or of a vector register, one cell: what is computed is computed for every lane alike.",
  said: (PAPER, "one cell per lane"),
  among: Among::All,
};
pub const GPU_LANE: Term = Term {
  name: "Lane",
  forms: &["lane", "lanes"],
  means: "One word of 32 cells of one row of a workgroup's window: the work of one thread in a generation.",
  said: (PAPER, "32 columns on either side"),
  among: Among::Gpu,
};
pub const LUT: Term = Term {
  name: "Lookup table",
  forms: &["lookup table", "lut"],
  means: "The rule as one byte for every state a cell and its neighbours can be in: a step is one load a cell, fast only while the table stays in the cache.",
  said: (PAPER, "A *lookup table* (LUT) trades branches for a load addressed by the neighbourhood, fast only while the LUT stays cached"),
  among: Among::All,
};
pub const TRANSITION: Term = Term {
  name: "Transition",
  forms: &["transition", "transitions"],
  means:
    "A row of a rule's table: the states that a cell and each of its neighbours may have, and the state it then takes. The first row that holds a neighbourhood is the one taken.",
  said: (PAPER, "a row each with the states that every cell may have"),
  among: Among::All,
};
pub const VARIABLE: Term = Term {
  name: "Variable",
  forms: &["variable", "variables"],
  means: "A name in a rule's table that stands for several states. Written more than once in a transition it is bound: the same state in each of those places.",
  said: (PAPER, "variables, bound variables (occurring more than once in a transition)"),
  among: Among::All,
};
pub const RACE: Term = Term {
  name: "Race",
  forms: &["race", "races"],
  means: "The engines run at once from one state, and the first to finish has the answer. Every engine is exact, so which one wins changes the speed and nothing else.",
  said: (PAPER, "a run as a race of three exact engines, ended by the first finisher"),
  among: Among::All,
};
pub const HOLDER: Term = Term {
  name: "Holder",
  forms: &["holder", "holders"],
  means: "The engine that has the universe's state and steps it.",
  said: ("implementation.md", "whose structures hold the state"),
  among: Among::All,
};
pub const STRIDE: Term = Term {
  name: "Stride",
  forms: &["stride", "strides"],
  means: "The generations the holder runs before it looks up: long enough to be fast, short enough for a frame.",
  said: ("scheduling.md", "A stride is 2^p generations"),
  among: Among::All,
};
pub const RUN_LENGTH: Term = Term {
  name: "Run length",
  forms: &["run length", "run lengths"],
  means:
    "The generations run in one go. Which engine is the fastest depends on it: the recursion needs a long run to pay for its memo, the GPU one long enough to be worth its start.",
  said: (PAPER, "The faster kind depends on content, run length"),
  among: Among::All,
};

/// Every term. One of [`Among::All`] is what a word means where no narrower one says otherwise.
pub const TERMS: &[&Term] = &[
  &TILE,
  &GPU_TILE,
  &BASE_TILE,
  &STRIP,
  &FLOOR,
  &MEMO,
  &QUADTREE,
  &RECURSION,
  &PLAIN_CELLS,
  &EVENT,
  &EPOCH,
  &DISPATCH,
  &WORKGROUP,
  &LIGHT_CONE,
  &NETWORK,
  &GATE,
  &PLANE,
  &WORD,
  &VECTOR_LANE,
  &GPU_LANE,
  &LUT,
  &TRANSITION,
  &VARIABLE,
  &RACE,
  &HOLDER,
  &STRIDE,
  &RUN_LENGTH,
];

/// The term a form of words is, among whose words it stands.
fn named(form: &str, among: Among) -> Option<&'static Term> {
  let of = |a: Among| TERMS.iter().copied().find(|t| t.among == a && t.forms.contains(&form));
  if among == Among::All {
    of(among)
  } else {
    of(among).or_else(|| of(Among::All))
  }
}

/// The terms in a run of words, where each stands in it (in bytes), the longest form at a place:
/// "gate network" is one, not a gate and a network. Whole words only: "tiled" is none.
pub fn find(text: &str, among: Among) -> Vec<(Range<usize>, &'static Term)> {
  let low = text.to_ascii_lowercase();
  let b = low.as_bytes();
  let letter = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_alphanumeric());
  let mut out = Vec::new();
  let mut i = 0;
  while i < b.len() {
    if !b[i].is_ascii_alphabetic() || i > 0 && (letter(i - 1) || b[i - 1] == b'-') {
      i += 1;
      continue;
    }
    let mut best: Option<(usize, &'static Term)> = None;
    for f in TERMS.iter().flat_map(|t| t.forms.iter()).filter(|f| b[i..].starts_with(f.as_bytes())) {
      let end = i + f.len();
      if letter(end) || b.get(end) == Some(&b'-') && letter(end + 1) || best.is_some_and(|(e, _)| e >= end) {
        continue;
      }
      if let Some(t) = named(f, among) {
        best = Some((end, t));
      }
    }
    match best {
      Some((end, t)) => {
        out.push((i..end, t));
        i = end;
      }
      None => {
        while letter(i) || b.get(i) == Some(&b'-') {
          i += 1;
        }
      }
    }
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  fn names(text: &str, among: Among) -> Vec<(&str, &str)> {
    find(text, among).into_iter().map(|(r, t)| (&text[r], t.name)).collect()
  }

  #[test]
  fn terms_are_found_as_whole_words_the_longest_first() {
    assert_eq!(names("strips stepped, of 1,152", Among::All), [("strips", "Strip")]);
    assert_eq!(names("The gate network, a gate", Among::All), [("gate network", "Gate network"), ("gate", "Gate")]);
    assert_eq!(names("tiled striped memoless", Among::All), []);
    assert_eq!(names("light-cone regions", Among::All), [("light-cone", "Light cone")]);
    assert_eq!(names("the bit-planes · plane 2", Among::All), [("bit-planes", "Bit-plane"), ("plane", "Bit-plane")]);
    // (part of a longer word joined by a dash is none)
    assert_eq!(names("a tile-shaped hole, sub-tile", Among::All), []);
    assert_eq!(names("STRIPS CHANGED", Among::All), [("STRIPS", "Strip")]);
    // words beside letters of other scripts keep their places
    assert_eq!(names("64 × 64: a tile", Among::All), [("tile", "Tile")]);
  }

  #[test]
  fn a_word_means_what_it_means_to_the_engine_it_is_said_of() {
    assert_eq!(names("the tile", Among::All), [("tile", "Tile")]);
    assert_eq!(names("the tile", Among::Gpu), [("tile", "GPU tile")]);
    assert_eq!(names("the tile", Among::Memo), [("tile", "Base tile")]);
    assert_eq!(names("a base tile", Among::Memo), [("base tile", "Base tile")]);
    // what no narrower term says is as everyone means it
    assert_eq!(names("the race", Among::Gpu), [("race", "Race")]);
    assert_eq!(names("16 lanes", Among::Gpu)[0].1, "Lane");
    assert_eq!(find("16 lanes", Among::Gpu)[0].1, &GPU_LANE);
    assert_eq!(find("16 lanes", Among::All)[0].1, &VECTOR_LANE);
  }

  #[test]
  fn no_two_terms_claim_a_word_among_the_same() {
    for (i, a) in TERMS.iter().enumerate() {
      assert!(!a.forms.is_empty() && a.forms.iter().all(|f| f.to_ascii_lowercase() == *f), "{}", a.name);
      for b in &TERMS[i + 1..] {
        assert!(a.among != b.among || a.forms.iter().all(|f| !b.forms.contains(f)), "{} and {}", a.name, b.name);
      }
    }
  }
}
