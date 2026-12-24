# Roadmap

The programme of work of [README.md](README.md), Section 7, step by step: what each step is for,
what it starts from, what it leaves behind, and how to tell that it is done. Definitions,
propositions and section numbers are those of the README. Nothing below is built: the crate is a
stub. Every number given as something to reach is a mark, not a finding.

## Contents

1. [Aim and rules](#1-aim-and-rules)
2. [What exists](#2-what-exists)
3. [The steps](#3-the-steps)
4. [Order and dependencies](#4-order-and-dependencies)
5. [Marks and measures](#5-marks-and-measures)
6. [Open decisions](#6-open-decisions)
7. [Decisions taken](#7-decisions-taken)

## 1. Aim and rules

The aim is logic synthesis for cellular automata of radius 1, shown first on Hutton32b: from a
netlist of gates and flip-flops to a pattern of cells that computes it, with a proof, at period
1, and with less latency than the circuits made by hand. Five rules hold from the first step on.

1. **Period 1.** Circuits are built on a light-cone basis: a bit a generation on every wire, and
   a cell a generation along it. A loop with too few flip-flops is closed by a shorter layout,
   by unrolling, by interleaving or by look-ahead, never by a longer period.
2. **No cell sits idle.** Every contract records the framing of its words and their duty. Every
   layout is reported with its fill and its slack (Section 3.3).
3. **Proved, or said to be tested.** A result of this crate is a statement with a certificate
   that a second program checks, or it is labelled as evidence by test. Simulation is evidence
   by test, and it is run in GHL.
4. **Invariants in types.** A verified contract is a value that the checker alone can make, and
   a layout is made of verified tiles alone. A pattern that reaches a user of the crate has then
   passed the checks by the construction of the program, not by a test that somebody ran.
5. **A plain Rust library.** It builds on every target that the rule crates build on. It does
   not depend on GHL, whose licence (AGPL-3.0) is not that of this crate (MIT); GHL is reached
   from tests and tools outside the library.

## 2. What exists

| What | Where | What it gives |
|---|---|---|
| The rule as a netlist | [`Hutton32b.netlist`](../research/bitslice/compiled/Hutton32b.netlist) | 353 gates (AND 155, OR 97, XOR 64, NOT 37), depth 69, checked against the rule table on all 33 554 432 neighbourhoods. `Hutton32.netlist`, 344 gates, lies beside it. |
| The netlist type | [`ca-rule`](../ca-rule) | `Netlist`: its text form, and evaluation on machine words, 64 cases at once. `Table`: a Golly rule table and the next state of a neighbourhood. |
| The compiler | [`ruletable2netlist`](../ruletable2netlist) | Any rule table that Golly reads, as a netlist that is checked against the table. It holds a module for binary decision diagrams. |
| Simulation | GHL ([`ghl`](../ghl)), and `basis-probe` in the folder of the reference | Steps a pattern a generation at a time, sets cells at given generations, watches cells, and writes the states of a rectangle in every generation. |
| The reference | [component basis reference](https://fredericabernkastel.github.io/Hutton32-Computer/component-basis.html); its sources in `doc/wiki` of the repository Hutton32-Computer | 52 components of the sheet `component-basis.rle` as data (`IP`: region, ports, function, timing), with 429 experiments that GHL runs. |
| The models | `models/*.py` and `hdl/src/*.spade`, in the same folder | 51 components as synchronous logic (`Model`: inputs, registers, delay lines, logic), printed as Spade. The compiled text reproduces 339 of the experiments. |
| This crate | [`src/sat.rs`](src/sat.rs) | A solver for satisfiability by conflict-driven clause learning: deterministic, no dependencies, clauses can be added between two calls. Nothing else yet. |

## 3. The steps

Steps 1 to 7 are those of the README. Step 0 is added here: the groundwork that they share.

### Step 0. Groundwork

**Purpose.** The objects of Section 1 as code: a region as a finite-state machine.

**Work.**

- Cells, regions and patterns: a finite set of cells with its borders $`\partial^{+}D`$ and
  $`\partial^{-}D`$ for a neighbourhood, the states of its cells, and reading and writing of RLE.
- The machine $`ℳ(D,p)`$: one generation of a region from the rule's netlist, the border being
  given from outside. Evaluation is bit-sliced, as in `ca-rule`: 64 environments of one region
  in a machine word.
- A comparison with GHL, outside the library: every box of the sheet, stepped by both, cell by
  cell.
- The crate joins the suite of the rule crates in `.github/workflows/all-targets.yml`.

**Done when** the evaluator agrees with GHL on every box of the sheet over the length of its
experiments, and the crate builds on every target of the workflow.

### Step 1. Census

**Purpose.** The measured form of the observation behind Conjecture 2: which states and which
transitions the circuits made by hand use, and which they never use.

**Starts from** the 429 experiments, and from `basis-probe`, which can write the states of a
rectangle in every generation.

**Work.**

- Run every experiment with its region recorded in every generation.
- From the records, for every component and for the sheet as a whole: the set of states that
  occur, and the set of neighbourhoods that occur, each a row of the expanded table of
  $`32^5`$ rows.
- The complement: the states and the rows that no experiment reaches, and the lines of the rule
  table that never decide a cell.

**Leaves behind** a data file that the crate reads, and the estimate of Section 2 of the README
("16 to 24 of the 32 states") replaced by the count.

**Done when** one command reproduces the file from the experiments.

**Limits.** The census is of the experiments, not of the circuits: a row that no experiment
reaches may be reached by an input that nobody sent. It orders a search (step 5). It is never an
assumption of a proof.

### Step 2. Contracts

**Purpose.** The data type of the crate, and the tables of the reference in a form that a program
reads.

**Work.**

- The types of Section 1.4: convention, port with phase and allowed states, reader, contract
  (assumption and guarantee), specification (a machine: gates and flip-flops with initial
  values), and the framing of words, from which the duty follows.
- An export from the reference: region and ports from `IP`, the specification from `Model`, the
  expected streams from the experiments.
- What the reference does not state and a contract needs: the allowed states of every port, the
  reader of every output, the phases, the state at the start, the framing. The model of the
  serial adder starts "as on the sheet, the inverting cells excited and no signal in the wires";
  a contract has to say this in cells.
- Extraction: a pattern read as a graph of tiles. In Hutton32b the state of a cell names its
  kind and direction, and what a confluent cell does is decided by its neighbours, so the graph
  can be read off the cells. It gives the netlist that a pattern computes, the delay of every
  wire and with it the slack.
- The measures of every component: latency, frame, fill, duty, slack.

**Leaves behind** the contract type, a contract for every documented component, and the table of
marks of [Section 5](#5-marks-and-measures), generated and not typed.

**Done when** all 52 components load, and the specification of each contract that has a model
gives the streams that its experiments expect.

**Risks.** Some components are no stream functions in the sense of Definition 1: they write and
erase cells, or keep state that only a special signal changes. Which of them fit the definition
as it is, and what the others ask for, is a result of this step.

### Step 3. Checker

**Purpose.** Proposition 4 decided, and with it the hypothesis that Proposition 2 lacks for
Hutton32b: a verified light-cone basis.

**Work.**

- *Tiles by evaluation.* At period 1 the tiles of Hutton32b are single cells and small
  arrangements of them: a wire cell of each direction, a bend, wires that meet in one cell (OR),
  a confluent cell as AND and as fan-out, the crossing, the XNOR arrangement and with it NOT,
  the source of period 1, a stub with one pulse as one-shot. Each has a small memory, and is
  checked by evaluation as in Section 4.1.
- *Joins.* Conditions (a) to (c) of Corollary 1, decided on the cells of two placed tiles. From
  them follows a table of which tiles may lie beside which: the design rules of the composer.
- *Assembled patterns.* Extraction (step 2), joins, the timing equation and the start give the
  netlist that a pattern computes. Its equality with the specification is a question about two
  netlists, not about cells. A gate network of Hutton32b costs 353 gates a cell, for the frame
  of the serial adder about 157 000 gates a generation, which is why a pattern of that size is
  proved from its tiles and not as a whole.
- *Patterns with state.* The product circuit of Proposition 4, and a search for an inductive
  invariant: by induction over a few generations first, by stronger methods where that fails.
- *The solver.* What `src/sat.rs` lacks ([Section 7](#7-decisions-taken)): solving under
  assumptions, with the failed ones reported; a log of the learnt clauses, which is a refutation
  that a second program checks; and formulas written in the DIMACS form, so that a hard one can
  be given to any other solver without linking it.
- *Certificates.* A file with the tiles, their ports and delays, the statements and the data of
  their proofs, and `certify`, a second and small program that checks such a file without the
  code that wrote it.
- *The scheme* for rules with directed wires, written down: the argument from the statements
  about tiles to (B1) to (B4). The element that shifts the parity is at hand: in Hutton32b a
  confluent cell between two wire cells adds one generation.

**Leaves behind** the certificate of Section 5.2 for Hutton32b, and for every component of the
reference one of three verdicts: proved against its contract, refuted with a stream that GHL
reproduces, or open with the reason.

**Done when** `certify` accepts the certificate of Hutton32b, and the gates, the half adder and
the serial adder are proved.

**Risks.** The speed of the solver on formulas of this size, which has not been measured.
The size of the product circuit for patterns with state, which is not known before it is tried.

### Step 4. Composer

**Purpose.** Conjecture 1 as a program: from a netlist to a pattern at period 1, with its proof.

**Work.**

- *Netlist in.* The specification of step 2, mapped onto the gates of the basis: AND, XNOR, NOT,
  and OR where wires meet.
- *Loops.* Every cycle with its ratio of latency to flip-flops (Section 3.2). The caller chooses
  unrolling, interleaving or look-ahead. Without a choice the composer stops and names the loop
  and its ratio; it does not lengthen the period.
- *Placement and routing, first version.* A construction in rows and channels that always ends
  for a netlist without a cycle: existence before quality.
- *Timing.* Potentials from the difference constraints, with the parity of every wire; then the
  linear program for the least slack (Section 3.3).
- *Start.* Wires filled from a past of the initial state, sources and one-shots placed.
- *Proof.* The composer writes the certificate of its layout: tiles, joins, timing, start.
  `certify` checks it.
- *Second version.* Quality: exact layouts for small netlists as in (S1) of Section 4.3, and
  compaction by windows (step 5).
- *In GHL.* The experiments of the reference for the same component, run on the new pattern.

**Targets**, each built, certified and run:

1. the half adder, against 16 generations in 9 × 5 cells;
2. the 8-bit serial adder with the structure of the sheet, a chain of eight half adders, laid
   out anew, against 157 generations in 37 × 12 cells;
3. a full adder with its carry in a loop, interleaved;
4. the same with the carry by look-ahead.

**Done when** the four are built and the table of measures stands beside the marks. The aim is
met when an adder has less latency than 157 generations at a duty that is not lower. If none
has, the table says by how much, and the loop or the wire that costs it.

**Risks.** Congestion of the channels. The rules of step 3 on what may lie beside what, which
decide how dense a layout can be.

### Step 5. Search below the basis

**Purpose.** Conjecture 2 where it can be decided: patterns found by search among all 32 states,
and proofs that none better exists within stated bounds.

**Work.**

- *Encoding.* A cell is 5 Boolean variables, a generation of a region is a copy of the netlist
  of the rule for each cell, and a contract is a set of clauses over some generations.
- *The loop* of (S2): propose a pattern that is right on the inputs collected so far, check it
  with step 3, add the counterexample.
- *Reductions.* The symmetries of the rule: the table declares none, so the permutations of
  states that go with a rotation or a reflection have to be found on the netlist. The states of
  the census first, all 32 after.
- *Test.* The known tiles, found again from their contracts alone: bend, crossing, AND, XNOR.
- *Targets.* Gates with less latency or a smaller frame than those of the sheet
  ([Section 5](#5-marks-and-measures)), then windows of the serial adder.
- *Optimality.* The refutations for the smaller regions and the shorter latencies, kept as
  files, with the bounds of Proposition 5 as the floor.

**Done when** the test passes, and every gate of the table of marks has either a better pattern
or a refutation within bounds that are stated: a largest region and a least latency.

**Risks.** The loop may need more counterexamples than the solver bears, and a solver
without inprocessing may be the first thing to give ([Section 7](#7-decisions-taken)). The
first sizes,
$`32^9`$ patterns on 3 × 3 cells and $`32^{16}`$ on 4 × 4, say where it will be felt.

### Step 6. Rediscovery

**Purpose.** A basis without one made by hand: the stages of Section 5.5 on Hutton32b, with the
sheet as the answer to compare with and not as an input.

**Starts from** the netlist of the rule, the scheme of step 3 and bounds on the patterns.

**Work.**

- *Stage 1, the signal.* The pairs of states that pass the conditions of a wire, for each
  direction, found by going through the table. The four pairs of ordinary transmission states
  of the reference are the answer to compare with; what else passes is a finding.
- *Stage 2, the tiles.* Step 5 with the contracts that the scheme names.
- *Stage 3.* Assembly and certificate, as in step 3.
- *Comparison.* Which tiles are those of the sheet, which are others, and what each stage cost.

**Done when** Hutton32b has a certificate that was found from netlist, scheme and bounds alone,
or the stage at which the search stops is named with its cost.

### Step 7. Other rules

**Purpose.** Conjecture 3 beyond one rule.

**Work.**

- Hutton32 first: the same family, and its netlist exists.
- Other rules with a table that Golly reads, compiled by `ruletable2netlist`.
- A second scheme, for rules whose signals travel through empty space: stage 1 is then a search
  for patterns that move.
- What a search without a result says, and what it does not: within its bounds there is no
  certificate, and beyond them nothing is known (Section 5.1).

**Done when** one rule other than Hutton32b has a certificate, and one failure is written down
with its bounds.

## 4. Order and dependencies

Each step gives a result that stands without the later ones. The sizes are estimates.

| Step | Needs | Can run beside | Size |
|---|---|---|---|
| 0. Groundwork | nothing | 1 | small |
| 1. Census | the reference, GHL | 0, 2 | small |
| 2. Contracts | 0 | 1 | medium |
| 3. Checker | 0, 2 | | large |
| 4. Composer | 3: tiles, joins, certificates | 5 | large |
| 5. Search below the basis | 3 | 4 | large, with an open end |
| 6. Rediscovery | 5 | | open |
| 7. Other rules | 6 | | open |

The shortest way to a first proof is step 0, the types of step 2, and the tiles of step 3. The
shortest way to a first synthesised circuit adds the joins and certificates of step 3 and the
first version of step 4.

## 5. Marks and measures

The marks are the circuits of the reference. Latency, distance of the ports and frame are as the
reference gives them; the last column is the difference of the first two.

| Circuit | Latency | Ports apart | Latency beyond a wire | Frame |
|---|---|---|---|---|
| OR | 3 | 3 | 0 | 1 × 3 |
| AND | 4 | 3 | 1 | 1 × 3 |
| XNOR | 4 | 3 | 1 | 3 × 3 |
| NOT | 7 | 4 | 3 | 3 × 3 |
| XOR | 10 | 6 | 4 | 6 × 3 |
| NAND | 11 | 7 | 4 | 5 × 3 |
| Half adder | 16 | | | 9 × 5 |
| 8-bit serial adder | 157 | | | 37 × 12 |

The reference tests the serial adder with a word of 8 bits every 12 generations.

Every pattern that the crate makes is reported with the same measures:

- *latency*, in generations;
- *frame*, and the number of its cells that are off the ground: the *fill*;
- *duty* of every port: the bits of words that it carries, divided by the generations;
- *slack*: for every wire its delay less the distance between its ends, and the sum;
- *proof*: certified, tested, or open.

Fill, duty and slack of the circuits of the reference are not known yet. Step 2 measures them.

## 6. Open decisions

1. **The exchange with the reference.** The components are Python data in another repository.
   The format of the exported contracts, and the repository in which the files live.
2. **GHL in tests.** A harness outside the library, such as `basis-probe`, or a crate for tests
   alone.
3. **The front end.** The form in which a netlist enters: the export of the reference's models
   first; a netlist format of an HDL tool after.
4. **Framing.** How a contract states which slots carry bits of words. Duty and interleaving
   both depend on it.
5. **The interface to GHL-UI.** Which values the crate hands over: patterns with their
   contracts and ports. Not before step 4.

## 7. Decisions taken

### The solver

Steps 3 and 5 need a solver for satisfiability whose refutations can be checked again. The
choice was between a library and a solver that the author of this workspace had written for
another project. The libraries below were looked at on 2026-12-24, in their records on
crates.io and in their own descriptions.

| Solver | Last release | Licence | Dependencies | Clauses between calls | Assumptions | Refutations |
|---|---|---|---|---|---|---|
| The author's, now [`src/sat.rs`](src/sat.rs) | | that of this crate | none | yes | not yet | not yet |
| `batsat` 0.6.0 | 2025-01-20 | MIT | 1 | yes | yes, with the failed ones | DRAT |
| `crabsat` 0.1.3 | 2026-11-02, the first on 2026-10-13 | MIT | none without its default features | yes | yes, with the failed ones | DRAT |
| `varisat` 0.2.2 | 2020-09-09 | MIT or Apache-2.0 | 15 | yes | yes, with the failed ones | a format of its own, with a checker |
| `splr` 0.19.0 | 2026-08-22 | MPL-2.0 | 1 | no, since 0.18 | no | DRAT |

Solvers that are reached through bindings, CaDiCaL, Kissat, MiniSat and CryptoMiniSat among
them, need a compiler for C or C++ and are no plain Rust (rule 5 of
[Section 1](#1-aim-and-rules)).

**Taken: the author's solver, copied into the crate.** The reasons:

- The crates of this workspace that a user interface builds on have no dependency outside it.
- It is deterministic, about 800 lines without its tests, and its search can be instrumented:
  to decide the cells of a pattern before anything else, for instance.
- No answer of a solver is taken on trust here. A model is checked by evaluating it and a
  refutation by `certify`, so the standing of a solver matters less than control over it.
- What it lacks is small, because it does no inprocessing: every clause that it learns follows
  from the earlier ones by unit propagation, so the log of these clauses is a refutation in the
  DRAT form as it stands. Assumptions are decisions made first.

**What is not known** is its speed on the formulas of steps 3 and 5. `crabsat` describes itself
as following the design of Kissat, with inprocessing, and `batsat` as descended from a
reimplementation of MiniSat; either may be much faster on large formulas. Two ways stay open,
and neither changes the crate as it is built by default: a formula written in the DIMACS form
goes to any solver outside, and a library can be put behind a feature of the crate. `crabsat` and
`batsat` are the candidates: both are plain Rust under the MIT licence. Step 5 measures before
either is taken.
