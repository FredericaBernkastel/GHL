# Roadmap

The programme of work of [README.md](README.md), Section IX, set out in full: the steps, what each
starts from and leaves behind, the targets at scale, and for every aim of Section VIII the research
that would reach it. Definitions, propositions and section numbers are those of the README. Almost
nothing below is built: the crate holds a solver and nothing else. Every number given as something
to reach is a mark, not a finding, and every hypothesis is marked as one.

![Roadmap: three horizons](roadmap.svg)

The figure is drawn by `research/tools/roadmap_fig.py` from the tables of this document: the steps
in their two versions from [Section 3](#3-three-horizons), what each step needs and when each track
can begin from [Section 8](#8-order-and-dependencies), the ladders from [Section
5](#5-targets-at-scale), and the units from [Section 10](#10-results-and-their-publication). The
script types no label and no edge, and it stops where a table and a heading of the document differ.

## Contents

1. [Aim and rules](#1-aim-and-rules)
2. [What exists](#2-what-exists)
3. [Three horizons](#3-three-horizons)
4. [The steps](#4-the-steps)
5. [Targets at scale](#5-targets-at-scale)
6. [Research tracks](#6-research-tracks)
7. [Directions without an end](#7-directions-without-an-end)
8. [Order and dependencies](#8-order-and-dependencies)
9. [Marks and measures](#9-marks-and-measures)
10. [Results and their publication](#10-results-and-their-publication)
11. [Open decisions](#11-open-decisions)
12. [Settled decisions](#12-settled-decisions)

## 1. Aim and rules

The aim is logic synthesis for cellular automata of radius 1, shown first on Hutton32b: from a
netlist of gates and flip-flops to a pattern of cells that computes it, with a proof, at period 1,
and with less latency than the circuits made by hand. The scope is a whole flow, with the main
stages that the design of circuits knows and a proof for each (Section VII of the README). The
standard is that of work to be published: ahead of what the sources read report, and open at the
end, in [the tracks of Section 6](#6-research-tracks), which these sources do not answer.

The work is laid out in three horizons ([Section 3](#3-three-horizons)): a first proved circuit, a
flow that scales, and results that answer the aims. The first is a proof of concept. It is where the
work starts and not what it is for.

Eight rules hold from the first step on.

1. **Period 1.** Circuits are built on a light-cone basis: a bit a generation on every wire, and a
   cell a generation along it. A loop with too few flip-flops is closed by a shorter layout, by
   unrolling, by interleaving, by look-ahead or by Shannon decomposition, never by a longer period.
   This holds for Hutton32b and for every rule with a light-cone basis. In other rules the period is
   a cost, and relaxed synchronisation trades it against padding (step 7).
2. **No cell sits idle.** Every contract records the framing of its words and their duty. Every
   layout is reported with its fill and its padding (Section IV-C).
3. **Proved, or said to be tested.** A result of this crate is a statement with a certificate that a
   second program checks, or it is labelled as evidence by test. Simulation is evidence by test, and
   it is run in GHL.
4. **Invariants in types.** A verified contract is a value that the checker alone can make, and a
   layout is made of verified tiles alone. A pattern that reaches a user of the crate has then
   passed the checks by the construction of the program, not by a test that somebody ran.
5. **Plain Rust, on GHL.** The crate depends on [`ghl`](../ghl), built without its GPU engines, and
   takes from it what GHL already has: patterns and their files, rules, and the stepping of a
   universe. It holds no simulator and no reader of pattern files of its own. It builds on every
   target GHL builds on, and no dependency needs a compiler for another language. Its licence is
   GHL's, AGPL-3.0 ([Section 12](#12-settled-decisions)).
6. **Fit to publish.** Every number is reproduced by one command from a clean checkout, with the
   machine, the time and the exact source in its record. What failed is kept beside what worked. A
   claim of being first is made only after the literature has been searched for it again.
7. **Standard terms.** Where the design of circuits has a name for a thing, that name is used. A
   term of this project is defined where it first appears.
8. **Both answers count.** A question of this programme is answered by a pattern or a theorem, or by
   a refutation within bounds that are stated. A search that is given up is reported with what it
   covered. A hypothesis that falls is a result.

## 2. What exists

| What | Where | What it gives |
|---|---|---|
| The rule as a netlist | [`hutton32b.netlist`](../ghl/src/rule/generated/hutton32b.netlist), which GHL carries | 317 gates (AND 133, OR 91, XOR 60, NOT 33), depth 55, checked against the rule table on all 33 554 432 neighbourhoods. `hutton32.netlist`, 342 gates, lies beside it. |
| The netlist type | [`ca-rule`](../ca-rule) | `Netlist`: its text form, and evaluation on machine words, 64 cases at once. `Table`: a Golly rule table and the next state of a neighbourhood. |
| The compiler | [`ruletable2netlist`](../ruletable2netlist) | Any rule table that Golly reads, as a netlist that is checked against the table. It holds a module for binary decision diagrams. |
| Patterns and simulation | GHL ([`ghl`](../ghl)), a library; `basis-probe`, in the folder of the reference, is built on it | Patterns as grids and as macrocells, read from Golly's RLE and macrocell files, packed ones included, and written to them. Rules by name or from a file. A universe stepped by any number of generations, where cells are set and rectangles read. `basis-probe` sets cells at given generations, watches cells, and writes the states of a rectangle in every generation. |
| The reference | [component basis reference](https://fredericabernkastel.github.io/Hutton32-Computer/component-basis.html); its sources in `doc/wiki` of the repository Hutton32-Computer | 52 components of the sheet `component-basis.rle` as data (`IP`: region, ports, function, timing), with 429 experiments that GHL runs. |
| The models | `models/*.py` and `hdl/src/*.spade`, in the same folder | 51 components as synchronous logic (`Model`: inputs, registers, delay lines, logic), printed as Spade. The compiled text reproduces 339 of the experiments. |
| Systems made by hand | the repository Hutton32-Computer, beside the sheet | An 8-bit decimal counter with a seven-segment output, a converter from binary to decimal digits, displays of 16 × 16 and of 32 × 32 points, the second with a serial interface, a read-only memory with its address decoder, a demultiplexer. They are patterns without contracts or models, and nothing of them is measured here yet. |
| The statements | [README.md](README.md) | Definitions 1 to 5, Lemma 1, Corollary 1 and Propositions 1 to 8, with proofs or outlines of proofs written by hand. No machine has checked one of them. |
| The literature | [research/literature.md](research/literature.md) | A review of 228 references on the seven aims, with how each was read, and lists of what is left to read. |
| The proofs of the code | [`tools/lean_proofs.py`](../tools/lean_proofs.py) and [`tools/lean_coverage.py`](../tools/lean_coverage.py), with [their page](../tools/lean-coverage/README.md) | The first runs hax and Lean and lists every contract with its theorem and what the theorem rests on. The second counts from that listing the Lean coverage: the share of the lines of the workspace's Rust functions that is proved. Two functions of `ca-rule` are. |
| Regions and machines | [`src/region.rs`](src/region.rs), [`src/machine.rs`](src/machine.rs), [`src/logic.rs`](src/logic.rs) | The machine $`ℳ(D,p)`$ of a region of any shape, under any rule with a netlist: on machine words, for 64 environments at once, and as clauses, for all of them. A test holds it against GHL on the 429 experiments of the reference and on the 24 boxes of the sheet. |
| The solver | [`src/sat.rs`](src/sat.rs) | Satisfiability by conflict-driven clause learning: deterministic, no dependencies, clauses can be added between two calls. |

## 3. Three horizons

| Horizon | What is built | What is known at its end |
|---|---|---|
| 1. A proved circuit | The first versions of steps 0 to 4: a verified basis of Hutton32b, and the serial adder of the reference synthesised from its model, certified, and measured against the 157 generations made by hand. | That contracts, a checker and a first flow fit together on one circuit of one rule, and by how much the flow beats or misses the hand. |
| 2. A flow that scales | Every step at scale: the systems of [Section 5](#5-targets-at-scale), up to a processor; a certificate from every pass; the library as an atlas; a second and a third rule; the crate released with its data. | What the flow costs and what it gives on designs of thousands of gates, beside systems made by hand and beside a flow of tiles on a grid. |
| 3. Results | The tracks of [Section 6](#6-research-tracks), one for each aim of Section VIII of the README. | For every aim an answer or a bound: a theorem, an algorithm with its guarantee, or a set of data with its certificates, each fit to publish ([Section 10](#10-results-and-their-publication)). |

Horizon 1 is a proof of concept. It reaches none of the seven aims: one circuit says nothing of a
flow, and a flow that has run once has proved one layout and no stage. Horizons 2 and 3 are the
programme. They do not wait for one another and not all of them wait for horizon 1: a track starts
when the steps that it needs have their first versions, and two of them need nothing but the netlist
of a rule ([Section 8](#8-order-and-dependencies)). Beyond the three horizons lie directions that
have no end to reach ([Section 7](#7-directions-without-an-end)).

The steps across the first two horizons, a line each; [Section 4](#4-the-steps) has them in full.
The last column is the state of each step on 2026-12-28: not begun, begun, first version, or at
scale, with a word on what there is. It is changed by hand when a step changes its state, and the
figure follows it.

| Step | First version | At scale | State |
|---|---|---|---|
| 0. Groundwork | A region as a machine, in step with GHL on the sheet | Any rule; a layout of a million cells | begun: CI to run |
| 1. Census | The states and rows that the sheet uses | What synthesis adds; the rows that are free | not begun |
| 2. Contracts | A contract for each of the 52 components | A calculus of contracts; the counter as a tree | not begun |
| 3. Checker | A verified basis of Hutton32b, and `certify` | Proof by parts; the trusted base; faults caught | begun: the solver |
| 4. The flow | The serial adder synthesised and certified | Systems up to a processor, each with its bound | not begun |
| 5. Search below the basis | Gates bettered, or proved least within bounds | The atlas of two and of three inputs | not begun |
| 6. Rediscovery | The basis found from netlist and scheme alone | Two further rules; less given to the search | not begun |
| 7. Other rules | One more rule certified; one failure with its bounds | A collection in tiers; a whole class gone through | not begun |
| 8. Benchmarks and results | Every number rebuilt by one command | The tiers; three comparisons; a bound by every number | not begun |

## 4. The steps

Steps 1 to 8 are those of the README. Step 0 is added here: the groundwork that they share. Every
step is given in its first version, which belongs to horizon 1, and at scale, which belongs to
horizon 2.

### Step 0. Groundwork

**Purpose.** The objects of Section III as code: a region as a finite-state machine. Patterns, their
files and the stepping of a universe are GHL's and are not built again (rule 5).

**First version.**

- *From GHL, as it is:* a pattern as a grid of cells, read and written as RLE; the rule by its name;
  the universe that steps a pattern, where cells are set and rectangles read.
- *Regions* ([`src/region.rs`](src/region.rs)). A finite set of cells, with its borders
  $`\partial^{+}D`$ and $`\partial^{-}D`$ for a neighbourhood.
- *The machine $`ℳ(D,p)`$* ([`src/machine.rs`](src/machine.rs)): one generation of a region from
  the rule's netlist, the border being given from outside. One walk over the netlist does two things
  ([`src/logic.rs`](src/logic.rs)). On machine words, as in `ca-rule`, it steps 64 environments of
  one region at once. On literals of the solver it writes the clauses that are the formulas of steps
  3 and 5. What is constant in a region, its ground above all, adds no clause. GHL gives the first
  and not the second: its stepper of plain cells (`Leaf`, on a `PlaneGrid`) can step many
  environments of a rectangle side by side, each in a ring of border cells that the caller writes
  before every generation, but it returns cells and no clauses.
- *A test against GHL* ([`tests/component_basis.rs`](tests/component_basis.rs)): the 429 experiments
  of the reference over their whole length, on the whole of what each of them loads and on the
  component alone, and the 24 boxes of the sheet as they are drawn over 256 generations. Both step
  the region, the machine takes its border from GHL's run, and the states are compared cell by cell.
  The experiments are data of the test, written by
  [`research/tools/basis_experiments.py`](research/tools/basis_experiments.py) from the sources of
  the reference.
- The crate, and with it GHL without its GPU engines, is in the suites of
  `.github/workflows/all-targets.yml` on the targets GHL builds on. Today that is x86-64 alone
  ([Section 12](#12-settled-decisions)).
- *The proof build* ([`tools/lean_proofs.py`](../tools/lean_proofs.py), which
  `.github/workflows/proofs.yml` runs): hax and Lean on every crate that has a `hax.toml`, and a
  listing of every contract with its theorem and the axioms that the theorem rests on. The count of
  the Lean coverage reads that listing ([Section 12](#the-proofs-of-the-rust-code)). `ca-rule` is in
  it with two contracts, both proved: a cell of a neighbourhood lies within distance 1 of the centre
  (`Pos::offset`), and a state is coded in as many bits as the last state has (`bits_for`).

**At scale.**

- *Two levels of evaluation.* A layout of a million cells is stepped as cells by GHL and as a
  netlist of tiles by the crate, and the two are compared port by port. The crate steps no large
  region cell by cell.
- *Any rule.* Regions, borders, symmetries and fronts for every rule that `ca-rule` holds, so that
  steps 6 and 7 need no groundwork of their own.
- *Files.* GHL writes the patterns, in the formats Golly reads, large ones as macrocells. The
  contract of a pattern lies in a file beside it and not in its comments.

**Done when** the machine agrees with GHL on every box of the sheet over the length of its
experiments, the workflow tests the crate on every target GHL builds on, and the proof build has
checked a first contract of `ca-rule`. The first and the last hold on the machine of development;
what is left is a run of the two workflows on GitHub. **Full when** the same holds for a second rule
and for a layout of a million cells, GHL builds on every target of the rule crates, and `ca-rule` is
proved whole.

### Step 1. Census

**Purpose.** The measured form of the observation behind Conjecture 2: which states and which
transitions the circuits made by hand use, and which they never use.

**Starts from** the 429 experiments, and from `basis-probe`, which can write the states of a
rectangle in every generation.

**First version.**

- Run every experiment with its region recorded in every generation.
- From the records, for every component and for the sheet as a whole: the set of states that occur,
  and the set of neighbourhoods that occur, each a row of the expanded table of $`32^5`$ rows.
- The complement: the states and the rows that no experiment reaches, and the lines of the rule
  table that never decide a cell.

**At scale.**

- The census of the systems made by hand ([Section 2](#2-what-exists)), run as their authors run
  them.
- The census of what the crate makes: for every cell of the atlas (step 5) and every synthesised
  circuit, the rows that it needs and that no circuit made by hand uses. This is the measure of what
  a search over all 32 states adds.
- The rows that nothing uses at all. They are free: a change of the rule on them breaks no known
  circuit ([Section 7](#7-directions-without-an-end)).
- For other rules, the census of the patterns that their literature and the collections of Golly
  hold.

**Leaves behind** a data file that the crate reads, and the estimate of Section I of the README ("16
to 24 of the 32 states") replaced by the count.

**Done when** one command reproduces the file from the experiments.

**Limits.** The census is of the experiments, not of the circuits: a row that no experiment reaches
may be reached by an input that nobody sent. It orders a search (step 5). It is never an assumption
of a proof.

### Step 2. Contracts

**Purpose.** The data type of the crate, and the tables of the reference in a form that a program
reads.

**First version.**

- The types of Section III-D: convention, port with phase and allowed states, reader, contract
  (assumption and guarantee), specification (a machine: gates and flip-flops with initial values),
  and the framing of words, from which the duty follows.
- An export from the reference: region and ports from `IP`, the specification from `Model`, the
  expected streams from the experiments.
- What the reference does not state and a contract needs: the allowed states of every port, the
  reader of every output, the phases, the state at the start, the framing. The model of the serial
  adder starts "as on the sheet, the inverting cells excited and no signal in the wires"; a contract
  has to say this in cells.
- Extraction: a pattern read as a graph of tiles. In Hutton32b the state of a cell names its kind
  and direction, and what a confluent cell does is decided by its neighbours, so the graph can be
  read off the cells. It gives the netlist that a pattern computes, the delay of every wire and with
  it the padding.
- The measures of every component: latency, frame, fill, duty, padding.

**At scale.**

- *Contracts beyond Definition 1.* Components that write and erase cells, components whose state a
  special signal changes, and outputs that are right in a window of their slots (Proposition 8).
  Each kind needs a definition before it has a contract. The definitions are work of tracks 5 and 7
  ([Section 6](#6-research-tracks)).
- *A calculus of contracts.* Refinement: when one contract may stand in the place of another,
  decided for contracts given by finite automata. Abstraction: components that are joined, seen as
  one component with one contract. Without the two a system of a thousand components has no contract
  that a person can read, and no proof that follows its structure.
- *Hierarchy.* The systems made by hand as trees of components with a contract at every level: the
  counter, the memory, the displays. Extraction gives the trees; models in an HDL have to be
  written.
- *A text form* of contracts with a grammar and a version, which other tools write and read.

**Leaves behind** the contract type, a contract for every documented component, and the table of
marks of [Section 9](#9-marks-and-measures), generated and not typed.

**Done when** all 52 components load, and the specification of each contract that has a model gives
the streams that its experiments expect. **Full when** the counter made by hand has a contract at
every level of its tree.

**Risks.** Some components are no stream functions in the sense of Definition 1: they write and
erase cells, or keep state that only a special signal changes. Which of them fit the definition as
it is, and what the others ask for, is a result of this step.

### Step 3. Checker

**Purpose.** Proposition 4 decided, and with it the hypothesis that Proposition 2 lacks for
Hutton32b: a verified light-cone basis.

**First version.**

- *Tiles by evaluation.* At period 1 the tiles of Hutton32b are single cells and small arrangements
  of them: a wire cell of each direction, a bend, wires that meet in one cell (OR), a confluent cell
  as AND and as fan-out, the crossing, the XNOR arrangement and with it NOT, the source of period 1,
  a stub with one pulse as one-shot. Each has a small memory, and is checked by evaluation as in
  Section V-A.
- *Unit wires.* The three statements on which Section VII-C of the README rests for Hutton32b: a
  bend takes no more than a straight cell of wire, a crossing passes each signal on in one
  generation, and a confluent cell in a wire adds one. With every tile its excess, for each input
  and each way of turning it toward a front.
- *Joins.* Conditions (a) to (c) of Corollary 1, decided on the cells of two placed tiles. From them
  follows a table of which tiles may lie beside which: the design rules of placement and routing
  (step 4d).
- *Assembled patterns.* Extraction (step 2), joins, the timing equation and the start give the
  netlist that a pattern computes. Its equality with the specification is a question about two
  netlists, not about cells. A gate network of Hutton32b costs 317 gates a cell, for the frame of
  the serial adder about 141 000 gates a generation, which is why a pattern of that size is proved
  from its tiles and not as a whole.
- *Patterns with state.* The product circuit of Proposition 4, and a search for an inductive
  invariant: by induction over a few generations first, by stronger methods where that fails.
- *The solver.* What `src/sat.rs` lacks ([Section 12](#12-settled-decisions)): solving under
  assumptions, with the failed ones reported; a log of the learnt clauses, which is a refutation
  that a second program checks; and formulas written in the DIMACS form, so that a hard one can be
  given to any other solver without linking it.
- *Certificates.* A file with the tiles, their ports and delays, the statements and the data of
  their proofs, and `certify`, a second and small program that checks such a file without the code
  that wrote it.
- *The scheme* for rules with directed wires, written down: the argument from the statements about
  tiles to (B1) to (B4). The element that shifts the parity is at hand: in Hutton32b a confluent
  cell between two wire cells adds one generation.

**At scale.**

- *Proof by parts.* A layout is proved from its tiles, joins, timing and start, and a system from
  the contracts of its components (step 2). The cost of a proof then grows with the netlist and not
  with the cells, and a component that is used a hundred times is proved once.
- *Invariants.* For patterns with state where induction over a few generations fails:
  property-directed reachability on the product circuit of Proposition 4, written for this crate, or
  the circuit written in a format that model checkers of hardware read, with the invariant that
  comes back checked here.
- *The trusted base,* stated and measured in lines: the netlist of the rule, the definitions of
  Section III as `certify` reads them, and `certify`.
- *Faults.* Every pass and every certificate is changed on purpose, one fault at a time, and
  `certify` has to reject each. The checker is tested as hard as what it checks.
- *Mechanisation,* in Lean 4, is the open end of this step: track 1.

**Leaves behind** the certificate of Section VI-B for Hutton32b, and for every component of the
reference one of three verdicts: proved against its contract, refuted with a stream that GHL
reproduces, or open with the reason.

**Done when** `certify` accepts the certificate of Hutton32b, and the gates, the half adder and the
serial adder are proved. **Full when** every component of the sheet has its verdict, and no fault
that is put in passes `certify`.

**Risks.** The speed of the solver on formulas of this size, which has not been measured. The size
of the product circuit for patterns with state, which is not known before it is tried.

### Step 4. The flow

**Purpose.** Conjecture 1 as a program: from a netlist to a pattern at period 1, with a proof for
every stage. The stages are those of Section VII of the README. Each is a pass with a certificate:
what went in, what came out, and a proof that the two agree, which `certify` checks.

At scale the flow takes netlists of thousands of gates, chooses by cost what its first version
leaves to the caller, and gives with every result a bound from below and the gap to it.

#### 4a. Logic optimisation (Section VII-A)

- *The internal form.* A graph of AND, XNOR and OR with flip-flops and their initial values, every
  edge with its polarity, as a first candidate: the latencies that step 5 finds for each function
  decide. It is read from the specification of step 2.
- *The passes.* Sharing of equal structure, rewriting of small cuts, balancing for depth,
  resubstitution with the don't-cares of a window, merging of equal signals by simulation and
  satisfiability, merging of sequentially equal signals by induction, and the choice of polarities.
  The passes of `ruletable2netlist` for the netlist of a rule are where this starts.
- *The cost.* The latency of the deepest path, counted in the latencies of the tiles of the library,
  then the number of gates of each kind.
- *The certificate of a pass.* The two netlists and a refutation of their difference; for a
  sequential pass, the invariant as well.
- *At scale.* Optimisation under the states that the machine can reach. Restructuring for excess:
  among forms of equal function, the one whose lags need the fewest delay elements (track 5). Forms
  of equal function kept side by side, for mapping to choose among.

**Done when** every pass leaves a certificate that `certify` accepts on the benchmarks of step 8,
with depth and gates reported before and after.

#### 4b. Mapping (Section VII-B)

- *The library.* For each proved tile its frame, the cells of its ports, its latency, for each input
  where the inputs do not share a phase, its excess for each input and each orientation (Section
  VII-C), and its state at the start, in one format with the contracts of step 2.
- *Covering by cuts.* The function of a cut is matched against the library, with every inversion
  counted at its cost.
- *The cost.* The time of arrival first, then the padding: the differences between the times at
  which the inputs of a gate arrive. For a monotone layout the two are the lag of the outputs and
  the number of delay elements, and both are known when the cover is.
- *The database* of exact results from step 5, for functions of few inputs.
- *At scale.* The orientation of a cell chosen with the cell. The cells of the atlas, and exact
  layouts of small netlists (S1), as cells of the library. A cover of least lag: covering by cuts
  gives the least depth for lookup tables in polynomial time (Section VII-B), and whether it gives
  the least lag for cells with an excess for each input and each orientation is to be shown.

**Done when** the netlist of the serial adder is covered once with the tiles of the sheet alone and
once with those of step 5, and the two covers are compared.

#### 4c. Timing and loops (Sections VII-C to VII-E)

- Times of arrival, and the iteration bound of every loop.
- *Lags.* For the netlist without the edges that close its loops: the lag of every node and the
  delay elements of every edge, by Proposition 7, before anything is placed.
- *Loops.* The caller chooses unrolling, interleaving, look-ahead or Shannon decomposition, alone or
  together. Without a choice the flow stops and names the loop and its bound. It does not lengthen
  the period.
- *Rate and area.* Unfolding to several wires where more than a bit a generation is asked. Folding
  where slots are idle.
- *The start.* Wires filled from a past of the initial state; sources and one-shots placed.
- *Potentials* from the difference constraints, with the parity of every wire; then the linear
  program for the least padding (Section IV-C). This is the timing of the wires that run back and of
  layouts that are not monotone.
- *At scale.* The flow chooses the treatment of every loop itself, by cost under the constraints
  that are given: a bound on latency, a bound on cells, the number of streams that the design
  offers. It says what it chose and what the other ways would have cost. Framing: the words placed
  in their slots for the highest duty that the loops allow. Interleaving as a scheduler: which
  stream runs in which slot of which loop.

**Done when** every loop of every benchmark is reported with its bound and with the way in which it
was closed.

#### 4d. Placement and routing (Section VII-F)

- *First version.* A monotone layout (Section VII-C), built in topological order by a construction
  that always ends for a netlist without a cycle: existence before quality. Its timing is that of
  step 4c, and none of it is left to the router. The edges that close loops are routed back
  afterwards.
- *Second version.* The search over partial layouts, the cheapest first, with the front of the
  outputs as the cost. Compaction after it: gates moved against the flow and routed anew, cuts of
  excess wire removed, neither with a change to the timing. For layouts that are not monotone,
  placement by annealing over latency, padding and frame, and routing by negotiation, with routes of
  prescribed length and parity and detours where the plane is free. The two kinds of layout are
  compared on the benchmarks. Trees of fan-out. Components with a contract placed as wholes.
- *Small cases exactly*, as in (S1) of Section V-C, and compaction by windows (step 5). The routing
  of a window exactly, by the conflicts between candidate paths, with a refutation where there is
  none. For the benchmarks small enough, the least latency among monotone layouts beside the least
  among all: the price of the discipline.
- *The design rules* of step 3 decide what may lie beside what.
- *The certificate of a layout:* tiles, joins, timing, start.
- *At scale.* Hierarchy: a component is laid out and proved once and placed as a whole, and a system
  is laid out from the top. Change: when a part of the netlist changes, its window is laid out and
  proved again and the rest stands. Size: layouts of millions of cells, with constructions whose
  time grows little faster than the layout. Bounds: every layout comes with a bound from below on
  its latency, from Proposition 5 (a) and from the lags, and on its frame, and with the gap to each
  (track 4).

**Done when** the second version gives less latency or a smaller frame than the first on every
benchmark, or the benchmarks on which it does not are named.

#### 4e. Arithmetic (Section VII-G)

- Serial operators as generators of netlists: adders with the carry unrolled, interleaved, by
  look-ahead and by Shannon decomposition; adders of three streams in redundant form, and the
  conversion at the end; multipliers, counters and comparators built of them.
- They are the arithmetic benchmarks of step 8.
- *At scale.* What the systems of [Section 5](#5-targets-at-scale) need: multiplication, division
  digit by digit, conversion between binary and decimal, counting, comparison, shifts, and filters,
  the classic use of serial arithmetic. Every operator is a generator with a contract for every
  width, and its proof is by induction on the width where one can be had.

#### 4f. The front end

No stage of Section VII of the README. A specification enters as a netlist of gates and flip-flops
with initial values.

- *First version.* The models of the reference, exported (step 2).
- *At scale.* A netlist in a format that tools for an HDL write ([open decision
  2](#11-open-decisions)), so that a design in Spade, Verilog or any other language that such a tool
  reads can enter. The front end is trusted for nothing: the specification of a certificate is the
  netlist that entered, and whoever wants the description in the HDL itself covered needs a tool
  that proves the step before.

#### 4g. Use

No stage of Section VII either: what makes a flow a tool.

- *Constraints* in one file: the ports, their fronts and phases, bounds on latency, frame and cells,
  the treatment of each loop or the freedom to choose it.
- *Reports* that name what costs: the path that sets the latency, the loop that sets the number of
  copies, the wires that hold the delay elements, the cells that stay at the ground.
- *The interface to GHL-UI* ([open decision 4](#11-open-decisions)): a pattern with its ports,
  contracts and tiles, so that a circuit can be watched at work with its netlist beside it.
- *A release* of the crate with its documentation, its library of proved cells and its certificates.

**Targets** of the flow in its first version, each built, certified, and run in GHL with the
experiments of the reference where it has them:

1. the half adder, against 16 generations in 9 × 5 cells;
2. the 8-bit serial adder with the structure of the sheet, a chain of eight half adders, laid out
   anew, against 157 generations in 37 × 12 cells;
3. the same after logic optimisation and mapping;
4. a full adder with its carry in a loop, interleaved;
5. the same with the carry by look-ahead, and by Shannon decomposition;
6. an adder of three streams in redundant form.

The targets at scale are the tiers of [Section 5](#5-targets-at-scale).

**Done when** the six targets are built and the table of measures stands beside the marks. The aim
of horizon 1 is met when an adder has less latency than 157 generations at a duty that is not lower.
If none has, the table says by how much, and the loop or the wire that costs it. **Full when** the
systems of Section 5 up to the processor are synthesised from their descriptions and certified, each
with its measures beside the mark made by hand where there is one.

**Risks.** Congestion. The design rules of step 3, which decide how dense a layout can be. The
number of passes, each of which owes a certificate. At scale: that monotone layouts need more room
than the plan allows for, and that the proof of a system does not follow its hierarchy as cleanly as
its layout does.

### Step 5. Search below the basis

**Purpose.** Conjecture 2 where it can be decided: patterns found by search among all 32 states, and
proofs that none better exists within stated bounds.

**First version.**

- *Encoding.* A cell is 5 Boolean variables, a generation of a region is a copy of the netlist of
  the rule for each cell, and a contract is a set of clauses over some generations.
- *The loop* of (S2): propose a pattern that is right on the inputs collected so far, check it with
  step 3, add the counterexample.
- *Reductions.* The symmetries of the rule. `ruletable2netlist` finds, from the function of a rule
  alone, the permutation of states that goes with a turn of the grid; the same for a reflection is
  to be added. The states of the census first, all 32 after. Conditions that exclude a region or a
  latency before the solver is called: the bound of Proposition 5 (a), and the steps against the
  front that an arrangement of ports forces.
- *Test.* The known tiles, found again from their contracts alone: bend, crossing, AND, XNOR.
- *Targets.* Gates with less latency or a smaller frame than those of the sheet ([Section
  9](#9-marks-and-measures)), then windows of the serial adder.
- *Optimality.* The refutations for the smaller regions and the shorter latencies, kept as files,
  with the bounds of Proposition 5 as the floor.
- *The database.* For every function of few inputs the pattern of least latency, and among those the
  one of fewest cells, with its refutations: the exact results that mapping uses (step 4b).
- *The speed of logic.* For each gate of the basis, whether a pattern exists at the bound of
  Proposition 5 (a). The first question is AND with no generation beyond a wire. The second is the
  inverter between two ports in line: the NOT of the sheet takes three generations beyond a wire,
  and its XNOR, of which the NOT is built, takes one. The third is an XNOR whose two inputs enter
  with the front: that of the sheet takes them from opposite sides, which gives it the excess 1 for
  one input and at least 3 for the other (Section VII-C). The answers are a table of the least
  excess of each function for each arrangement of its ports.
- *The smallest carry loop:* the pattern of least latency around its loop that computes
  $`c'=g\lor(p\land c)`$. It sets the number of copies that an interleaved adder needs.

**At scale.**

- *The atlas.* For every Boolean function of two inputs, then of three, and for every arrangement of
  its ports toward a front on regions up to a stated size: the least excess, at that excess the
  fewest cells, the pattern, and the refutations of everything below. There are 16 functions of two
  inputs and 256 of three. None is taken for another by swapping or negating inputs before the
  search has shown that the swap or the negation is free.
- *Cells with state.* A delay of a given length in the fewest cells. A latch, and a register that a
  source opens (Proposition 8). Sources of every small period. The carry loop.
- *Windows of everything.* Every component of the sheet and then the systems made by hand, window by
  window, with the cells and the generations that each window gives up.
- *The search as an object of study.* Each reduction measured alone. Formulas given to solvers
  outside. Several regions at once on the cores of one machine. Where the loop of two solvers gives
  out, a solver for formulas with one alternation of quantifiers, or a search over decision
  diagrams, for which the compiler of the rule has a module.
- *A store denser than a wire.* A cell of Hutton32b holds five bits and a cell of wire carries one
  (Proposition 5 (b) and Section III-E). Whether some pattern delays a stream by $`k`$ generations
  in fewer than $`k`$ cells is a question for this search, and its answer sets what padding has to
  cost.

**Leaves behind** the atlas as a set of data with a certificate for every entry, and a library that
mapping reads.

**Done when** the test passes, and every gate of the table of marks has either a better pattern or a
refutation within bounds that are stated: a largest region and a least latency. **Full when** the
atlas of the functions of two inputs is complete within its bounds, and the bounds are named.

**Risks.** The loop may need more counterexamples than the solver bears, and a solver without
inprocessing may be the first thing to give ([Section 12](#12-settled-decisions)). The first sizes,
$`32^9`$ patterns on 3 × 3 cells and $`32^{16}`$ on 4 × 4, say where it will be felt. At scale: that
the bounds within which the atlas is complete stay too small to say anything about the cells that a
designer would use.

### Step 6. Rediscovery

**Purpose.** A basis without one made by hand: the stages of Section VI-E on Hutton32b, with the
sheet as the answer to compare with and not as an input.

**Starts from** the netlist of the rule, the scheme of step 3 and bounds on the patterns.

**First version.**

- *Stage 1, the signal.* The pairs of states that pass the conditions of a wire, for each direction,
  found by going through the table. The four pairs of ordinary transmission states of the reference
  are the answer to compare with; what else passes is a finding.
- *Stage 2, the tiles.* Step 5 with the contracts that the scheme names.
- *Stage 3.* Assembly and certificate, as in step 3.
- *Comparison.* Which tiles are those of the sheet, which are others, and what each stage cost.

**At scale.**

- *Less given.* The scheme fixes that a wire is one cell wide, of two states and of speed one. A
  search for signals that leaves these open: wires of other widths, signals of other periods and
  speeds, patterns that move through the ground. What it finds proposes the scheme.
- *The same for Hutton32 and for von Neumann's rule,* with the organs that their literature built by
  hand as the answers to compare with.

**Done when** Hutton32b has a certificate that was found from netlist, scheme and bounds alone, or
the stage at which the search stops is named with its cost. **Full when** the same is said for two
further rules.

### Step 7. Other rules

**Purpose.** Conjecture 3 beyond one rule, and the flow for rules in which a crossing or a delay
costs.

**First version.**

- Hutton32 first: the same family, and its netlist exists.
- Other rules with a table that Golly reads, compiled by `ruletable2netlist`.
- A second scheme, for rules whose signals travel through empty space: stage 1 is then a search for
  patterns that move.
- *Crossings that cost.* For a rule whose crossing takes time or has to be built (Section VII-F):
  the crossing of three XOR gates as a component with a contract; the planar flow, with nodes
  duplicated or crossings of gates put in, level by level; crossings as nodes of the netlist, with
  their number as a cost of placement.
- *Relaxed synchronisation.* Proposition 8 as a mode of the flow (Section VII-E): a convention whose
  outputs are right in a window, and its contract; the factor by which the inputs are held, beside
  the delay elements that it saves; a register that a source opens, for machines with state.
- What a search without a result says, and what it does not: within its bounds there is no
  certificate, and beyond them nothing is known (Section VI-A).

**At scale.**

- *A collection in tiers* ([Section 5](#5-targets-at-scale)): the family of Hutton32b, rules with
  other kinds of signal, and one whole class of rules gone through without exception.
- *A scheme for every kind of signal:* directed wires; wires without direction, on which a pulse is
  followed by a state of rest that keeps it from turning back; patterns that move through the
  ground.
- *Refutations.* A search that ends without a certificate says little. Properties that can be
  decided on the netlist of a rule and that exclude a basis say more: track 6.
- *The same benchmarks in every rule that has a basis,* so that rules are compared by what their
  circuits cost.

**Done when** one rule other than Hutton32b has a certificate, and one failure is written down with
its bounds. For a rule in which a crossing or a delay costs: one circuit laid out balanced and once
more by the planar flow or with held inputs, with cells, latency and throughput of each. **Full
when** every rule of the first three tiers has a certificate, a refutation or its bounds, and the
class of the fourth tier has been gone through.

### Step 8. Benchmarks and results

**Purpose.** The evidence: every claim of the project as a number that anyone can reproduce.

**First version.**

- *The benchmarks.* The documented components of the sheet, each against its own contract. The
  arithmetic circuits of step 4e. Circuits from outside, such as the arithmetic part of [the EPFL
  combinational benchmark suite](https://doi.org/10.5281/zenodo.2572933), on as many wires as they
  have inputs. The small functions on which the methods of field-coupled nanocomputing are reported,
  as [MNT Bench](https://www.cda.cit.tum.de/mntbench/) collects them with layouts made by the
  methods of that field: a yardstick from the nearest technology, which counts tiles where this
  project counts cells.
- For every benchmark and every configuration of the flow: the measures of [Section
  9](#9-marks-and-measures), the time of the run, and the certificate.
- One command that rebuilds every table and every figure from a clean checkout, with the machine,
  the time and the exact source in its record.
- The comparison with the circuits made by hand: where the flow wins, and where it loses.
- The tracks of [Section 6](#6-research-tracks), each with its state: answered, bounded, or open.

**At scale.**

- *The tiers* of [Section 5](#5-targets-at-scale), from gates to a computer.
- *Three things to compare with.* The circuits and systems made by hand. The flow itself held to
  tiles of one size, set on a grid, which is the method of the organs of 1970 and of the compiler
  for the Game of Life (Section II-A of the README), and needs no tool from outside. And, if it is
  decided ([open decision 5](#11-open-decisions)), a flow of field-coupled nanocomputing.
- *Every technique alone.* Each pass and each choice of the flow switched off in turn, with what it
  was worth on every benchmark.
- *A bound beside every number:* the gap between what was found and what is proved to be the least.
- *Data that stay:* the atlas, the census of rules, the layouts and their certificates, deposited
  where they keep an address.
- *A package for a referee:* everything that a person who doubts a number needs to run it again in
  an afternoon.

**Leaves behind** the tables, the patterns as files that Golly and GHL open, the certificates, and
the text of the results.

**Done when** a reader who has the repository and no other help reproduces every number.

## 5. Targets at scale

Four ladders. A rung is reached when what its last column asks for is shown, with its measures in
the tables of step 8. The column of the horizon names the one in which a rung is first reached.

**Circuits.**

| Tier | Name | Horizon | Circuits | Mark | What is to be shown |
|---|---|---|---|---|---|
| 0 | Gates | 1 | The gates of the sheet | the table of [Section 9](#9-marks-and-measures) | Each found again from its contract, and bettered or proved least within stated bounds. |
| 1 | Adders | 1 | The half adder and the 8-bit serial adder | 16 and 157 generations | Less latency at a duty that is not lower: horizon 1. |
| 2 | Arithmetic | 2 | The arithmetic of step 4e: adders in every form, a multiplier, the converter from binary to decimal digits | the converter made by hand | A library of operators, each with a contract and a certificate for every width that is built. |
| 3 | Counter | 2 | The 8-bit decimal counter with its seven-segment output | the counter made by hand | A system with state and control, from a model in an HDL, at the rate of the one made by hand or above it. |
| 4 | Memory and display | 2 | A read-only memory with its address decoder, a demultiplexer, a display with a serial interface | those made by hand | Regular structures from generators, with a proof that holds for every size. |
| 5 | Processor | 2 | A processor that works bit by bit: first one written for the purpose, then a core from outside, of which the RISC-V core SERV is a known example | none: the repository of the reference holds no processor | Thousands of gates, loops through an arithmetic unit, memory. |
| 6 | Computer | 2 | A computer: processor, memory and display, running a program | the name of that repository | A system that is synthesised and proved from its description. |

**Sizes.** The serial adder made by hand has eight half adders in 444 cells. If that is a guide, a
layout holds some tens of cells for a gate, and a processor of some thousands of gates is of the
order of $`10^5`$ cells, more with its memory. This is an estimate and no mark. What it asks of the
algorithms is plain: placement and routing whose time grows little faster than the layout, proofs
that follow the hierarchy, and a search (step 5) that is called for cells and windows and never for
a system.

**Rules.**

| Tier | Name | Horizon | Rules | What is asked |
|---|---|---|---|---|
| 0 | Hutton32b | 1 | Hutton32b | Everything above. |
| 1 | Hutton32 | 2 | Hutton32, of which Hutton32b is a change | A certificate under the same scheme, and the same benchmarks: what the XNOR that Hutton32b adds is worth in generations and in cells. |
| 2 | The older family | 2 | The older rules of the family: von Neumann's with 29 states, Nobili's with 32 | Certificates; crossings that cost (Section VII-F); the organs of their literature as marks. |
| 3 | Other signals | 2 | Rules with other kinds of signal: WireWorld, Codd's rule, the rule of Banks, the Game of Life | A scheme for each kind; relaxed synchronisation where the period is long (Section VII-E). |
| 4 | A whole class | 2 | A whole class: the two-state rules on the von Neumann neighbourhood that the symmetries of the square leave unchanged | For every rule a certificate, a refutation, or the bounds that were searched. |

The class of tier 4 is small enough to be gone through. A neighbourhood is the state of a cell and
of its four neighbours. The symmetries of the square bring the 16 settings of the neighbours into 6
classes, so a rule of the class is a choice of the next state in 12 cases, and there are
$`2^{12}=4096`$ rules. Two states on this neighbourhood are enough for a universal rule (Section
VI-C of the README).

**Proof.**

| Level | Horizon | What it means |
|---|---|---|
| tested | 1 | Run in GHL against experiments. |
| certified | 1 | A certificate that `certify` accepts. |
| certified least | 2 | A certificate, and refutations of everything cheaper within bounds that are stated. |
| mechanised | 3 | The statement, and the soundness of the check, proved in Lean 4. |

Every result of the crate names its level (rule 3).

## 6. Research tracks

One track for each aim of Section VIII of the README. A track gives the question, what a search of
the literature found ([research/literature.md](research/literature.md), by its sections), the
hypotheses, the method, what counts as a result, what it needs and where it stays open. A hypothesis
is a statement that the project expects and has not shown. It stands here to be refuted as much as
to be proved (rule 8).

### Track 1. Can every stage of a flow be proved?

**Known.** Verified tools for the front of a flow, certificates for equivalence after optimisation
and after retiming, one verified compiler for one machine in the Game of Life, and tests that find
errors in a commercial place-and-route engine (Section 4.3 of the review). No flow was found whose
every stage leaves a proof.

**Hypotheses.**

- *H1.1.* Every pass has a certificate that is checked in time little more than its size. For timing
  this is plain: potentials or lags are a solution of constraints on differences and are checked
  edge by edge, and that the padding is least is checked against a solution of the dual program. For
  placement and routing the certificate is the layout itself, checked against the design rules. Only
  the equality of two netlists needs the refutation of a formula.
- *H1.2.* The trusted base stays small: the netlist of the rule, the definitions, and a checker of a
  few thousand lines.
- *H1.3.* Proving costs less than doing: to check all certificates of a design takes less time than
  to make the design.
- *H1.4.* The programs can be proved, and not only what they return: every function of the
  workspace's Rust code, the engines of GHL among them, has a contract that Lean checks.

**Method.** A format of certificate for each kind of pass. Dual solutions for every optimum that a
linear program gives. Logs of learnt clauses for every refutation. Faults put in on purpose (step
3). The README in Lean 4 ([Section 12](#the-proof-assistant)): its definitions, Lemma 1, Corollary 1
and Propositions 1 to 8, in the order in which the flow leans on them, so the definitions of Section
III, Corollary 1 and Propositions 1, 2 (a), 4 and 7 first. `certify` proved sound against the
definitions, in Rust and through hax ([Section 12](#the-proof-of-the-checker)). After it the Rust
code of the workspace, crate by crate ([Section 12](#the-proofs-of-the-rust-code)).

**A result is** for every pass the size of its certificates, the time of the check and the share of
the faults that were caught; the pass that resists, if one does; the trusted base in lines; the
Lean coverage of every crate, with what its proofs assume. At the open end: a theorem that a machine
has checked, for one synthesised circuit, that this pattern implements this machine under this rule.

**Needs** step 3 and the passes of step 4. **Open.** A checker that is itself verified. A theorem
that reaches from the meaning of a description in an HDL to the rule. Proofs of code that is unsafe,
that runs in threads, or that runs on a GPU: hax reads none of the three today.

### Track 2. What is the best library of a rule?

**Known.** Gates found by search in three other media, by model checking, by enumeration with
physical simulation, and by solvers for the layout of standard cells; in cellular automata, single
patterns and rules found by search. Exact search for logic cells with ports and timing, with
refutations, was not found (Section 4.4 of the review).

**Hypotheses.**

- *H2.1.* Some gate of the sheet is not the least. Within bounds that can be searched, a cell exists
  with less excess or fewer cells, and it uses states or rows that the census of the sheet does not
  hold. This is the observation behind Conjecture 2, stated so that it can fail.
- *H2.2.* The atlas of the functions of two inputs is within reach of the solver of the crate on
  regions up to 4 × 4 cells. That of three inputs needs the reductions of step 5 or a solver from
  outside.

**Method.** Step 5 at scale.

**A result is** the atlas with its certificates; for every gate of the sheet a better cell or a
proof that it is least within the bounds; the count of the states and rows that the cells of the
atlas use and no hand did.

**Needs** step 3. **Open.** Cells for whole small circuits, a half adder as one pattern. What the
atlas teaches the search: which states and which shapes the cells that win have. The densest store.

### Track 3. How fast is logic in a rule?

**Known.** One paper of 1987 gives an asymptotically optimal solution for the time of realising
Boolean functions in two-dimensional homogeneous structures; it is known here by its review alone.
The exact question, for a given rule and single gates, was not found (Section 4.5 of the review).

**Terms.** The *least excess* of a function, for an arrangement of its ports toward a front, is the
least excess of its output over all cells that compute it: over the cells on regions up to a bound,
or over all cells.

**Three lines of work.**

- *Within bounds, exactly.* The atlas of track 2 gives the least excess on regions up to its bounds.
- *Without a bound on the region.* A bound that holds for every region cannot come from a search
  over regions. The plan is an argument from causality. At excess 0 a bit of the input reaches every
  cell on its way at the earliest generation that Lemma 1 allows, so each cell is read by that bit
  once, in the generation in which the front passes. What the cell then becomes is the local
  function applied to the two cells behind the front, which carry the bit, and to cells that the bit
  has not reached. The functions that any region computes at excess 0 therefore lie in the closure
  of the signals of the inputs under finitely many operations of two arguments that are read off the
  table of the rule. A signal is here a map from the values of the inputs to states, and there are
  finitely many. If the signal of a function is not in the closure, no region of any size computes
  the function at excess 0. For excess $`k`$ a signal is a map to the states of $`k+1`$ generations.
  This is a plan of a proof and no proof: that the closure takes in everything a region can do is
  what has to be shown, and patterns that have to work again in the next generation are bound by
  more than the closure asks.
- *Families.* With the excesses of a library, the least lag of a function of $`n`$ inputs is a
  question about formulas with weighted gates. A first computation for the cells of the sheet: a
  tree of XNOR cells with the excess 1 for one input and 3 for the other, which is the least that
  the cell of the sheet allows, its inputs on one front, takes the parity of at most $`N(E)`$ bits,
  up to a negation, within the lag $`E`$, where $`N(E)=N(E-1)+N(E-3)`$, $`N(0)=1`$ and $`N`$ is 0
  below 0. The numbers grow by a factor of about 1.47 a generation, where an XNOR with the excess 1
  for both inputs would double them. That is what the third question of step 5 is worth. The same is
  asked of addition, comparison and multiplication, by their width.

**A result is** the table of least excesses within bounds; statements that hold for every region,
where the closure decides; laws of growth for families of functions; and the list of the least
excesses of the functions of two inputs as a measure by which rules are compared.

**Needs.** The first line needs step 5. The second needs the netlist of the rule and `ca-rule`
alone, and can begin at once. The third needs a library. **Open.** How these exact numbers stand to
the asymptotic result of 1987, once its text is read. Whether the least excesses of a rule say
anything of what it can compute at all.

### Track 4. Are mapping, placement and timing one tractable problem?

**Known.** Pairs of the three are solved together. One method joined logic, placement and routing
for a few gates, without loops, and its framework no longer holds it (Sections 4.2 and 4.6 of the
review). Proposition 7 takes the timing out for monotone layouts without loops.

**Questions.** What the discipline of monotone layouts costs. What the least extent of a monotone
layout of a netlist is, from the front of its inputs to that of its outputs, since by Proposition 7
(b) this extent is what placement adds to the latency. How short the loops of a layout can be made,
and with them the number of copies in interleaving. How far the stages run one after another stay
behind all of them solved at once.

**Hypotheses.**

- *H4.1.* For a netlist without loops whose ports may be set on fronts, some monotone layout has the
  least latency of all layouts with the same cells. The reason to expect it: in every layout the
  latency along a path is at least the distance between its ends plus the excesses on it, and a
  monotone layout pays no more on the path that decides. What could refute it is room: a layout
  whose wires turn back may bring ports closer than a monotone one can.
- *H4.2.* To find the least extent of a monotone layout is hard for netlists in general and can be
  done in polynomial time for trees.

**Method.** The exact search (S1) in both classes of layout, on every netlist small enough for it.
Relaxations that bound the extent and the frame from below, so that a layout of any size comes with
its gap (step 4d). Classes of netlists for which the least can be computed, beginning with trees.

**A result is** the tables of the gaps: staged beside joint, monotone beside free. Statements on the
complexity of the problems, with proofs. An algorithm with a guarantee that is proved, for a class
of netlists.

**Needs** steps 4b to 4d. **Open.** A guarantee for netlists in general. Mapping taken into the same
optimum.

### Track 5. How full can a pipeline be?

**Known.** Balancing paths at the least cost under limits of fan-out is a studied problem in
superconducting logic, posed mostly on logic levels; loops filled by interleaving are classical
(Section 4.7 of the review).

**Measures.** Duty, fill and padding ([Section 9](#9-marks-and-measures)), and one that joins them:
the *volume* of a result, the cells of a frame times the generations that pass between two results.
It is the cell-generations that one result costs.

**Hypotheses.**

- *H5.1.* Restructuring for excess (step 4a) takes away most of the delay elements that the
  arithmetic benchmarks need when they are mapped as they are written.
- *H5.2.* Arithmetic on words reaches duty 1: words that follow one another without a gap, at the
  price of one stream of control at the period of the words, which clears the carry.

**Method.** The measures on every benchmark and for every configuration of the flow. The fronts of
the best trades between latency, cells and duty. Interleaving and unfolding as experiments on the
adders and on the processor: more streams, or more wires, for less volume a bit. For rules in which
padding is dear, the other end of the trade: what the held inputs of Proposition 8 save in cells for
what they lose in throughput.

**A result is** circuits at duty 1 without padding, or for each circuit the proof of what prevents
it; the curves of the trades; for a rule without a light-cone basis the curve of Proposition 8.

**Needs** step 4. **Open.** The capacity of a rule: how many bits a cell can process in a
generation, over all circuits. The theory of area and time of integrated circuits has bounds of this
kind, and a cellular medium with unit wires may be one of its models; this has to be searched in the
literature before anything is claimed (rule 6).

### Track 6. Which rules have a certified basis?

**Known.** Universality is proved by gadgets built by hand. No proof of the universality of a rule
was found that a machine checks, and no search that yields one. In two dimensions the criterion is
exact. Refuting universality has no general method (Section 4.8 of the review).

**Hypotheses.**

- *H6.1.* The scheme for directed wires, written for Hutton32b, certifies Hutton32 and the older
  rules of the family with changes to the patterns alone.
- *H6.2.* Properties that are decided on the netlist of a rule exclude a basis for a large share of
  the class of tier 4. Candidates, each to be proved or found in the literature before it is used: a
  rule that is linear over the field of two elements; a rule in which every pattern on the ground
  dies or comes to rest; a rule that carries no signal at all in the sense of stage 1.

**Method.** Steps 6 and 7 at scale. For each rule of the collection one of three verdicts, each with
its evidence: a certificate, a refutation by a property that is proved to exclude a basis, or the
bounds within which nothing was found. The step from a certificate to intrinsic universality written
out against the definitions of the criterion for two dimensions, which Section VI-C of the README
leaves undone.

**A result is** the table of the collection, and for the class of tier 4 the count of each verdict;
the properties that refute, with their proofs; the theorem that a certificate gives intrinsic
universality.

**Needs** steps 5 and 6; the search for signals needs the table of a rule alone. **Open.** Whether
intrinsic universality is decidable in two dimensions is not stated in the sources read (Section
VI-A of the README). The store without bound, which is track 7.

### Track 7. Can synthesis include construction?

**Known.** Constructing machines are designs made by hand, and what has been automated is the
discovery of structures that replicate themselves (Section 4.9 of the review). Definition 1 fixes
the region of a pattern, and construction lies outside it.

**Stages.** No step of [Section 4](#4-the-steps) reaches this track. It has stages of its own.

1. *What the reference builds.* The components of the sheet that write and erase cells, with what
   each does (the risk of step 2).
2. *A contract for a writer.* A pattern that reads a stream and, on ground that the assumption
   promises, leaves a given pattern in a given place and comes to rest. For one stream this is a run
   of finite length, and its proof is the run, checked on the netlist of the rule. For all streams
   of a kind it is an induction on their length.
3. *From a pattern to its stream.* A compiler that orders the cells of a pattern so that nothing
   which is written acts before it is complete.
4. *A circuit that builds a circuit.* A synthesised pattern together with the stream that writes it,
   and a synthesised writer that reads the stream: one certificate for the whole.
5. *The store without bound.* A memory that grows by construction, with its proof by induction on
   its size. It is what Section VI-C of the README says is missing between a certificate and Turing
   universality from a finite pattern.

**Hypothesis.** *H7.1.* A monotone layout can be written front by front, from its outputs back to
its inputs, by an arm that withdraws: what is written lies ahead of every signal that could reach
it.

**A result is** the definitions, as an extension of Section III of the README; a writer with a
contract and a certificate; a compiler from patterns to streams; one synthesised circuit that builds
another, certified; a store that grows, with its proof.

**Needs** steps 2 and 3, and step 4 for the fourth stage. **Open.** A universal constructor and a
machine that reproduces itself, synthesised and certified. Circuits that are changed while they run.

## 7. Directions without an end

Beyond the aims. None has a state in which it is done. Each is named with the first thing that could
be tried.

1. **The rule as a variable.** Hutton32b was made from Hutton32 by hand, by giving meaning to
   transitions that no circuit used. The census (step 1) lists the rows that are free, and the atlas
   (step 5) says which functions are slow. Together they pose the question backwards: which change
   of the free rows gives the fastest library, with every circuit that exists still working. First:
   the rows that would give an XNOR whose inputs enter with the front.
2. **Other grids.** The Moore neighbourhood, on which a signal may run along a diagonal and a front
   is another set; three dimensions, in which wires pass over one another; one dimension, in which
   nothing can cross. First: Proposition 7 for the Moore neighbourhood.
3. **A language for the medium.** A hardware description language whose types carry the lag and the
   duty of a signal, so that a design which cannot be balanced does not compile. The models of the
   reference are written in Spade, a language in which a pipeline is a construct of its own. First:
   lag as an annotation that the flow checks.
4. **Design for the simulator.** GHL steps a pattern that repeats itself in space and time far
   faster than one that does not. Regularity is then a cost of a layout like the others, and one
   that no other medium has. First: the speed of GHL on two layouts of one circuit.
5. **Records with proofs.** A public table of the least known pattern for each function and each
   measure, in which an entry is accepted with its certificate and falls to a better one or stands
   by a refutation. The search for patterns in the Game of Life has such tables without the proofs.
   First: the atlas, published in this form.
6. **Back to hardware.** A monotone layout is a layout under the one clocking scheme of
   field-coupled nanocomputing (Section VII-C of the README). Whether certificates, lags and the
   atlas of a medium carry over to a technology whose tiles have one delay is to be asked of that
   field and its literature. First: one layout of this flow written in a format of that field.
7. **Other ways of updating.** Rules whose cells are not updated all at once, and rules that can be
   run backwards, in which nothing may be erased. First: the contracts of Section III for a rule
   that can be run backwards.
8. **A theory of speed.** Whether the least excesses of a rule (track 3) are kept by the simulations
   by which rules are compared, so that rules can be ordered by how fast they compute and not only
   by whether they compute. First: Hutton32 and Hutton32b, which differ in a few transitions.

## 8. Order and dependencies

Each step gives a result that stands without the later ones. The sizes are estimates.

**The steps in their first versions.**

| Step | Needs | Can run beside | Size |
|---|---|---|---|
| 0. Groundwork | GHL | 1 | small |
| 1. Census | the reference, GHL | 0, 2 | small |
| 2. Contracts | 0 | 1 | medium |
| 3. Checker | 0, 2 | | large |
| 4a. Logic optimisation | 2 | 3 | medium |
| 4b. Mapping | 3: tiles; 4a | 4c | medium |
| 4c. Timing and loops | 2 | 3, 4a | medium |
| 4d. Placement and routing | 3: tiles, joins, certificates; 4b, 4c | 5 | large |
| 4e. Arithmetic | 2 | any | small |
| 4f, 4g. Front end and use | 2; 4d | any | small at first |
| 5. Search below the basis | 3; step 1 orders the search | 4 | large, with an open end |
| 6. Rediscovery | 5 | | open |
| 7. Other rules | 6 | | open |
| 8. Benchmarks and results | whatever is built | every step | grows with the rest |

The shortest way to a first proof is step 0, the types of step 2, and the tiles of step 3. The
shortest way to a first synthesised circuit adds the joins and certificates of step 3, the mapping
of step 4b without a database, the timing of step 4c and the first version of step 4d. That circuit
is horizon 1.

**The tracks.**

| Track | Can begin when | First result that stands alone |
|---|---|---|
| 1. Proof of every stage | step 3 has certificates | The trusted base in lines, and the faults that `certify` catches. |
| 2. The library | step 3 checks tiles | One gate of the sheet bettered, or proved least within bounds. |
| 3. The speed of logic | at once, for the closure; step 5 for the rest | Whether AND has the excess 0 on any region of Hutton32b. |
| 4. Space and time | step 4d has its first version | The price of the monotone discipline on the smallest netlists. |
| 5. Full pipelines | step 4 has built the six targets | Duty, fill, padding and volume of the adders in every form. |
| 6. Rules | at once, for the search for signals; step 6 for certificates | The signals of every rule of the class of tier 4. |
| 7. Construction | steps 2 and 3 have their first versions | A writer of the sheet with a contract and a proof. |

Two tracks begin before any step is done. The closure of track 3 and the search for signals of track
6 need the netlist of a rule and nothing of this crate but `ca-rule`. They are the shortest way to a
first result of research, and they do not wait for horizon 1.

**At scale.** A step at scale needs its own first version, and beyond that: the proofs by parts of
step 3 before any system of step 4; the calculus of contracts of step 2 before those proofs; the
atlas of step 5 before the mapping of step 4b can use more than the sheet. The tiers of circuits are
climbed in order. The tiers of rules need step 6 for each rule, and the fourth tier needs the
refutations of track 6 to be more than a list of searches that ended.

## 9. Marks and measures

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

The table gives the circuits of the sheet, not the least that the rule allows. The NOT, for one, is
the XNOR with an input that is never driven, and the rest of what it costs is the way round the cell
of that input. In the terms of Section VII-C of the README the fourth column is the excess of a
circuit whose ports lie in line.

The systems made by hand ([Section 2](#2-what-exists)) are the marks of the higher tiers. Their
latencies, rates and frames are not taken yet; step 2 takes them.

Every pattern that the crate makes is reported with the same measures:

- *latency*, in generations;
- *frame*, and the number of its cells that are off the ground: the *fill*;
- *duty* of every port: the bits of words that it carries, divided by the generations;
- *padding*: for every wire its delay less the distance between its ends, and the sum;
- *lag*, for a monotone layout: the lag of its outputs, and the number of its delay elements;
- *volume*: the cells of the frame times the generations between two results;
- *gap*: the latency and the frame beside the bounds from below that are proved for them;
- *proof*: its level in the ladder of [Section 5](#5-targets-at-scale), or open.

Fill, duty and padding of the circuits of the reference are not known yet. Step 2 measures them.

What the programme itself is measured by:

| Measure | Of what | Where |
|---|---|---|
| The trusted base, in lines | the proofs | track 1 |
| Lean coverage: the lines of the functions proved in Lean, of all | the Rust code of the workspace | [Section 12](#the-proofs-of-the-rust-code) |
| Size of the certificates and time of the check, beside the time of the run | every pass | track 1 |
| Share of the faults put in that the checker rejects | `certify` | step 3 |
| Functions, arrangements and sizes of region that the atlas covers | the library | step 5 |
| Rows of the table that synthesis uses and no hand did | the observation behind Conjecture 2 | step 1 |
| Gap to the bound, staged beside joint, monotone beside free | the layouts | track 4 |
| Rules with a certificate, with a refutation, with bounds | the collection | track 6 |

No mark is set for the time of a run or the size of a search before one has been measured.

## 10. Results and their publication

The units in which the work can be made public. Each names what it claims, what it rests on, and
what has to be searched again in the literature before the claim is made (rule 6). A unit is ready
when its evidence is reproduced by one command.

| Unit | Claims | Rests on | To be searched again first |
|---|---|---|---|
| A. Contracts and a verified basis | The framework of Section III of the README, a checker, and the certificate of Hutton32b: the gates and the adders of the reference proved, or refuted where they fail. | Steps 0 to 3; horizon 1. | Verified circuits in cellular automata since the review. |
| B. Lag | Propositions 7 and 8; a flow whose timing is settled before placement; circuits faster than those made by hand, with their bounds. | Step 4, step 8, tracks 4 and 5. | The literature on field-coupled nanocomputing for the statement of Proposition 7 in its own terms; the Soviet literature on homogeneous structures, of which the review has read reviews and no text. |
| C. An atlas, and the speed of logic | The least excess of every function of two inputs within stated bounds; statements for all regions where the closure decides; the gates of the sheet bettered or proved least. | Step 5, tracks 2 and 3. | The paper of 1987 on the time of Boolean functions, in full; exact synthesis of cells in other media. |
| D. A census of rules | For every rule of a collection and of one whole class: a certificate, a refutation or bounds; the theorem from a certificate to intrinsic universality. | Steps 6 and 7, track 6. | Universality of small rules on the von Neumann neighbourhood; known properties that exclude universality. |
| E. A flow that proves every stage | A certificate from every pass, the trusted base, the faults caught; at the open end a mechanised theorem. | Step 3 at scale, track 1. | Verified and certifying synthesis since the review. |
| F. Construction | Contracts over regions that grow; a circuit that builds a circuit, certified. | Track 7. | Constructors and replicators in the family of von Neumann's rule. |

Units A and B belong together if the first circuit comes early, and apart if the checker alone turns
out to be the larger result. Unit C can come before B: its second line needs no flow. The data of
every unit, the atlas, the census and the certificates, are made public with it, in a form that
keeps its address.

What no unit claims: that a result is the first of its kind, before the search named in its last
column has been made; that a bound within a region says anything beyond that region; that a
hypothesis of [Section 6](#6-research-tracks) holds.

## 11. Open decisions

1. **The exchange with the reference.** The components are Python data in another repository. The
   format of the exported contracts, and the repository in which the files live.
2. **The front end.** The form in which a netlist enters: the export of the reference's models
   first; a netlist format of an HDL tool after, and which.
3. **Framing.** How a contract states which slots carry bits of words. Duty and interleaving both
   depend on it.
4. **The interface to GHL-UI.** Which values the crate hands over: patterns with their contracts and
   ports. Not before step 4.
5. **A baseline from outside.** Whether to describe the basis as a library of uniform tiles for the
   framework [`fiction`](https://github.com/cda-tum/fiction) and to run its flow on the benchmarks.
   It would set the tools of the nearest technology beside this crate. It costs a build in C++
   outside the workspace, and a tile grid of one delay, which is what this project sets out to do
   without. The flow held to tiles on a grid (step 8) gives a comparison of the same kind without
   it.
6. **The processor** of tier 5: what the one written for the purpose has to be able to do, and which
   core from outside follows it.
7. **Where long searches run.** The atlas and the census of rules may take more than one machine
   gives in a reasonable time. Whether they run here over weeks, or elsewhere.
8. **The rule as a variable** ([Section 7](#7-directions-without-an-end)): whether changes to
   Hutton32b are in the scope of this project at all, or stay with the rule's author as a separate
   work that this project feeds.
9. **The form of the public data:** the formats of atlas, census and certificates, and where they
   are deposited.
10. **What a proof may assume.** Whether a function counts for the Lean coverage when its proof
    rests on a contract that is assumed and not proved: that of a vector instruction, of a call into
    another crate, of a lock. If it counts, 100 % can be reached with hax as it is, and the list of
    what is assumed belongs to the number. If it does not, the number is plain, and `ghl` stays
    below 100 % for as long as hax takes no unsafe code and no threads
    ([Section 12](#the-proofs-of-the-rust-code)).

## 12. Settled decisions

### The solver

Steps 3 and 5 need a solver for satisfiability whose refutations can be checked again. **The crate
has its own, [`src/sat.rs`](src/sat.rs).** The reasons:

- The crate has no dependency from outside this workspace but those of GHL
  ([below](#ghl-as-a-library)).
- It is deterministic, about 800 lines without its tests, and its search can be instrumented: to
  decide the cells of a pattern before anything else, for instance.
- No answer of a solver is taken on trust here. A model is checked by evaluating it and a refutation
  by `certify`, so the standing of a solver matters less than control over it.
- What it lacks is small, because it does no inprocessing: every clause that it learns follows from
  the earlier ones by unit propagation, so the log of these clauses is a refutation in the DRAT form
  as it stands. Assumptions are decisions made first.

**What is not known** is its speed on the formulas of steps 3 and 5. Two ways stay open, and neither
changes the crate as it is built by default: a formula written in the DIMACS form goes to any solver
outside, and a library can be put behind a feature of the crate. The libraries in plain Rust, by
their records on crates.io and their own descriptions on 2026-12-24:

| Solver | Last release | Licence | Dependencies | Clauses between calls | Assumptions | Refutations |
|---|---|---|---|---|---|---|
| This crate's, [`src/sat.rs`](src/sat.rs) | | that of this crate | none | yes | not yet | not yet |
| `batsat` 0.6.0 | 2025-01-20 | MIT | 1 | yes | yes, with the failed ones | DRAT |
| `crabsat` 0.1.3 | 2026-11-02, the first on 2026-10-13 | MIT | none without its default features | yes | yes, with the failed ones | DRAT |
| `varisat` 0.2.2 | 2020-09-09 | MIT or Apache-2.0 | 15 | yes | yes, with the failed ones | a format of its own, with a checker |
| `splr` 0.19.0 | 2026-08-22 | MPL-2.0 | 1 | no, since 0.18 | no | DRAT |

`crabsat` describes itself as following the design of Kissat, with inprocessing, and `batsat` as
descended from a reimplementation of MiniSat; either may be much faster on large formulas. They are
the candidates: both are plain Rust under the MIT licence. Step 5 measures before either is taken.
Solvers that are reached through bindings, CaDiCaL, Kissat, MiniSat and CryptoMiniSat among them,
need a compiler for C or C++ and are no plain Rust (rule 5 of [Section 1](#1-aim-and-rules)).

### What is taken from field-coupled nanocomputing

From the framework `fiction`, read at its source (Section 4.2 of the review):

- **Taken over:** the discipline of its one clocking scheme, as monotone layouts (Proposition 7);
  constructions in topological order; the exact routing of a window by conflicts; compaction by
  moving gates and removing cuts.
- **Taken over for rules other than Hutton32b:** the removal of crossings and the planar flow;
  relaxed synchronisation (Proposition 8).
- **Not taken over:** the assignment of clock numbers by satisfiability, since the potentials are a
  linear program here; the uniform tile, which costs latency and stays as something to compare with.

### GHL as a library

**The crate depends on `ghl` without its GPU engines** (`default-features = false`), as
`basis-probe` does. The reasons:

- Patterns, their files, rules and the stepping of a universe exist in GHL and are tested there. A
  second copy would have to be kept equal to the first.
- The crate's one user in view, GHL-UI, links GHL already.
- What the crate needs and GHL has not is small: a region of any shape, with its border as input,
  written as clauses (step 0). It is built on `ca-rule`. The walk that writes the clauses also
  evaluates the region, so that simulation and proof rest on one definition of the machine.

**The price.**

- *Licence.* The crate is under AGPL-3.0, as GHL is; the rule crates are under the MIT licence.
  Use in closed-source software needs GHL's commercial licence
  ([COMMERCIAL.md](../COMMERCIAL.md)).
- *Targets.* The crate builds where GHL does. On 2026-12-27 GHL without its GPU engines compiles for
  x86-64 alone: for `wasm32-unknown-unknown`, `cargo check` stops at nine errors in
  `ghl/src/universe.rs`, where code for every processor calls methods of a block compiled for x86-64
  only. GHL has code paths for other processors, so this is a fault to mend and no limit of its
  design. The workflow tests the rule crates on six native targets, three of them Arm64, and on two
  of WebAssembly. Whether GHL's host engines, which use threads, clocks and files, run on
  WebAssembly is not known.
- *Weight.* The solver, the netlists and the timing need `ca-rule` alone. Should a use outside GHL
  ask for them, the dependency can go behind a feature of the crate.

### The proof assistant

**Lean 4, throughout:** for every definition and statement of the README, and for the soundness of
`certify`. No part of the mechanisation is written in another system. What follows:

- *The level "mechanised"* of [Section 5](#5-targets-at-scale) means a theorem of Lean 4. What is
  trusted at that level is Lean's kernel, the definitions of Section III as they are written in
  Lean, and the rule's netlist as it is given to Lean.
- *Refutations.* Lean 4 has a checker of refutations in the LRAT form with a soundness proof in
  Lean, on which its tactic `bv_decide` rests; a proof made by that tactic adds Lean's compiler to
  what is trusted ([its
  documentation](https://lean-lang.org/doc/api/Lean/Elab/Tactic/BVDecide.html), read on 2026-12-27).
  A refutation of this crate in that form could become a theorem. The log of the solver (step 3)
  then has to name, for every learnt clause, the clauses it follows from. Whether that checker takes
  formulas from outside the tactic is to be tried.
- *The checker* stays in Rust and is carried into Lean ([below](#the-proof-of-the-checker)).
- *The tools.* Lean is needed to check the mechanised proofs and for nothing else. The crate does
  not depend on it (rule 5), and `certify` checks a certificate without it.
- *The nearest work.* The verified compiler for the Game of Life is written in HOL4 (Section II-A of
  the README). Its proofs can be read and not reused.

### The proof of the checker

**`certify` is written in Rust and proved in Lean 4 through hax.** Its contracts stand on its
functions, as the attributes `requires` and `ensures` of `hax-lib`.
[hax](https://github.com/pereq-dev/hax) carries code and contracts into Lean, by Charon and Aeneas,
and states every contract as a theorem to prove. The proofs are written in Lean, against the
definitions of Section III. What follows:

- *The Rust of `certify`* is the Rust hax takes: safe and without threads, and, as Aeneas reads it,
  without a `break` to an outer loop, a `return` inside nested loops, or a generic type instantiated
  with a mutable reference. `certify` is a crate of its own, kept small.
- *What is trusted,* besides the base of the level "mechanised": the Rust compiler; Charon and
  Aeneas, which are not proved; and the models hax gives of Rust's `core`, `alloc` and `std`. A
  proof holds for the code that was extracted, and what is left out of extraction is not covered.
- *Proofs that are not checked.* A contract without its theorem, a theorem in a file that nothing
  imports, a `sorry`: each passes a build. The build of the proofs therefore lists the axioms of
  every theorem and fails on one that is not expected, and it names every contract of `certify` with
  its theorem.
- *Shared code.* What `certify` shares with the crate, the netlist type of `ca-rule` among it,
  passes through hax with the rest of the workspace ([below](#the-proofs-of-the-rust-code)).
- *The tools.* hax runs on Linux and macOS, on Windows under WSL, and marks its Lean backend as in
  active development (its README and manual, read on 2026-12-27 and 2026-12-28). It is needed for
  the proof alone: `certify` is built and run with Rust and nothing else.

### The proofs of the Rust code

**All Rust code of the workspace is proved in Lean 4 through hax:** `ca-rule`, `ruletable2netlist`,
`logic-synthesis`, `certify` and `ghl`. Contracts stand on the functions and Lean checks the theorem
of each, as for `certify` ([above](#the-proof-of-the-checker)). The measure is the *Lean coverage*:
the lines of the functions that are proved, over the lines of all functions of these crates.
[`tools/lean_coverage.py`](../tools/lean_coverage.py) counts it,
[its page](../tools/lean-coverage/README.md) gives the table by crate, and the README of the
repository shows it as a badge. What follows:

- *Where it stands.* On 2026-12-28 the coverage is 16 of 45 961 lines, in 2 of 2 168 functions, both
  of `ca-rule`; `certify` is not written. 76.2 % of the lines lie in functions that are safe and
  name neither a thread nor the GPU. That is the most that hax could take of the code as it is
  written, and a bound only. 2.9 % lie in unsafe functions, 8.5 % in functions that name threads,
  locks or atomics, and 12.4 % in the GPU engines.
- *What hax takes of code that was not written for it,* tried on `ca-rule`, all of it safe and
  without threads. Of its 46 functions hax 0.5.1 takes 21 as they are, the small ones: 101 of 641
  lines. Eight more, 92 lines, wait for models in hax's library, such as of comparing strings, of
  `format!` and of `position`. The other 17, 448 lines, are not translated: they have a `continue`
  of an outer loop, a return out of a loop, a closure behind `dyn` or a chain of iterators that the
  translator does not take, or they call a function that has. The two parsers, the expansion of a
  table into its cases and the evaluation on machine words are among these 25. Before `ca-rule` is
  proved whole, that code is written in the Rust hax takes, or hax has grown.
- *The order.* `ca-rule` first: 641 lines of functions and no dependency, and every other crate
  builds on it, `certify` among them. Then `certify` and `logic-synthesis`, whose new code is
  written with its contracts, in the Rust hax takes. Then `ruletable2netlist`. `ghl` last: it has
  more than four fifths of the lines, and all of the unsafe code and of the GPU engines.
- *The statements that carry the weight.* The coverage says that what the contracts state is proved,
  and not that they state enough. In each crate one statement is what the others are for:
  - `ca-rule`: a netlist evaluated on machine words gives, bit for bit, what its gates give one case
    at a time; a table gives the next state that Golly's format defines.
  - `ruletable2netlist`: the netlist it returns equals the table on every neighbourhood. Today a
    run checks this rule by rule: on every neighbourhood where they can be enumerated, on a fixed
    set of them otherwise.
  - `ghl`: a universe stepped by $`n`$ generations is the rule applied $`n`$ times, whichever engine
    steps it; a pattern that is written and read again is the same pattern.
  - `certify`: what it accepts holds by the definitions of Section III.
  - `logic-synthesis`: a pattern it returns has been accepted by `certify`. With the line before,
    every pattern of the flow implements its netlist, and not only those that were checked.
- *What stands outside hax,* which takes safe Rust without threads, and for a call into another
  crate needs a model of it (its manual and the README of Aeneas, read on 2026-12-27 and
  2026-12-28). Three kinds of code, each an open end of
  [track 1](#track-1-can-every-stage-of-a-flow-be-proved):
  - *Unsafe code,* all of it in `ghl`: vector instructions, raw pointers into memory that worker
    threads share, indexing without a check, and calls of the operating system.
  - *Threads,* in `ghl` and in `ruletable2netlist`: workers, locks, atomics, and the race in which
    engines run beside one another.
  - *The GPU engines.* Their kernels are shaders in WGSL, which is not Rust, and the Rust around
    them calls `wgpu`. A proof needs a meaning of the shader language and a model of that crate.

  Whether such code is reached by hax as it grows, by models written here, or by keeping it small
  behind contracts that are assumed, is not known. What an assumed contract counts for is
  [open decision 10](#11-open-decisions).
- *The generated circuits.* A quarter of all lines, 11 297 in `ghl`, are gate networks that scripts
  write from netlists, a function for a rule with an entry for each word type. The contract of each
  is that it equals the evaluation of its netlist. These proofs are of one form, and whether they
  can be written out with the code is to be tried.
- *What is not counted:* the functions that a macro writes, the text of the shaders, and the
  interface (`ui/`), which is a workspace of its own and not among the crates above.
- *A contract in the code* stands on its function as `#[cfg_attr(hax, ensures(..))]`. hax alone sets
  `cfg(hax)`, and `hax-lib` is a dependency under that condition alone, so every other build of
  these crates is without it and only the lockfiles name it. It cannot be a dependency for
  development: Cargo gives those to tests and examples, and a contract stands in the library.
- *The count and the build.* The count reads the sources and runs on any machine. Which contracts
  are proved it takes from the [listing](../tools/lean-coverage/theorems.tsv) of the proof build
  (step 0), which runs where hax runs. The listing is read from Lean's environment after the build,
  since a package may build with a proof missing or left open. It has a digest of the text of
  everything that hax took: where that text has changed since, or a contract is not in the listing,
  the count stops and draws no badge, so the badge cannot differ from what is proved without notice.
  A contract that is assumed is not coverage.
