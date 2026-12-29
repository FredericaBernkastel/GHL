//! Logic synthesis in radius-1 cellular automata: from the description of a circuit to a pattern of
//! cells that computes it.
//!
//! `README.md` says what the crate is for and gives the definitions its code follows.
//! `docs/roadmap.html`, a page to open in a browser, explains the project from its principles and
//! keeps the plan of what is built. There is no synthesis yet, but what it rests on:
//!
//! * [`Region`]: a finite set of cells with the boundaries across which it reads the plane and is
//!   read by it;
//! * [`Machine`]: a region under a rule as a finite-state machine, its transition function a copy
//!   of the rule's netlist for every cell. It is computed in a [`Logic`]: on [`Words`], for 64
//!   environments at once, or in [`Clauses`], as a formula over all of them;
//! * [`sat`]: the solver that takes the formulas.
//!
//! Patterns, their files, rules and the stepping of a universe are those of [`ghl`].

pub mod logic;
pub mod machine;
pub mod region;
pub mod sat;

pub use logic::{CellBits, Clauses, Logic, Words};
pub use machine::{Input, Machine, MachineError, State};
pub use region::{Cell, Region};
