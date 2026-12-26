# Literature review

What has been done that bears on the programme of [the README](../README.md): circuits built or
compiled in cellular automata, synthesis with proofs, cells found by search, joint optimisation of
logic, place and time, and universality. The review asks of each of the seven aims of the README's
Section VIII whether the literature already reaches it.

The review was compiled on 2026-12-24 and 2026-12-25 by an AI assistant (Claude), at the request of
the author of this crate, who also ran the search in zbMATH by hand. The assistant searched,
screened and read as described in [Section 3](#3-method). No person has yet checked the screening or
the readings. Every statement about a source is bound to what was read of it, and the list of
references says for each source how much that was.

## Contents

1. [Summary](#1-summary)
2. [Questions](#2-questions)
3. [Method](#3-method)
4. [Findings](#4-findings)
5. [The aims against the literature](#5-the-aims-against-the-literature)
6. [What the review changes in the README](#6-what-the-review-changes-in-the-readme)
7. [What is left to read](#7-what-is-left-to-read)
8. [References](#8-references)
9. [Appendix: queries](#9-appendix-queries)

## 1. Summary

- **No flow was found that takes a netlist to a pattern of a given synchronous rule with logic
  optimisation, a library of cells of different latencies, and a proof.** Most circuits in cellular
  automata are built by hand, from von Neumann's automaton, for which organs of uniform size and
  delay were specified in 1970 [[Tha70]], to the Turing machines of Life. One series of articles
  compiles circuits drawn in a logic simulator into Life: it places a pattern for every gate by
  program and, in its last part, chooses the delays on wires by solving a linear system; its signals
  have a period of 60 generations and nothing is proved [[Car20]], [[Car22]]. Two projects compile
  programs onto one machine built by hand. One compiler is formally verified, for one fixed machine
  in Life [[MC25]]. One thesis lays out circuits from a netlist for a cellular automata machine
  [[Agin97]].
- **The nearest technology with a whole flow is field-coupled nanocomputing**, quantum-dot cellular
  automata among it: clocked cells, paths that must balance, placement and routing on a grid. One
  method decides logic structure, placement and routing in a single exact formulation, for functions
  of a few gates and without loops [[WHW21]]. Its open framework was read at its source [[FIC]]:
  logic synthesis is left to outside libraries, the checks of a layout do not accept loops, no proof
  is written, and the method of [[WHW21]] is no longer part of it. Its scalable methods share one
  clocking scheme, in which information flows in two directions of the grid only [[VOL06]]; the
  README takes that discipline over as monotone layouts, in which timing does not depend on
  placement, and for rules other than Hutton32b the removal of crossings and relaxed synchronisation
  as well.
- **Proofs cover the front of a flow.** Logic minimisation and the way from Verilog to a mapped
  netlist have verified tools [[AL91]], [[Loo21]]. Equivalence after combinational and after
  sequential optimisation has certificates that a second program checks [[CMBK07]], [[SS26]]. For
  placement, routing and timing the search found the verification of layouts that are placed by hand
  or by generators [[Pel06]], the verified circuits of [[MC25]], and tests that find errors in
  commercial place and route [[CDW26]].
- **Cells are found by search in three other media**: molecule cascades, by model checking
  [[CCTP08]]; silicon dangling bonds, by enumeration and physical simulation [[DWW23]]; transistor
  layouts of standard cells, by solvers modulo theories [[PLK20]], [[JK21]]. In synchronous cellular
  automata, search finds spaceships and oscillators, and evolution finds rules that carry gates.
  Exact search for logic tiles with ports and timing, with refutations, was not found.
- **The speed of logic was studied in 1987, asymptotically.** [[Pod87]] takes the realisation of
  Boolean functions in two-dimensional homogeneous structures as a problem of time, reduces it to
  storing information so that it is read out in the least time, and gives an asymptotically optimal
  solution; by its review, geometry is what sets the problem apart from that of ordinary networks.
  What the README asks is narrower and exact: a given rule, single gates, generations counted. That
  was not found. The theory of real-time cellular automata is about words of growing length and
  about automata that may be chosen.
- **Two older literatures surfaced late**, through zbMATH. One, on the synthesis of Boolean
  functions in cellular arrays of logic from 1970 on, is known here by titles alone. The other is
  the Soviet work on homogeneous structures, of which five reviews were read. An algorithm embeds
  combinational circuits of elements with at most four inputs in planar homogeneous structures
  [[Chi71]], and any network with n inputs and n outputs fits a planar strip of NOR elements of
  width n + 2 [[BKC73]]; the reviews speak of no rule and of no delays. That literature has a survey
  with a section on synthesis and one on the complexity of computations [[KP91]], and a monograph
  [[KPB90]]. The rest of it is known by titles, and the statements of this review on what was not
  found have to be read with that.
- **Pairs of mapping, retiming and placement are solved together.** No work was found that solves
  all three; the nearest, [[WHW21]], joins logic structure, placement and routing at a few gates,
  without retiming, and its framework has since dropped it [[FIC]]. Exact results for mapping with
  placement hold for trees.
- **Path balancing under limits of fan-out is a mature problem in superconducting logic**, with
  exact formulations of its parts. It is mostly posed on logic levels; one recent work adds the
  length of wires and placement [[ALR26]].
- **Interleaving has a classical form.** The README's Proposition 2 (c) is the c-slow circuit of
  [[LS91]], whose theorem for circuits of unit delay says when such a circuit can hold a register on
  every edge. In a cellular medium it was described in 2001, designed by hand for quantum-dot
  cellular automata [[NK01]].
- **Universality is proved by gadgets.** No universality proof of a rule was found that a machine
  checks, and no search that itself yields such a proof; the nearest is [[MC25]], which proves that
  Life simulates itself. What has to be proved is known exactly in two dimensions: an automaton is
  intrinsically universal if and only if it simulates circuits of AND and OR gates repeatably
  [[The21]]. Refuting universality has no general method; the necessary conditions found for
  automata in general are for one dimension and are no tests on a rule table [[GMRT11]].

## 2. Questions

The questions follow the aims of the README's Section VIII, with one more in front.

- **Q0.** Has a circuit description been turned automatically into a pattern of a cellular
  automaton? In which rules, with which stages automated, with what proof?
- **Q1.** Which stages of a synthesis flow have been formally verified, or made to give a
  certificate with every run?
- **Q2.** Where are the cells of a library found by search, and with what guarantee?
- **Q3.** What is known about the least time that a cellular automaton needs for a computation, and
  does any of it concern a fixed Boolean function in a given rule?
- **Q4.** How far have logic synthesis, mapping, retiming, placement and routing been solved
  together, and how far exactly?
- **Q5.** In technologies where every gate or wire is a pipeline stage: how are paths balanced, at
  what cost, and how are loops handled?
- **Q6.** How is the universality of a rule proved, can it be refuted, and has any of it been
  automated?
- **Q7.** How are constructing machines made in cellular automata, and has their design been
  automated?

## 3. Method

### 3.1 Kind of review

A scoping review with a recorded search: the search strings, the databases, the dates and the counts
are kept, and the screening is reported as a flow. It is not a systematic review in the strict
sense. There was one screener, no protocol was registered, and most sources were read in the
abstract alone.

The work follows the procedures of two skills of [[KAH26]], literature review and research lookup,
with the changes that the tools at hand forced: the search service that these procedures expect was
not installed, so open interfaces of the databases were queried by script.

### 3.2 Databases

| Database | What it holds | Queries sent | Answered | Records returned |
|---|---|---|---|---|
| OpenAlex | works of all fields, with abstracts | 77 | 60 | 717 |
| arXiv | preprints | 69 | 68 | 126 |
| Crossref | records of publishers, by bibliographic match | 61 | 60 | 600 |
| Semantic Scholar | works of all fields; later single lookups for abstracts | 61 | 5 | 50 |
| HAL | the French open archive, strong on the theory of cellular automata | 30 | 30 | 70 |
| DBLP | computer science bibliography | 52 | 0 | 0 |
| zbMATH Open | mathematics, with reviews | 30 by script, then by hand | 0 by script; 15 lists exported by hand | 495 |

Two databases refused scripts. DBLP answered every query with a page that checks for robots, and was
not used. zbMATH Open reset the connection; the author of the crate then searched it by hand, with
queries in its own syntax that were prepared for the purpose
([zbmath-queries.md](zbmath-queries.md)), and exported 15 lists of results: 495
records, 415 of them distinct and 402 not seen before. The last four lists came from
a second round, with queries for the literature around one paper that the first round had found
([[Pod87]]). Titles that zbMATH gives in German or in transliterated Russian are rendered in English
in the text below and left as they are in the list of references. The same person saved or copied
the zbMATH pages of 17 works that the review had by their records alone; 16 of
these pages carry a summary or a review. Not searched, for want of an open interface: IEEE Xplore,
the ACM Digital Library, Scopus, Web of Science and Google Scholar. Their content was reached only
so far as the databases above index it.

A general web search, 16 queries, looked for what the indexes do not hold: projects of
hobbyists, theses, talks. What it named, and works that the sources read name, were then looked up
by title in Crossref (18 lookups, 15 works added).

Full texts were taken from open copies only: arXiv, HAL, repositories of universities, pages of
authors. No shadow library was used.

### 3.3 Queries

101 queries in eight groups, one for each question of Section 2, listed in [Section
9](#9-appendix-queries) with the databases that answered or refused each. The queries that went to
DBLP and to zbMATH without any answer are among them and are not marked there; the web searches are
not listed.

### 3.4 Screening

A record was kept if its title, and then its abstract, bore on one of the questions. Left out:
devices and single cells of quantum-dot cellular automata without a method of design; cellular
automata as models of physical or social systems; verification of software; hardware code written by
language models; works that differ from a kept one only by a narrower case.

```mermaid
flowchart TD
  A["Returned by OpenAlex, arXiv, Crossref and Semantic Scholar: 1493 records"] --> B["Unique: 1191"]
  B --> C["Kept by the lists of words: 960"]
  H["Returned by HAL: 61 unique, 44 not seen before"] --> T
  N["Named by sources and by the web search, found in Crossref: 15"] --> T
  Z["Exported from zbMATH by hand: 415 distinct, 402 not seen before"] --> T
  C --> T["Titles read: 1421"]
  T --> U["Passed on the title: 384"]
  U --> V["Kept: 245"]
  V --> W["Cited in this review: 198"]
```

The first filter was a list of words of the subject applied to title and abstract by script, and a
second list that removed records of other sciences which the loose matching of Crossref had brought
in. Titles and abstracts were then read by the assistant. The records from zbMATH came without
abstracts; 88 passed on their titles, an abstract could be had for 6 of them, and
those that the review cites are counted as kept. Of the 245 works kept, 198 are cited
below; the others repeat a point that a cited work makes. The list of references has 228
entries: these 198, and 30 that did not come through the screening, namely works that
the README cited before, works that the readers found while reading, web pages, [[KAH26]], and the
papers behind the methods of the framework `fiction`.

On 2026-12-26 that framework was read as a source of methods, at the pointer of the author of the
crate: its README, its upgrade notes, and the documentation in the source of its headers for
synthesis, physical design and verification, through the interface of GitHub [[FIC]]. Thirteen
papers were added with their records from Crossref and their abstracts from OpenAlex and Semantic
Scholar: twelve of its bibliography, and one that its source names for the removal of crossings.
What is said of a method below comes from its abstract where a paper is cited, and from the
documentation of its implementation where [[FIC]] is. No program of the framework was run.

### 3.5 Reading

Each reference in [Section 8](#8-references) ends with how it was read.

- *Full text*: read by a reader, an assistant instance given the sources and a list of neutral
  questions, with the instruction to report what a source does not say as carefully as what it says.
  The readers returned findings with the place in the text. The assistant that wrote this review did
  not read these texts itself, with the exceptions named in the README, above its list of
  references. 32 works.
- *Full text in part*, with the part named: a section, the conference version of a journal article,
  or, as *parts*, the passages that the README cites. 5 works.
- *Abstract*: the abstract was read, as the database or the publisher's record gives it, or the
  summary on the work's page in zbMATH. 139 works.
- *Record*: title, authors and venue alone, where no abstract could be had. Such a work is named for
  what its title says and no more. 46 works.
- *Web page*: read by a reader, or through a reader's account of another page about it. 6
  works.

The bibliographic data of every reference were taken by script from Crossref, DataCite or arXiv by
its identifier, and corrected by hand where a record misleads: a year of indexing in place of the
year of a conference, an affiliation among the authors.

### 3.6 Limits

- One screener, an AI assistant. No second opinion on what was left out.
- Abstracts say what authors chose to say. An absence in an abstract is not an absence in a paper.
  The statements "not found" below mean: not found in the records that this search returned and at
  the depth at which they were read.
- OpenAlex stopped answering after 60 queries, when a free daily allowance was used up. The 17
  queries that it refused, in the groups on balancing, universality and construction, went to
  Crossref, whose matching is looser and whose records often lack abstracts. Semantic Scholar
  answered 5 of 61 searches.
- The literature of cellular automata before 1990 is thin in the databases that were searched by
  script. zbMATH filled part of it, by titles. Two literatures surfaced only there and were not
  searched in their own terms: the Soviet work on homogeneous structures, which is the name of
  cellular automata in it, and the work on cellular logic arrays of the 1970s and 1980s. Both bear
  on the README's questions, and what this review says of them rests on titles.
- English and French only.
- The list of what should be read in full text is [wanted-fulltexts.md](wanted-fulltexts.md).

## 4. Findings

### 4.1 Circuits in cellular automata

**Built by hand, from the beginning.** Banks describes a technique: some basic components are
synthesised, and the behaviour that is wanted is obtained by connecting them [[Ban71]]. It is, in
this review's judgement, the technique of all the constructions that follow. Mukhopadhyay proves
that regular events can be represented in von Neumann's cellular model, and gives a construction of
a finite-state cellular automaton; its abstract names as the motive a construction of McNaughton
from elements that are slow but well timed [[Muk68]]. Components of the 29-state automaton, the
pulser, the decoder and the periodic pulser, have been simulated on a parallel machine [[Sig89]].
Machines have been built whole: von Neumann's self-reproducing machine, on an extension of his rule
[[Pes95]], and Codd's computer, after four errors in the design of 1968 were corrected, with a body
of 22 254 by 55 601 cells [[Hut10]]. For the crossing of signals in the 29-state automaton three
solutions are reported; two of them are hard to construct, and an improved technique of design is
offered [[BM05]].

**Organs of one size and one delay.** A chapter of 1970 specifies, for von Neumann's model, schemata
of configurations that serve as organs of larger automata. By its reviewer in zbMATH, these organs
differ from von Neumann's own mainly in being uniform in size and in delay, which simplifies their
connection, and the designs remove some of the timing problems that von Neumann met, while the
initial configuration stays large and the proof tedious. The chapter gives a programming language
for a class of automata in the model, described as a finite automaton that controls a tape and a
constructing device, designs the constructor, the tape and its control, shows the model universal
for computation, and concludes that a self-reproducing machine exists [[Tha70]]. This is the
earliest form found here of what the README calls a basis: a set of components made to one measure
so that they compose. From the same volume, by their titles: an account of von Neumann's
self-reproducing automata [[Bur70]], a companion paper on self-describing Turing machines and
self-reproducing cellular automata [[Tha70b]], and a paper on iterative circuit computers [[Hol70]].

**In the Game of Life** there are constructions that imitate computers [[Wai74]], Turing machines
[[Ren11]], [[Ren16]], for which the first of the two describes two patterns as the key to routing
and synchronisation, and gates and a binary adder made of streams of gliders [[Renn04]].

**From a drawn circuit, in Life.** A series of five articles builds gates in Life and a program that
turns a circuit drawn in the simulator Logisim into a pattern [[Car20]]. By the account of a reader
of all five: the program places the pattern of a gate for every gate of the drawing, on a grid of
square tiles, 270 cells wide at first and 150 later; gates are made a multiple of 30 cells so that
phases agree; a signal is a stream of gliders, later of lightweight spaceships, with a period of 60
generations. The fifth article sends several bits in turn over one wire and has the program choose
the delays on the wires by solving a system of linear equations modulo 8 [[Car22]]. The articles do
not describe how wires are routed or whether the logic is optimised; the largest machine is a small
processor; correctness is shown by running the pattern; the program was not published at the time of
the second article. This is the nearest work to the README's first conjecture that the search found,
and the only one that computes delays.

**Programs onto one machine.** Two projects compile programs, not circuits. Quest for Tetris
compiles a language through an assembly into a memory beside a processor that is built in a rule of
eight states, each cell of which then becomes a metapixel of Life. Its write-up describes scripts
for the memory and for the metapixels, and none that generates the processor [[QFT]]. APGsembly
compiles a finite-state program into a pattern that is attached to units built beforehand, under a
clock slow enough for every answer to have arrived [[APG]].

**One verified compiler.** [[MC25]] build the Game of Life inside the Game of Life from logic
circuits and prove the construction in HOL4, with the delays of signal propagation respected. The
circuit is one fixed machine; the result takes an initial state and returns a version of it made of
mega-cells. Its gates start from those of [[Car20]]. A talk by its first author says that the
project touches the verification of placement, routing and timing, which he suspects interactive
theorem provers had not explored before [[Myr23]].

**From a netlist, for a cellular automata machine.** A thesis of 1997 on the cellular automata
machine CAM-8 describes, in its abstract, a logic synthesis program that lays out circuits
automatically: from a netlist and an optional state transition table made with standard tools, and
the topology of the machine, it generates a bit pattern for the circuit and a lookup table
[[Agin97]]. The thesis could not be opened. A paper on the same machine, which credits one of its
circuits to the author of the thesis, was read in its place [[Mar95]]. There logic is simulated as a
sea of gates, one gate at a site with routing bits stored beside it, and a circuit is laid out as a
pipeline that the machine updates row by row, so that one scan carries the data through all its
stages. The paper says that this rests on the sequential updating of that machine and does not carry
over to machines that are fully parallel. It is the earliest automatic layout of a netlist for a
cellular automaton that the search found, and it is not a method for a synchronous rule.

**Cells that are gates.** In logic automata every cell is a gate that passes tokens to its
neighbours. A thesis designs a library of such cells in 90 nm CMOS and a flow in which cells are
picked and placed [[Che09]]; the lowest level of programming is the explicit placement of cell types
and connections [[GDC10]]. The reader of both full texts found in them no mapper, no router and no
proof. The direction is also the other one: from a drawing of cells to silicon.

**From the description of a circuit, inside a proof.** For a variant of the sandpile automaton, any
Boolean circuit is embedded in an initial configuration by a constructor that takes the description
of the circuit and works in logarithmic space; the aim is to show that prediction is P-complete
[[MW24]]. By its title, an elementary automaton, rule 184, can implement any logic circuit
[[HKB18]].

**Cellular arrays of logic.** An older literature, found through zbMATH and known here by titles
alone, synthesises switching functions in arrays of identical cells: the realisation of Boolean
functions by one-dimensional iterative arrays of automata [[Mak70]], the synthesis of multivalued
cellular cascades [[Yoe70]], a universal cellular array [[Hua71]], an algorithm for the synthesis of
two-dimensional iterative systems [[Rev78]], a method for the synthesis of combinational switching
functions in a cellular structure [[Mon78]], a synthesis method for two-dimensional cellular arrays
[[Wro83]], cellular implementations of finite-state machines that diagnose themselves [[WGT81]], and
sequential circuits modelled with cellular automata [[ACM95]]. Whether the cells of these arrays are
set one by one, as in a programmable array, or obey one rule, as in a cellular automaton, the titles
do not say. This literature was not screened beyond its titles.

**Homogeneous structures.** A second round in zbMATH brought the Soviet literature under this name.
Five of its works were read in their reviews there, the rest is known by titles. A survey by two of
its authors calls homogeneous structures a discrete model of automaton character that describes both
the temporal and logical and the spatial side of processes, and a model of homogeneous computer
systems; its four sections are on the analysis of the behaviour of autonomous structures, on their
synthesis, on experiments and completeness for structures with inputs and outputs, and on the
complexity of computations in them [[KP91]]. In this reviewer's reading, the name thus covers
automata under one rule and, as in [[BKC73]], arrays of identical logic elements.

Three papers lay circuits into such structures. An algorithm embeds, in planar homogeneous
structures, combinational circuits of elements with at most four inputs [[Chi71]]. Any logical
network with n inputs and n outputs can be embedded in a planar strip of width n + 2 that consists
of NOR elements alone, and with n inputs and m outputs in one of width 2 + max(n, m); the reviewer
notes that techniques of realisation are not discussed [[BKC73]]. The optimisation of a logical
network in a homogeneous structure is posed as the search for a shortest connecting network, with
lengths in units that take into account the relative positions of the nodes of the network's graph
and its adjacencies, and necessary conditions for such a network are proved [[Ign71]]. In the second
of these the cells of the structure are logic elements. How a cell is told what to do, by a state
under a rule or by a setting from outside, and whether delays are counted, the reviews do not say.
These papers are of the same years as the titles on cellular arrays of logic named above, and
decades older than the compilers for the Game of Life.

By their titles alone, from the same literature: the simplest strip structures [[BC71]]; the
analysis of automata embedded in isotropic logical homogeneous structures [[Mel71]]; the analysis of
the logical functions that are realised in homogeneous structures [[Abr67]]; the realisation of
symmetric functions by homogeneous arrays [[Pet73]]; computing media with simple cells [[Fet73]]; a
monograph on the foundations of the theory [[KPB90]]; and an earlier survey in English [[Ala74]].
Together with the cellular arrays of logic, what is unread of this literature is the largest gap of
this review that is known.

**Without timing.** Asynchronous automata remove the question of timing: the circuits embedded in
them work under any delays. Delay-insensitive circuits have been embedded in an automaton of 5
states on the von Neumann neighbourhood [[LAP03]]; an asynchronous automaton of 15 states is
universal for computation and for construction [[TIP06a]]; one of 4 states and 14 transition rules,
in which signals move by random walks, implements any logic circuit, shown on a converter of 4 bits
[[XLC19]]; and one of 3 states and 10 rules, with a circuit of its own for the crossing of signals
[[FLH21]]. A general construction turns any synchronous automaton into an asynchronous one from
which the behaviour of the first can be recovered [[Neh03]].

**Rules searched for gates.** Evolutionary algorithms have searched the space of rules for automata
that simulate logic gates by collisions of gliders [[SBCC04]], [[SB08]]. In the second, read in
full, the rule is what is searched, among rules of two states on the Moore neighbourhood that keep a
known glider gun; the test of a rule is one collision of two glider streams compared with a target
picture; AND gates were found for 279 of 751 guns, and the rules are called candidates for
universality, not universal. Gates for logical universality have been built from glider guns in a
rule found by search [[GSW15]], in one whose glider gun emerges spontaneously [[GW17]], and in one
derived from another rule by a small change [[GW19]]. Circuits evolved in Wireworld have been
analysed for how they keep memory [[BH25]].

**What was not found.** A flow that takes a netlist to a pattern of a given synchronous rule with
logic optimisation, mapping onto a library whose cells differ in latency, delays chosen for the
least latency, and a proof. The nearest are [[Car20]] and [[Car22]], automatic and without proofs;
[[MC25]], verified and for one fixed machine; [[Agin97]]; and the two compilers of programs. The
literatures on cellular arrays of logic and on homogeneous structures may hold more. What was read
of the second embeds circuits in planar structures of logic elements [[Chi71]], [[BKC73]]; the
reviews speak of no rule and of no delays.

### 4.2 Field-coupled nanocomputing

In quantum-dot cellular automata information passes from cell to cell through clocked zones, and a
signal is held in every zone it crosses [[NK01]]. Nanomagnet logic [[WWS19]] and silicon dangling
bonds [[WNW22]] are counted in the same class of technologies, field-coupled nanocomputing.
Placement and routing are harder there than in CMOS for reasons of synchronisation: paths have to
balance, and paths that part and meet again have to agree [[FFN21]]. This is the medium nearest to a
cellular automaton of radius 1 that has a design flow.

**The flow.** An open framework holds physical design and technology mapping [[WWS19]]. Placement
and routing of a given netlist are solved exactly by SMT, with a constraint that the paths into a
gate match, which can be switched off to trade area for throughput; the largest layouts reported
have about 49 tiles and take up to 5 131 seconds [[WWG18]]. A scalable method handles some 40 000
gates in seconds where the state of the art before it took hours for some 20 [[WWS19b]]. Later
methods place and route by orthogonal graph drawing without balancing the netlist first [[WWS20]],
by A* search [[HWW24a]] and by reinforcement learning, whose authors put the limit of the exact
approach at about 40 gates [[HWS24]]. A tool for refinement by hand exists because, by its abstract,
efficient results still need refinement by an expert: a designer cut the area of the best known
layout of one benchmark by over 15 % in under a minute [[HWW25]]. A benchmark collection reports
layouts smaller in area than any made before it [[HWW24b]]. The first placement at the level of
cells dates from 2004 [[RLN04]].

**The framework, read at its source.** The framework of [[WWS19]] is developed in the open [[FIC]].
Logic synthesis is left to two outside libraries; of its own it has passes that replace fan-out by
trees, balance a network with buffers and remove crossings. Physical design has the exact method,
the method by orthogonal drawing, a search over partial layouts, a planar method, an assignment of
clock numbers and passes after layout. Verification is a check of design rules and a check of
equivalence by satisfiability. Three things stand in the source that no abstract says. The checks of
equivalence and of throughput do not accept a layout with a loop. The method of [[WHW21]], below, is
no longer part of the framework: its upgrade notes send those who used it to the exact method. And
no pass writes a proof that a second program could check; the equivalence check answers that two
designs differ, that they agree, or that they agree with different throughput, and a search of the
repository for certificates found none.

**One clocking scheme.** The scalable methods of the framework work under one scheme, called 2DDWave
there [[FIC]]. Its authors proposed a two-dimensional scheme that uses the propagation of logic
developed for systolic arrays [[VOL06]]; under it information flows to the east and to the south
only [[FIC]]. The method by orthogonal drawing ends in polynomial time for networks whose nodes have
at most three connections, with layouts far from the least area [[FIC]]. A search over partial
layouts expands the cheapest first [[HWW24a]], [[FIC]], for cost objectives that the caller may set
[[HWW25c]]. A planar method places every level of a balanced network on one anti-diagonal
[[HWHW25]], [[FIC]], after crossings are removed. A method of 2007 removes all crossings of a design
by duplicating gates, as few as it can, because coplanar crossings are held to be hard to fabricate
[[CCH07]]; a flow of 2026 chooses, level by level, between duplicating nodes and logic that emulates
a crossing [[HWW26]], which in the framework is three XOR gates or a deeper network of AND, OR and
NOT [[FIC]]. An optimisation after layout moves gates against the flow and removes cuts of excess
wire [[FIC]]: the area falls by 50.79 % and by 20.00 % on average on the layouts of two methods
[[HWW23]], and by 45.58 % on average in a scalable form that handles more than 20 million tiles
[[HWW25b]]; the removal of cuts lowers the number of wire segments by 20.13 % and the critical path
by 19.84 % on average [[HWW24c]]. A router for several signals at once enumerates candidate paths,
colours the graph of their conflicts, and reports the connections that cannot be routed [[WW22]],
[[FIC]]. Clock numbers can be assigned by satisfiability after placement and routing, with no scheme
given beforehand, for layouts of up to half a million tiles [[WDW24]].

**Synchronisation as a choice.** That all signals of a circuit arrive together is no mandatory
requirement of clocked field-coupled designs, and a considerable restriction for sequential and
large ones [[STW18]]. Giving it up is reported to make designs about 70 % smaller while the
throughput falls by a similar share, and interconnections are reported to take up to 75 % of the
area [[STS20]]. The verification of the framework accordingly tells two equivalences apart, with
equal and with different throughput [[WWS20b]], [[FIC]]. The README holds the period at 1, which is
the opposite choice.

**What the README takes over** is the discipline of the one scheme, as monotone layouts. In a rule
on the von Neumann neighbourhood whose wires take a generation a step, the timing of a layout whose
wires all run with one diagonal does not depend on where its tiles are placed: this is Proposition 7
of the README, which is derived there and is not taken from a source. With it come the constructions
in topological order, the routing of a window by conflicts, and compaction by moving gates and
removing cuts. Two further things are taken over for rules other than Hutton32b, by the decision of
the author of the crate. The removal of crossings and the planar flow, for rules whose crossing
costs time or has to be built of gates; in Hutton32b, by the reference, a crossing costs no time.
And relaxed synchronisation, for rules without a light-cone basis or with costly delays: the README
gives it a proposition of its own, on inputs that are held, and keeps the period of Hutton32b at 1.
Not taken over: the assignment of clock numbers by satisfiability, since the potentials of the
README are a linear program, and the uniform tile, which costs latency.

**Logic, placement and routing in one formulation.** [[WHW21]] decide the logic structure, the gate
of every tile, the placement and the routing together, by SAT, for a given truth table, a given
clocking scheme and a given size of layout. The reader of the full text reports: the largest
benchmark circuit solved, of 18 tiles, took 331 seconds; functions of three inputs need up to 32
tiles; three benchmarks ran into a limit of two hours; cycles are excluded by clauses; and the text
describes no clause that makes path lengths equal, though it states the requirement.

**Loops.** [[NK01]] design by hand a processor and state machines for quantum-dot cellular automata.
The reader reports a feedback path of 16 clock zones, four clock cycles long, that carries four
computations in turn; the abstract speaks of a potential for multithreading that comes for free.
Where the feedback of a state machine is longer than a clock, the remedies are a shorter path, all
state bits in one zone, or inputs delayed to match. A method of 2026 places and routes sequential
circuits with their feedback under timing constraints, for up to sixteen state bits, and tells
successive updates in one clock phase apart by absolute indices of clock steps [[LXM26]]. For
multiplexers, which have no feedback, another method of 2026 inserts detours of wire that the
clocking permits, to make absolute arrival times equal [[GSM26]].

**Libraries.** For silicon dangling bonds, a library of gates on hexagonal tiles was joined to
automatic physical design [[WNW22]]. The design of such gates was then mostly manual work, by the
abstract of [[DWW23]]. Gates have since been designed by reinforcement learning [[LNF22]] and by
exhaustive search [[DWW23]], [[DWN26]], which Section 4.4 takes up.

### 4.3 Synthesis with proofs

**Tools verified once.** A logic synthesis system built on weak division was proved correct in
Nuprl; the proof found errors in the implementation [[AL91]]. Compilers from functions in
higher-order logic to clocked synchronous hardware produce a correctness theorem with each circuit,
and hand their Verilog to standard tools [[GIO06]], [[SOI07]]. A compiler for a simplified Bluespec
is certified in Coq [[BC13]]. High-level synthesis from C to Verilog is verified in Coq [[HPR21]],
with schedules checked by a verified validator [[HW24]]. Lutsig compiles Verilog to netlists mapped
to the lookup tables of a class of gate arrays, in HOL4 [[Loo21]]; its reader reports that the last
covering by lookup tables comes from an unverified mapper and is validated with every run, and that
placement, routing, clocking and the bitstream are left to unverified tools.

**Certificates with every run.** A combinational equivalence checker can give one resolution proof
for its whole run, rewriting included, which a small program checks [[CMBK07]]. Proof-carrying
hardware sends such a proof along with a module [[DKP09]], and inductive invariants for sequential
circuits [[IPW17]]. Model checking by k-induction is certified by a witness circuit with a simple
inductive invariant, checked by SAT and one simple quantified formula [[YBH21]], and later without
the quantified formula [[YFB22]]. Certificates became mandatory in the hardware model checking
competition, and the winner that gives them outperformed the previous state of the art, which gave
none [[FYP25]]; the checkers are described in [[FY26]]. Equivalence after retiming followed by
sequential resynthesis now has certificates of this kind [[SS26]]; its authors know of no other
dedicated certifying equivalence checker, by its reader's account, the proof of [[CMBK07]] being for
combinational circuits. Invariants can be carried back through transformations of a model to the
model as it was [[CCP26]]. For satisfiability itself, a proof format in which every line names the
clauses that justify it is checked by programs that are themselves verified in Coq and in ACL2; the
second verified 212 of 225 proofs of a benchmark set [[CHH17]]. Merging of sequentially equivalent
nodes with an independent prover is [[MCBJ08]], which the README cites.

**Mapping as program synthesis.** Technology mapping onto complex primitives of gate arrays has been
posed as the completion of sketches by a solver, with guarantees of correctness that its authors say
no other tool gives [[SKC24]].

**Placement, routing, timing.** Layouts that are placed by hand or by a generator, not by an
automatic placer, have been verified: a framework describes parametrised hardware libraries with
their layout, by explicit coordinates or by directives such as one component beside another, and the
correctness of the layouts that are generated is proved in higher-order logic with Isabelle, for a
range of circuits mapped to gate arrays [[Pel06]]. Its summary gives as the motive that placement by
hand does better than automatic place and route. Which properties of a layout count as its
correctness, the summary does not say. [[MC25]] verify circuits in Life whose gates have places and
whose wires have delays. Against these stand tests: of 57 316 random netlists given to a commercial
place-and-route engine, about 3.3 % came back not equivalent, two errors in logic optimisations done
during place and route were isolated, and the authors, who know of no earlier work that examines
such engines directly, say that their method cannot check the decisions of placement and routing
themselves [[CDW26]]. A testing framework for the logic synthesis tools of gate arrays is [[ZXL25]].

**Other circuits.** An optimiser for quantum circuits is verified in Coq, with a mapper that inserts
swaps for a device and is proved to respect its connectivity [[HRH21]]. A compiler to reversible
circuits is verified in F* [[ARS17]].

**A caution.** An audit of hardware verification in Lean 4 replayed 14 294 theorems of twelve
projects and found none whose main result was both checked by the kernel alone and about the
hardware artefact itself and not a model of it [[Mah26]]. It is a preprint by one author.

By their titles alone: an automata theory dedicated towards formal circuit synthesis [[EK95]], a
hardware synthesis methodology modelled in Isabelle [[BF96]], and an abstraction algorithm for the
verification of generalised C-slow designs [[BTA00]].

**What was not found.** A certificate, or a verified tool, for automatic placement, for routing or
for timing analysis of ordinary hardware; and any flow in which every stage down to the layout gives
one.

### 4.4 Cells and patterns found by search

**Logic networks.** Exact synthesis by SAT serves logic optimisation and technology mapping, with a
runtime that is hard to predict [[HSMD20]], [[HSM18]]. It finds optimum networks, and it takes
constraints that heuristic synthesis does not guarantee, such as low depth with a limit of fan-out
in majority networks for small functions [[TSZ17]]. A database of its results serves rewriting
[[PZY25]]. Local improvement by SAT resynthesises a subcircuit of several outputs under the
don't-cares of a window that encloses it, and so brings exact synthesis to some of the largest
circuits of a benchmark suite [[RSS24]]; the step is the README's re-synthesis of a window, for
netlists.

**Transistor layouts of standard cells.** Placement and routing inside a cell are solved together by
optimisation modulo theories [[PLK20]] and, with global routing, by SMT for cells of minimal area
[[JK21]]. Folding, the partition into rows and placement are joined for cells of several rows
[[CSC24]]. An industrial flow places with guaranteed routability and routes all nets at once by
mixed-integer programming [[CHS20]].

**Gates for media of molecules and atoms.** [[CCTP08]] use abstraction, model checking and symbolic
representation of states to discover structures that compute, and obtain a complete library of
combinational gates for molecules of carbon monoxide on copper; the abstract says that the
techniques are also applied to cellular automata with asynchronous timing. Its reader could open the
forerunner [[CCT06]] alone: there the tool returns every placement of molecules on a small grid that
behaves as a given gate, or shows that there is none, in minutes to hours for a gate. For silicon
dangling bonds, [[DWW23]] enumerate every arrangement of a few dots on a canvas inside a fixed frame
of input and output wires and keep those that a physical simulation of every input accepts: no gate
works with one dot, more than half with two, all with three. [[DWN26]] prune that search and reach
functions of three inputs. In both, by their reader, correctness is a simulation in a physical model
and not a proof, and minimal means fewest dots for the given frame.

**Patterns in Life.** Spaceships are found by a search over a graph related to the de Bruijn graph
of the rule; the paper claims no proof that a pattern does not exist [[Epp02]]. A thesis builds a
SAT solver on the grid of Life in place of the tree of an ordinary solver [[Bon19]]. A SAT solver is
also used through [[LLS]], and, by the title of [[NH21]], to compose objects. Objects are
synthesised from gliders by the methods that [[Nie03]] describes, so that they can serve as parts of
larger machines. The search of several decades for oscillators of every period ended in 2023
[[BCJ23]]. Structures that replicate themselves have been discovered by search [[LN96]].

**What was not found.** Search for logic tiles of a given synchronous rule under a contract of ports
and timing, with refutations for the smaller sizes. The asynchronous automata of [[CCTP08]] may be
the nearest; that part was not read.

### 4.5 The speed of computation

The theory asks which languages an automaton recognises in real time: in as many steps as the word
is long. The three classical classes of real time in one dimension have exact characterisations by
logics, which correspond to ways of deciding a language on a circuit laid on a square grid
[[GGT24]]. Two dimensions against one are compared in [[GP15]], and a thesis on automata in two
dimensions arrives at a linear speed-up theorem that holds for every neighbourhood [[Gra16]]. When
cells may pass only a fixed number of bits to their neighbours, there are strict hierarchies, and
one more time step gives a strictly larger class [[KM06]]. Lower bounds exist for shrinking
automata, whose cells can delete themselves, that work in less than linear time [[Mod20]]. Solutions
of the firing squad problem in minimal time, and bounds on their number of states, are surveyed in
[[CGL17]]. The journal version of that work has an infinite strict hierarchy in the number of
messages for real-time automata and a very dense hierarchy in time [[KM11]]. A linear speed-up
theorem says that an automaton that recognises a language in time n + 1 + R(n) can be replaced by
another that takes n + 1 + R(n)/k, for any k: the faster automaton gathers the cells k by k and then
computes in leaps of k steps [[MR92]]. A language is shown, by counting, not to be recognisable in
real time by one-way automata [[Ter96]]. Signals are studied for the functions that they can
construct, with some moves of data shown impossible [[MT99]]. An early paper relates one-dimensional
cellular automata to iterative automata and to Turing machines, finds them inherently faster than
both, and shows that nondeterministic bounded cellular automata recognise the context-free languages
in real time; the deterministic case is left open [[Smi72]]. By their titles alone: real-time
computation by iterative arrays of finite-state machines in n dimensions [[Col69]], iterative arrays
with small time bounds [[BKK00]], languages not recognisable in real time [[Nak08]], and a handbook
chapter on language recognition [[Ter12]].

These results concern words of growing length, classes of automata among which one may choose, and
remainders that a speed-up theorem shortens by building another automaton.

**The question was posed in 1987, in an asymptotic form.** *On the temporal complexity of Boolean
mappings realizations in two-dimensional homogeneous automata*, five pages in the proceedings of a
conference held in Kazan [[Pod87]]. By its review in zbMATH: the paper considers the realisation of
Boolean functions in two-dimensional homogeneous structures; it reduces the problem, in essence, to
that of storing information in such a structure so that it is read out in minimal time; it shows
that the need to take geometry into account is the main difference from the same problem for
ordinary logical networks; and it presents an asymptotically optimal solution. The review does not
say whether the structure is given or chosen, nor in which parameter the solution is asymptotic. The
full text was not read: its publisher's site was out of service. zbMATH classes the paper under
cellular automata and under switching theory. Its author wrote, with Kudryavtsev and Bolotov, the
monograph on homogeneous structures [[KPB90]] and, with Kudryavtsev, the survey whose fourth section
is on the complexity of computations in them [[KP91]]; earlier titles of his are on the time for
which configurations exist in homogeneous structures [[Pod75]] and on universal homogeneous
structures [[Pod78]]. Other titles of this literature: the complexity of parallel algorithms defined
by homogeneous structures [[AO75]], of computations in one-dimensional iterative structures
[[Kuz72]], of testing primality by homogeneous structures [[Ste03]], of growing figures in them
[[Dou01]]; the completeness of simple homogeneous structures [[BC79]]; and, lately, a lower bound on
the complexity of a cellular automaton that solves a search problem [[VG23]]. That a homogeneous
structure can be a cellular automaton is supported by the survey's description and by how zbMATH
classes these records, [[Pod87]] under cellular automata among them. **Not found**: the exact form
of the question, which is the README's. The least number of generations that a given rule needs to
compute a fixed Boolean function between ports at a given distance, gate by gate. A reader asked
this question of nine sources on universality, on search and on real time, and found nothing on it
in those that it could open. In [[GG19]], an earlier paper by two of the authors of [[GGT24]], real
time is the first instant at which the output cell can have received every letter of the input, and
it defines classes of languages over words of every length. Two leads were not followed to their
sources: that no automaton is intrinsically universal in real time, and that real time plus a
constant can be brought down to real time, which would be done by another automaton with more states
and would say nothing of a given rule.

### 4.6 Mapping, retiming and placement together

**Retiming with placement.** Retiming changes a netlist so much that a gain may not survive
placement; coupling the two answers that [[NK01b]]. For gate arrays, retiming after placement uses
the delays that the placement gives, and the registers it adds are placed incrementally [[SB02]].
Simultaneous retiming and global placement gains 10 % in delay over placement followed by retiming
[[CY03]], and a global placer by recursive partition is guided by a timing analysis that counts on
the retiming to come [[CL04]]. For netlists that are heavily pipelined or C-slowed, retiming inside
the annealing of the placer gives critical paths 1.65 times shorter than retiming before placement
[[EH08]]; there, by its reader, wires are not registers and nothing requires arrival times to be
equal.

**Mapping with placement.** Mapping, placement and global routing of lookup tables are done in one
recursive partition [[TSO94]]. For trees, mapping and linear placement together have an exact
algorithm [[LSP97]], and placement for the least delay has an exact polynomial algorithm that
extends to mapping, with Lagrangian relaxation beyond trees [[LSH11]]. Mapping can be guided by a
placement of primitive gates [[PLL24]], and mapping decided together with the insertion of buffers
in dataflow circuits [[WRJ23]].

**Mapping with retiming** is [[MCCB07]], and **retiming with clock skew** a mixed-integer program
[[LPF99]]. Under all of it lies [[LS91]]: a retiming is a labelling of the vertices by integers, the
number of registers on a cycle does not change, and the retiming with the fewest registers is the
dual of a minimum-cost flow, with an optimum in integers.

**Loops.** [[LS91]] also treat the circuit in which every register is replaced by c registers, which
behaves as c independent copies that take turns. For circuits of unit delay they prove that a
circuit can be retimed to a period of at most c exactly when its c-slow version can be retimed to
hold a register on every edge. This is the interleaving of the README's Proposition 2, stated for
circuits in 1991. As a tool for gate arrays, C-slowing alone adds registers and no speed; the gain
comes from the retiming that follows, each stream becomes slower while the total rises, and the
initial values of registers that were moved backwards have to be found by satisfiability [[WMPW03]].
Shannon decomposition leaves a multiplexer alone on a loop, and retiming then moves registers into
the logic that was duplicated; it improves about half of the benchmarks tried [[STE07]].

**Regular arrays in space and time.** By their titles alone, from zbMATH: the automatic design of
systolic chips [[QG86]], the automatic design and partitioning of systolic and wavefront arrays
[[ND88]], the synthesis of linear array algorithms from nested loops [[LK88]], and the integration
of retiming with architectural floorplanning [[TTB00]]. As these titles suggest, systolic design
lays a computation out in a regular array of cells. This review judges it a likely relative of the
README's fourth aim, from the titles and not from a source read; it was not searched.

**Registers on wires.** When long wires are pipelined with flip-flops, the throughput of a design
with loops can change, and floorplanning can take that into its cost [[CM05]]. For a superconducting
logic in which every gate is clocked, a wire longer than its driver allows is a violation; retiming,
buffers on long wires and incremental placement repair it together, and the buffers are inserted on
every edge of a cut, which keeps paths balanced; the choice of the cut reduces to a maximum
topological cut and is solved exactly in polynomial time [[ALR26]].

**What was not found.** Mapping, retiming and placement all together: [[WHW21]] joins logic,
placement and routing, without retiming; its framework no longer holds the method [[FIC]]. And any
exact method for a medium in which wire length is the only source of delay and loops have to close
exactly.

### 4.7 Paths that must balance

**Wave pipelining** is surveyed in [[BCKL98]] and the subject of a book [[GLC93]]; a paper of 1978
is, by its title, on the effective pipelining of digital systems [[JA78]]; a netlist can be balanced
with a commercial tool and scripts [[KK03]]. For technologies built on majority gates, wave
pipelining is automated on majority-inverter graphs, with gains in throughput per power of 23, 13
and 5 times for three technologies [[ZDT17]]; its reader reports that every path from input to
output gets the same length, at a cost of two to four times the size of the netlist in buffers. Spin
waves operated in pulses allow it too [[MVA21]].

**Single flux quantum.** Mapping that keeps the levels of the inputs of a gate close is [[PP19]]; a
mapper that minimises depth and the overhead of balancing is [[PSP19]]. Complex cells and retiming
are added in [[KP18]], mapping on graphs of XOR and AND under the constraints of balancing and
fan-out in [[TD24]]. Clocking in n phases cuts the cost of balancing, since a gap of q stages then
needs q/n registers, rounded down, and it divides the throughput by n; the phases are assigned by a
constraint solver [[BD24]]. A cell that computes a full adder in about half the area needs its three
inputs in three different stages, which the assignment of phases provides [[BYD24]].

**Adiabatic quantum-flux-parametron.** Here splitters are clocked too [[AB24]], and path balancing
and fan-out are constraints of logic optimisation [[TLRD21]]. Buffers and splitters are inserted by
a framework [[CCR19]], optimally for each wire by dynamic programming [[HCT21]], and for circuits in
which phases may be skipped [[AB24]]. The insertion is a scheduling problem [[LRD21]]: a least
network corresponds to a best assignment of depths, and an SMT formulation finds the global optimum,
which finished on 9 of 21 benchmarks, the largest of 880 gates [[LRD22]]. If a buffer could drive
any number of gates, retiming for the fewest registers would give the fewest buffers in polynomial
time; with splitters of limited capacity it is used as a heuristic, after an insertion of optimal
depth [[TD23]]. Fan-out bounds with balanced paths have an integer program whose optimum serves as
ground truth for heuristics [[MD24]]. A whole flow from register transfer level to layout is
reported by its authors [[MPS22]].

**The state of it**, by a review of 2024 read in full: the tools do not yet give a comprehensive
flow; placement is not part of synthesis; for sequential circuits of the second family, balance is
required only modulo the number of phases, which removes most buffers [[BLT24]]. The other works on
superconducting logic that were read in full, [[LRD22]], [[TD23]], [[BD24]], [[BYD24]] and
[[ALR26]], each define the network as acyclic.

**What this is for the project.** The padding of the README's Section IV-C is this problem, with two
differences. There it is mostly counted in logic levels, here in cells of a plane; [[ALR26]] begins
to count the length of wires. And there registers are added on edges at will, where here a path has
to be found for them. Duty and fill, as the README defines them, were not met as objectives in these
works; the nearest is the count of buffers.

### 4.8 Universality

**What it means.** Surveys set out the notions: Turing universality, intrinsic universality, and the
simulation of Boolean circuits in two dimensions by which both are reached [[Oll12]], [[Oll09]]; an
earlier reading guide gives a chronology and a bibliography [[Oll08]]. A review of 2007 is, by its
title, on the circuit universality of two-dimensional cellular automata [[GG07]]. A survey of
reversible computing finds that very simple reversible systems and logic elements are universal for
computation or for logic [[Mor08]]. [[The21]] warns that there is no single way of being universal:
some automata embed computation that is efficient but bounded, others unbounded but not efficient,
and the embedding of Boolean circuits comes in two variants, transient and repeatable. It proves
that an automaton in two dimensions is intrinsically universal exactly when it simulates circuits of
AND and OR gates in the repeatable way: a circuit is a grid of blocks, each a gate or a piece of
wire, and every block of every valid configuration makes its transition after one fixed delay, so
that it can be used again. No crossing gate is needed. In the transient way a gate is good for one
use; that gives only that prediction is P-complete, and an automaton on the von Neumann
neighbourhood, the signed majority rule, has it without being intrinsically universal. By these
definitions, as the reader of the full text reports them, a basis in the sense of the README, whose
tiles serve every slot, is of the repeatable kind.

**Small universal rules.** Two states on the von Neumann neighbourhood [[Ban71]]; rule 110
[[Coo04]]; six states in one dimension, in a paper that formalises intrinsic universality and shows
it strictly stronger than computational universality [[Oll02]], and later four [[OR11]]; three
states on a hexagonal tiling, with the basic elements of digital circuits [[GG01]]. Rule 110
simulates Turing machines in polynomial time, so that predicting it is P-complete [[NW06]]. By their
titles alone: the weak universality of an automaton of five states on the von Neumann neighbourhood
that conserves a number [[IKI22]], and the complexity of signed majority automata in two dimensions
[[GMP18]].

**How it is proved.** By a set of gadgets. A recent technique makes such proofs modular: networks
are glued from gadgets, which gives a short proof that networks of the rule of Life are strongly
universal [[RT24]], within a theory of intrinsic simulation for automata networks [[RT24a]].

**How it is refuted.** With difficulty. Intrinsic universality is undecidable and recursively
enumerable: it is proved by showing that the rule simulates one fixed universal automaton, and no
general method is known for proving that a rule is not universal [[Oll09]]; the problem in one
dimension is the subject of [[Oll03]]. Communication complexity gives necessary conditions in one
dimension: three problems about the automaton must need communication that grows linearly with the
input, and an intrinsically universal automaton cannot be expansive, linear or reversible
[[GMRT11]]. A tutorial explains the connection: there are problems for which an intrinsically
universal automaton must have maximal communication complexity [[BR21]]. These conditions are
asymptotic. The paper gives no test to run on a rule table, and it excludes three elementary rules
by proofs made by hand. Among freezing automata, in which a cell can only fall in an order of
states, and for universality within that class: none in one dimension, none with a single change of
state on the von Neumann neighbourhood, none that is monotone, while universal ones exist with two
changes [[BMO18]].

**What was not found.** A universality proof of a rule that a machine checks, or a search that
itself yields such a proof. The nearest is [[MC25]], which proves that Life simulates itself, not
that it is universal. Evolutionary search finds rules with gates (Section 4.1); a universal
automaton is reported as discovered by it [[SBCC04]]; in [[SB08]] it stops at the evidence of one
simulation. The theorem of [[The21]] says what a proof has to establish in two dimensions.

### 4.9 Construction

Machines that construct are designs, not the output of a synthesis, as far as their abstracts tell:
[[Pes95]] and [[Hut10]] in synchronous rules; a universal constructor on a self-timed automaton with
39 rules [[TIP06b]]; self-replication that is reliable under asynchronous updating [[LAP07]];
self-reproduction in a reversible cellular space [[MI96]]; a universal Turing machine that
replicates and repairs itself on a multicellular array [[RMS00]]. A review is [[SN24]]; by its
title, [[RCL98]] is on cellular automata models of self-replicating systems. One thing has been
automated: structures that replicate themselves have been discovered by search and not designed
[[LN96]]. No work was found that synthesises a constructing circuit from a description.

## 5. The aims against the literature

| Aim of the README (Section VIII) | Nearest work found | What it leaves |
|---|---|---|
| 1. A flow that proves every stage | Verified tools for logic minimisation [[AL91]] and for Verilog to mapped netlists [[Loo21]]; certificates for combinational [[CMBK07]] and sequential optimisation [[SS26]]; verified circuits with places and delays in Life [[MC25]]; layouts placed by hand or by generators, verified in Isabelle [[Pel06]] | Certificates for mapping onto tiles, placement, routing and timing, checked against the rule |
| 2. A library derived from the medium | Gates by model checking [[CCTP08]], by enumeration with physical simulation [[DWW23]], layouts of standard cells by solvers modulo theories [[PLK20]], [[JK21]]; rules with gates by evolution [[SB08]]; windows of netlists resynthesised by SAT [[RSS24]] | Tiles of a given synchronous rule under contracts of ports and timing, with refutations |
| 3. The speed of logic | An asymptotically optimal solution for the time of realising Boolean functions in two-dimensional homogeneous structures [[Pod87]], from a school with a monograph [[KPB90]]. The theory of real time [[GGT24]], [[KM06]], [[MR92]] asks another question | The exact question: a given rule, single gates, generations counted |
| 4. Space and time as one problem | A logical network optimised as a shortest connecting network in a homogeneous structure [[Ign71]]; logic, placement and routing in one SAT formulation, for a few gates, clocking given, no loops [[WHW21]], since dropped by its framework [[FIC]]; pairs of stages [[CY03]], [[LSH11]], [[MCCB07]], [[ALR26]]; delays on wires from a linear system, in Life [[Car22]]; feedback placed and routed under timing constraints [[LXM26]] | An exact method with wire length as the delay and loops that close exactly; sizes beyond a few gates |
| 5. Full pipelines | Path balancing at least cost [[LRD22]], [[TD23]], [[MD24]]; balance traded for throughput [[BD24]], [[WWG18]]; loops filled by interleaving [[LS91]], [[NK01]], [[WMPW03]] | Duty and fill as objectives of a layout in a plane, which the works read do not state |
| 6. Universality by certificate, for many rules | The exact criterion in two dimensions [[The21]]; Life proved to simulate itself [[MC25]]; search for rules with gates, tested on one collision [[SB08]]; modular proofs [[RT24]]; necessary conditions in one dimension [[GMRT11]] | A universality proof checked by a machine, a search that yields one |
| 7. Circuits that build circuits | Constructors as designs [[Pes95]], [[Hut10]], [[TIP06b]]; replicating structures found by search [[LN96]] | Synthesis of a constructing circuit from a description |

Three aims have prior art in another medium that the README did not name: 2, 4 and 5. None was found
reached in a synchronous cellular automaton. Aim 3 was posed in 1987 in an asymptotic form
[[Pod87]]; of aim 7, only the search for replicating structures was found. The question before the
aims, whether circuits have been laid into a plane of cells by a method, has answers of 1971 and
1973 for homogeneous structures of logic elements [[Chi71]], [[BKC73]], long before the compilers
for the Game of Life [[Car20]], [[MC25]].

## 6. What the review changes in the README

The sections are those of the README as it stands now, a paper with sections in Roman numerals.

1. Section IV-B names the theorem of [[LS91]] on c-slow circuits as the classical form of
   Proposition 2 (c), and [[NK01]] beside it: interleaving in a cellular medium, by hand, in 2001.
2. Section II-A describes the compiler of [[Car20]] and [[Car22]] as the readers found it, and says
   what was not found.
3. Section VI-C states the criterion of [[The21]] in place of a looser reference to [[Oll09]].
4. Section II-B gains field-coupled nanocomputing as the nearest technology.
5. Section II-A names [[Tha70]] as the oldest relative of a basis.
6. Section VIII names under each aim the work found here, and says what the search was. Under the
   third aim it states what [[Pod87]] did, by its review, and what is left of the aim.
7. Section VII-C takes over the discipline of one clocking scheme of field-coupled nanocomputing
   [[VOL06]] as monotone layouts, with a proposition of its own on their timing, and Section VII-F
   names the constructions [[WWS19b]], [[HWW24a]], the routing by conflicts [[WW22]] and the
   compaction [[HWW25b]], [[HWW24c]] as models. Section V-B cites what relaxing synchronisation is
   reported to cost [[STS20]]. For rules other than Hutton32b, Section VII-F adds crossings that
   cost, with the planar flow [[CCH07]], [[HWW26]], [[HWHW25]], and Section VII-E adds relaxed
   synchronisation [[STW18]], with a proposition of its own on held inputs.
8. The reference list gains the works that these changes cite, and marks for each how it was read.

## 7. What is left to read

- [wanted-fulltexts.md](wanted-fulltexts.md): the works whose full text would settle something, with
  the question for each. First among them [[Pod87]] and the survey [[KP91]], of which the reviews
  were read and the texts were not; then the part of [[CCTP08]] on asynchronous cellular automata,
  [[Agin97]], [[Muk68]] and [[AL91]]. Five works with open copies were refused to the readers by the
  repositories that hold them and are on that list too.
- [zbmath-queries.md](zbmath-queries.md): the queries that were run in zbMATH by hand. Its records
  were screened by title alone, and few have an abstract on file. The two literatures that it
  revealed, homogeneous structures and cellular arrays of logic, are still to be read: their reviews
  in zbMATH first.
- The papers behind the methods taken from the framework `fiction` were read in their abstracts and
  in the documentation of their implementations. Their full texts come next: [[HWW25b]], [[HWW24c]],
  [[WW22]], [[HWW24a]], [[WWS19b]].
- The databases of the publishers of design automation were not searched directly. A search there
  for placement and routing with proofs, and for retiming with wire delay, is the most likely to
  find what this one missed.

## 8. References

After each entry: how it was read (Section 3.5).

- [[AB24]] R. S. Aviles, P. A. Beerel. A Joint Optimization of Buffer and Splitter Insertion for
  Phase-Skipping Adiabatic Quantum-Flux-Parametron Circuits. *IEEE 42nd International Conference on
  Computer Design (ICCD)* pp. 534-541, 2024. Read: abstract.
- [[Abr67]] N. A. Abramova. On the analysis of logical functions being realized in homogeneous
  structures. *Vychislitel'nye Sistemy, proceedings of a symposium, Novosibirsk 1966* pp. 172-176,
  1967. Read: record.
- [[ACM95]] D. Alovisio, S. Cianchini, E. Macii, M. Poncino. Modelling sequential circuits with
  cellular automata. *International Journal of Systems Science* 26 (7), pp. 1415-1428, 1995. Read:
  record.
- [[Agin97]] R. Agin. Logic simulation on a cellular automata machine. *Thesis, Massachusetts
  Institute of Technology*, 1997. Read: abstract.
- [[AL91]] M. Aagaard, M. Leeser. A formally verified system for logic synthesis. *IEEE
  International Conference on Computer Design (ICCD)* pp. 346-350, 1991. Read: abstract.
- [[Ala74]] V. Aladyev. Survey of research in the theory of homogeneous structures and their
  applications. *Mathematical Biosciences* 22, pp. 121-154, 1974. Read: record.
- [[ALR26]] R. S. Aviles, Z. Liu, S. Razmkhah, M. Pedram, P. A. Beerel. RIVERPlace: Repairing
  Interconnect Violations with Efficient Retiming and Incremental Placement for AQFP Circuits.
  arXiv:2608.13780, 2026. Read: full text.
- [[AO75]] V. Alad'ev, O. Osipov. About the complexity of parallel algorithms defined by homogeneous
  structures. *Izvestiya Akademii Nauk Èstonskoĭ SSR. Fizika. Matematika* 24, pp. 166-172, 1975.
  Read: record.
- [[APG]] Esolang wiki. APGsembly. *Wiki page, as it stood on 2026-12-24*. Read: web page.
- [[ARS17]] M. Amy, M. Roetteler, K. M. Svore. Verified Compilation of Space-Efficient Reversible
  Circuits. *Computer Aided Verification (CAV 2017), Lecture Notes in Computer Science* pp. 3-21,
  2017. Read: abstract.
- [[Ban71]] E. R. Banks. *Information Processing and Transmission in Cellular Automata.* PhD thesis,
  Massachusetts Institute of Technology, January 1971. Project MAC report MAC TR-81. Read: abstract.
- [[BC13]] T. Braibant, A. Chlipala. Formal Verification of Hardware Synthesis. *Computer Aided
  Verification (CAV 2013), Lecture Notes in Computer Science* pp. 213-228, 2013. Read: abstract.
- [[BC71]] V. P. Bityutskij, V. P. Chistov. Einfachste Bandstrukturen. *Izvestiya Akademii Nauk
  SSSR, Tekhnicheskaya Kibernetika 1971* (6), pp. 126-130, 1971. Read: record.
- [[BC79]] V. P. Bityutskij, V. P. Chistov. Completeness of simple geometrically homogeneous
  structures. *Engineering Cybernetics* 17 (1), pp. 77-84, 1979. Read: record.
- [[BCJ23]] N. Brown, C. Cheng, T. Jacobi, M. Karpovich, M. Merzenich, D. Raucci and others.
  Conway's Game of Life is Omniperiodic. arXiv:2312.02799, 2023. Read: abstract.
- [[BCKL98]] W. P. Burleson, M. Ciesielski, F. Klass, W. Liu. Wave-pipelining: a tutorial and
  research survey. *IEEE Transactions on Very Large Scale Integration (VLSI) Systems* 6 (3), pp.
  464-474, 1998. Read: abstract.
- [[BD24]] R. Bairamkulov, G. De Micheli. Towards Multiphase Clocking in Single-Flux Quantum
  Systems. *Asia and South Pacific Design Automation Conference (ASP-DAC)* pp. 582-587, 2024. Read:
  full text.
- [[BF96]] D. Basin, S. Friedrich. Modeling a hardware synthesis methodology in Isabelle. *Theorem
  Proving in Higher Order Logics (TPHOLs '96), Lecture Notes in Computer Science, Springer* pp.
  33-50, 1996. Read: record.
- [[BH25]] C. Bohm, A. Hintze. Towards Understanding Evolved Memory Retaining Circuitry in the
  Wireworld Cellular Automaton. *IEEE Symposium on Computational Intelligence in Artificial Life and
  Cooperative Intelligent Systems (ALIFE-CIS)* pp. 1-9, 2025. Read: abstract.
- [[BKC73]] V. P. Bityutskij, Y. V. Kovalin, V. P. Chistov. The embeddability of logical circuits in
  planar homogeneous structures of bounded width. *Automation and Remote Control* 34, pp. 2020-2022,
  1973. Read: review on its zbMATH page.
- [[BKK00]] T. Buchholz, A. Klein, M. Kutrib. Iterative Arrays with Small Time Bounds. *Mathematical
  Foundations of Computer Science 2000 (MFCS), Lecture Notes in Computer Science, Springer* pp.
  243-252, 2000. Read: record.
- [[BLT24]] R. Bairamkulov, S.-Y. Lee, A. T. Calvino, D. S. Marakkalage, M. Yu, G. De Micheli.
  Technology-Aware Logic Synthesis for Superconducting Electronics. *Design, Automation & Test in
  Europe Conference & Exhibition (DATE)* pp. 1-6, 2024. Read: full text.
- [[BM05]] W. R. Buckley, A. Mukherjee. Constructibility of Signal-Crossing Solutions in von Neumann
  29-State Cellular Automata. *Lecture Notes in Computer Science, Springer* pp. 395-403, 2005. Read:
  summary on its zbMATH page.
- [[BMO18]] F. Becker, D. Maldonado, N. Ollinger, G. Theyssier. Universality in Freezing Cellular
  Automata. arXiv:1805.00059, 2018. Read: full text.
- [[Bon19]] J. Bontes. Searching for patterns in Conway's Game of Life. *Thesis, University of Cape
  Town*, 2019. Read: abstract.
- [[BR21]] R. Briceño, I. Rapaport. Communication complexity meets cellular automata: Necessary
  conditions for intrinsic universality. *Natural Computing* 20 (2), pp. 307-320, 2021. Read:
  summary on its zbMATH page.
- [[BTA00]] J. Baumgartner, A. Tripp, A. Aziz, V. Singhal, F. Andersen. An abstraction algorithm for
  the verification of generalized C-slow designs. *Computer Aided Verification (CAV 2000), Lecture
  Notes in Computer Science, Springer* pp. 5-19, 2000. Read: record.
- [[Bur70]] A. W. Burks. Von Neumann's self-reproducing automata. *A. W. Burks (ed.), Essays on
  Cellular Automata, University of Illinois Press* pp. 3-64, 1970. Read: record.
- [[BYD24]] R. Bairamkulov, M. Yu, G. De Micheli. Unleashing the Power of T1-cells in SFQ Arithmetic
  Circuits. *ACM/IEEE Design Automation Conference* pp. 1-6, 2024. Read: full text.
- [[Car20]] N. Carlini. *Digital Logic Gates on Conway's Game of Life, Part 1.* 2020. Read: web
  page, the five parts of the series, by a reader.
- [[Car22]] N. Carlini. Multiplexing Circuits on the Game of Life, Part 5. *Web page*, 2022. Read:
  web page, by a reader.
- [[CCH07]] A. Chaudhary, D. Z. Chen, X. S. Hu, M. T. Niemier, R. Ravichandran, K. Whitton.
  Fabricatable Interconnect and Molecular QCA Circuits. *IEEE Transactions on Computer-Aided Design
  of Integrated Circuits and Systems* 26 (11), pp. 1978-1991, 2007. Read: abstract.
- [[CCP26]] G. Cabodi, P. E. Camurati, M. Palena, P. Pasini. Manipulating Proof Certificate
  Invariants in the Presence of Model Transformations. *IEEE Access* 14, pp. 65572-65585, 2026.
  Read: abstract.
- [[CCR19]] R. Cai, O. Chen, A. Ren, N. Liu, N. Yoshikawa, Y. Wang. A Buffer and Splitter Insertion
  Framework for Adiabatic Quantum-Flux-Parametron Superconducting Circuits. *IEEE 37th International
  Conference on Computer Design (ICCD)* pp. 429-436, 2019. Read: abstract.
- [[CCT06]] J. Carmona, J. Cortadella, Y. Takada, F. Peper. From molecular interactions to gates: a
  systematic approach. *IEEE/ACM International Conference on Computer-Aided Design (ICCAD)* pp.
  891-898, 2006. Read: full text.
- [[CCTP08]] J. Carmona, J. Cortadella, Y. Takada, F. Peper. Formal methods for the analysis and
  synthesis of nanometer-scale cellular arrays. *ACM Journal on Emerging Technologies in Computing
  Systems* 4 (2), pp. 1-27, 2008. Read: abstract.
- [[CDW26]] O. Cosgrove, A. F. Donaldson, J. Wickerson. Finding and Understanding Bugs in FPGA
  Place-and-Route Engines. *ACM/SIGDA International Symposium on Field Programmable Gate Arrays* pp.
  23-33, 2026. Read: full text.
- [[CGL17]] T. Correa, B. Gustavo, L. Lemos, A. Settle. An Overview of Recent Solutions to and Lower
  Bounds for the Firing Synchronization Problem. arXiv:1701.01045, 2017. Read: abstract.
- [[Che09]] K. Chen. Circuit design for logic automata. *S.M. thesis, Massachusetts Institute of
  Technology*, 2009. Read: full text.
- [[CHH17]] L. Cruz-Filipe, M. J. H. Heule, W. A. Hunt, M. Kaufmann, P. Schneider-Kamp. Efficient
  Certified RAT Verification. *Automated Deduction (CADE 26), Lecture Notes in Computer Science* pp.
  220-236, 2017. Read: full text.
- [[Chi71]] V. P. Chistov. Embeddability of combinational circuits in planar homogeneous structures.
  *Automation and Remote Control 1971* pp. 1108-1113, 1971. Read: summary on its zbMATH page.
- [[CHS20]] P. Van Cleeff, S. Hougardy, J. Silvanus, T. Werner. BonnCell: Automatic Cell Layout in
  the 7-nm Era. *IEEE Transactions on Computer-Aided Design of Integrated Circuits and Systems* 39
  (10), pp. 2872-2885, 2020. Read: abstract.
- [[CL04]] J. Cong, Sung Kyu Lim. Retiming-based timing analysis with an application to mincut-based
  global placement. *IEEE Transactions on Computer-Aided Design of Integrated Circuits and Systems*
  23 (12), pp. 1684-1692, 2004. Read: abstract.
- [[CM05]] M. R. Casu, L. Macchiarulo. Throughput-driven floorplanning with wire pipelining. *IEEE
  Transactions on Computer-Aided Design of Integrated Circuits and Systems* 24 (5), pp. 663-675,
  2005. Read: abstract.
- [[CMBK07]] S. Chatterjee, A. Mishchenko, R. Brayton, A. Kuehlmann. On resolution proofs for
  combinational equivalence. *Annual conference on Design automation - DAC '07* pp. 600-605, 2007.
  Read: full text.
- [[Col69]] S. N. Cole. Real-time computation by n-dimensional iterative arrays of finite-state
  machines. *IEEE Transactions on Computers* C-18 (4), pp. 349-365, 1969. Read: record.
- [[Coo04]] M. Cook. Universality in Elementary Cellular Automata. *Complex Systems* 15 (1), pp.
  1-40, 2004. Read: abstract.
- [[CSC24]] S. Chung, H. Seo, H. Cho, K. Choi, T. Kim. Optimal Layout Synthesis of Multi-Row
  Standard Cells for Advanced Technology Nodes. *IEEE/ACM International Conference on Computer-Aided
  Design* pp. 1-8, 2024. Read: abstract.
- [[CY03]] J. Cong, X. Yuan. Multilevel global placement with retiming. *Annual Design Automation
  Conference* pp. 208-213, 2003. Read: abstract.
- [[DKP09]] S. Drzevitzky, U. Kastens, M. Platzner. Proof-Carrying Hardware: Towards Runtime
  Verification of Reconfigurable Modules. *International Conference on Reconfigurable Computing and
  FPGAs* pp. 189-194, 2009. Read: abstract.
- [[Dou01]] A. S. Doumov. On the complexity of figure growing in homogeneous structures.
  *Fundamental'naya i Prikladnaya Matematika* 7 (3), pp. 713-720, 2001. Read: record.
- [[DWN26]] J. Drewniok, M. Walter, S. Sze Hang Ng, K. Walus, R. Wille. QuickCell : Fast Automatic
  Design of Standard Cells for Silicon Dangling Bond Logic. *IEEE Transactions on Computer-Aided
  Design of Integrated Circuits and Systems* 45 (4), pp. 1769-1781, 2026. Read: full text.
- [[DWW23]] J. Drewniok, M. Walter, R. Wille. Minimal Design of SiDB Gates: An Optimal Basis for
  Circuits Based on Silicon Dangling Bonds. *ACM International Symposium on Nanoscale Architectures*
  pp. 1-6, 2023. Read: full text.
- [[EH08]] K. Eguro, S. Hauck. Simultaneous Retiming and Placement for Pipelined Netlists.
  *International Symposium on Field-Programmable Custom Computing Machines* pp. 139-148, 2008. Read:
  full text.
- [[EK95]] D. Eisenbiegler, R. Kumar. An automata theory dedicated towards formal circuit synthesis.
  *Higher Order Logic Theorem Proving and Its Applications (1995), Lecture Notes in Computer
  Science, Springer* pp. 154-169, 1995. Read: record.
- [[Epp02]] D. Eppstein. Searching for Spaceships. *More Games of No Chance, Cambridge University
  Press* pp. 433-454, 2002. Read: full text.
- [[Fet73]] Ja. I. Fet. Rechenmedien mit einfachen Zellen. I. *Vychislitel'nye Sistemy 54,
  Novosibirsk* pp. 48-66, 1973. Read: record.
- [[FFN21]] R. E. Formigoni, R. S. Ferreira, J. A. M. Nacif. Survey on Placement and Routing for
  Field-Coupled Nanocomputing. *Journal of Integrated Circuits and Systems* 16 (1), pp. 1-9, 2021.
  Read: abstract.
- [[FIC]] Chair for Design Automation, Technical University of Munich. fiction: design automation
  for field-coupled nanotechnologies. *GitHub repository, version 0.8.0 and the main branch as it
  stood on 2026-12-26: README, upgrade notes, and the documentation in the source*. Read: web page.
- [[FLH21]] L.-J. Fei, J. Lee, X. Huang, F. Peper. Effect of random fluctuations on minimizing the
  complexity of universal asynchronous cellular automata. *Physica D: Nonlinear Phenomena* 428, art.
  133052, 2021. Read: abstract.
- [[FY26]] N. Froleyks, E. Yu. Hardware Model Checking Certification with Certifaiger and Cerbtora.
  *Lecture Notes in Computer Science, Springer* pp. 276-285, 2026. Read: abstract.
- [[FYP25]] N. Froleyks, E. Yu, M. Preiner, A. Biere, K. Heljanko. Introducing Certificates to the
  Hardware Model Checking Competition. *Lecture Notes in Computer Science, Springer* pp. 281-295,
  2025. Read: abstract.
- [[GDC10]] N. Gershenfeld, D. Dalrymple, K. Chen, A. Knaian, F. Green, E. D. Demaine and others.
  Reconfigurable asynchronous logic automata. *ACM SIGPLAN Notices (POPL 2010)* 45 (1), pp. 1-6,
  2010. Read: full text.
- [[GG01]] A. GAJARDO, E. GOLES. UNIVERSAL CELLULAR AUTOMATON OVER A HEXAGONAL TILING WITH 3 STATES.
  *International Journal of Algebra and Computation* 11 (03), pp. 335-354, 2001. Read: abstract.
- [[GG07]] A. Gajardo, E. Goles. Circuit Universality of Two Dimensional Cellular Automata: A
  Review. *Randomness and Complexity, From Leibniz to Chaitin, World Scientific* pp. 131-151, 2007.
  Read: record.
- [[GG19]] É. Grandjean, T. Grente. Descriptive complexity for minimal time of cellular automata.
  arXiv:1902.05720, 2019. Read: full text of its introduction, definitions and conclusion.
- [[GGT24]] É. Grandjean, T. Grente, V. Terrier. Inductive definitions in logic versus programs of
  real-time cellular automata. *Theoretical Computer Science* 987, art. 114355, 2024. Read:
  abstract.
- [[GIO06]] M. Gordon, J. Iyoda, S. Owens, K. Slind. Automatic Formal Synthesis of Hardware from
  Higher Order Logic. *Electronic Notes in Theoretical Computer Science* 145, pp. 27-43, 2006. Read:
  abstract.
- [[GLC93]] C. T. Gray, W. Liu, R. K. Cavin. Wave Pipelining: Theory and CMOS Implementation.
  *Kluwer Academic Publishers*, 1993. Read: record.
- [[GMP18]] E. Goles, P. Montealegre, K. Perrot, G. Theyssier. On the complexity of two-dimensional
  signed majority cellular automata. *Journal of Computer and System Sciences* 91, pp. 1-32, 2018.
  Read: record.
- [[GMRT11]] E. Goles, P.-E. Meunier, I. Rapaport, G. Theyssier. Communication complexity and
  intrinsic universality in cellular automata. *Theoretical Computer Science* 412 (1-2), pp. 2-21,
  2011. Read: full text.
- [[GP15]] A. Grandjean, V. Poupet. Comparing 1D and 2D Real Time on Cellular Automata. *STACS 2015,
  LIPIcs 30* pp. 367-378, 2015. Read: abstract.
- [[Gra16]] A. Grandjean. Reconnaissance de langage en temps réel sur automates cellulaires 2D.
  *Doctoral thesis. HAL*, 2016. Read: abstract.
- [[GSM26]] M. Goswami, M. H. Z. Sayqut, N. K. Misra, S. S. Ahmadpour, M. Hakimi. A Recursive
  Subtree Algorithm for Quantum-dot Placement and Routing with USE Clock Synchronization. *Journal
  of Engineering Research*, 2026. Read: abstract.
- [[GSW15]] J. M. Gómez Soto, A. Wuensche. The X-rule: universal computation in a non-isotropic
  Life-like Cellular Automaton. *Journal of Cellular Automata* 10 (3-4), 2015. arXiv:1504.01434.
  Read: abstract.
- [[GW17]] J. M. Gómez Soto, A. Wuensche. Minimal Glider-Gun in a 2D Cellular Automaton.
  arXiv:1709.02655, 2017. Read: abstract.
- [[GW19]] J. M. Gómez Soto, A. Wuensche. The Variant-Rule, Another Logically Universal Rule.
  arXiv:1909.08224, 2019. Read: abstract.
- [[HCT21]] C.-Y. Huang, Y.-C. Chang, M.-J. Tsai, T.-Y. Ho. An Optimal Algorithm for Splitter and
  Buffer Insertion in Adiabatic Quantum-Flux-Parametron Circuits. *IEEE/ACM International Conference
  On Computer Aided Design (ICCAD)* pp. 1-8, 2021. Read: abstract.
- [[HKB18]] R. Hazari, S. Kundu, M. Bhardwaj, S. Das. ECA 184 can implement any logic circuits.
  *Journal of Cellular Automata* 13 (4), pp. 359-371, 2018. Read: record.
- [[Hol70]] J. H. Holland. Iterative circuit computers. *A. W. Burks (ed.), Essays on Cellular
  Automata, University of Illinois Press* pp. 277-296, 1970. Read: record.
- [[HPR21]] Y. Herklotz, J. D. Pollard, N. Ramanathan, J. Wickerson. Formal verification of
  high-level synthesis. *ACM on Programming Languages* 5 (OOPSLA), pp. 1-30, 2021. Read: abstract.
- [[HRH21]] K. Hietala, R. Rand, S.-H. Hung, X. Wu, M. Hicks. A verified optimizer for Quantum
  circuits. *ACM on Programming Languages* 5 (POPL), pp. 1-29, 2021. Read: full text.
- [[HSM18]] W. Haaswijk, M. Soeken, A. Mishchenko, G. De Micheli. SAT Based Exact Synthesis using
  DAG Topology Families. *ACM/ESDA/IEEE Design Automation Conference (DAC)* pp. 1-6, 2018. Read:
  abstract.
- [[HSMD20]] W. Haaswijk, M. Soeken, A. Mishchenko, G. De Micheli. SAT-based exact synthesis:
  encodings, topology families, and parallelism. *IEEE Transactions on Computer-Aided Design of
  Integrated Circuits and Systems* 39 (4), pp. 871-884, 2020. Read: abstract.
- [[Hua71]] J.-C. Huang. A Universal Cellular Array. *IEEE Transactions on Computers* C-20 (3), pp.
  317-320, 1971. Read: record.
- [[Hut10]] T. J. Hutton. Codd's Self-Replicating Computer. *Artificial Life* 16 (2), pp. 99-117,
  2010. Read: abstract.
- [[HW24]] Y. Herklotz, J. Wickerson. Hyperblock Scheduling for Verified High-Level Synthesis. *ACM
  on Programming Languages* 8 (PLDI), pp. 1929-1953, 2024. Read: abstract.
- [[HWHW25]] B. Hien, M. Walter, S. Hofmann, R. Wille. A Fully Planar Approach to Field-Coupled
  Nanocomputing: Scalable Placement and Routing Without Wire Crossings. *IEEE 25th International
  Conference on Nanotechnology (NANO)* pp. 649-654, 2025. Read: abstract.
- [[HWS24]] S. Hofmann, M. Walter, L. Servadei, R. Wille. Thinking Outside the Clock: Physical
  Design for Field-coupled Nanocomputing with Deep Reinforcement Learning. *International Symposium
  on Quality Electronic Design (ISQED)* pp. 1-8, 2024. Read: abstract.
- [[HWW23]] S. T. Hofmann, M. Walter, R. Wille. Post-Layout Optimization for Field-coupled
  Nanotechnologies. *ACM International Symposium on Nanoscale Architectures* pp. 1-6, 2023. Read:
  abstract.
- [[HWW24a]] S. Hofmann, M. Walter, R. Wille. A* is Born: Efficient and Scalable Physical Design for
  Field-coupled Nanocomputing. *IEEE 24th International Conference on Nanotechnology (NANO)* pp.
  80-85, 2024. Read: abstract.
- [[HWW24b]] S. Hofmann, M. Walter, R. Wille. MNT Bench: Benchmarking Software and Layout Libraries
  for Field-Coupled Nanocomputing. *Design, Automation & Test in Europe Conference & Exhibition
  (DATE)* pp. 1-2, 2024. Read: abstract.
- [[HWW24c]] S. T. Hofmann, M. Walter, R. Wille. Late Breaking Results: Wiring Reduction for
  Field-coupled Nanotechnologies. *ACM/IEEE Design Automation Conference* pp. 1-2, 2024. Read:
  abstract.
- [[HWW25]] S. Hofmann, M. Walter, R. Wille. Late Breaking Results: Physical Co-Design for
  Field-Coupled Nanocomputing. *Design, Automation & Test in Europe Conference (DATE)* pp. 1-2,
  2025. Read: abstract.
- [[HWW25b]] S. Hofmann, M. Walter, R. Wille. Efficient and Scalable Post-Layout Optimization for
  Field-Coupled Nanotechnologies. *IEEE Transactions on Computer-Aided Design of Integrated Circuits
  and Systems* 44 (10), pp. 3790-3803, 2025. Read: abstract.
- [[HWW25c]] S. Hofmann, M. Walter, R. Wille. Physical Design for Field-coupled Nanocomputing with
  Discretionary Cost Objectives. *IEEE 16th Latin America Symposium on Circuits and Systems
  (LASCAS)* pp. 1-5, 2025. Read: abstract.
- [[HWW26]] B. Hien, M. Walter, R. Wille. Toward Compact Planar Circuits for Atomic-Scale Computing:
  A Hybrid Crossing Elimination Flow. *IEEE 26th International Conference on Nanotechnology (NANO)*
  pp. 281-286, 2026. Read: abstract.
- [[Ign71]] V. V. Ignatushchenko. Method for structural optimization of logical networks in
  homogeneous microelectronic structures. *Automation and Remote Control 1971* pp. 763-769, 1971.
  Read: review on its zbMATH page.
- [[IKI22]] H. Ishizaka, G.-T. Kong, K. Imai. The Weak Universality of Two-Dimensional Five-State
  von Neumann Neighborhood Number-Conserving Cellular Automaton. *New Generation Computing* 40 (2),
  pp. 541-551, 2022. Read: record.
- [[IPW17]] T. Isenberg, M. Platzner, H. Wehrheim, T. Wiersema. Proof-Carrying Hardware via
  Inductive Invariants. *ACM Transactions on Design Automation of Electronic Systems* 22 (4), pp.
  1-23, 2017. Read: abstract.
- [[JA78]] J. R. Jump, S. R. Ahuja. Effective Pipelining of Digital Systems. *IEEE Transactions on
  Computers* C-27 (9), pp. 855-865, 1978. Read: record.
- [[JK21]] K. Jo, T. Kim. Optimal Transistor Placement Combined with Global In-cell Routing in
  Standard Cell Layout Synthesis. *IEEE 39th International Conference on Computer Design (ICCD)* pp.
  517-524, 2021. Read: abstract.
- [[KAH26]] T. Kassis, V. Agarwal, Y. He, D. Patel, A. M. Brueckner. Scientific Agent Skills: A
  Library of Procedural Knowledge for Research Agents. arXiv:2609.00065, 2026. Read: abstract.
- [[KK03]] W. Kim, Y.-B. Kim. Automating wave-pipelined circuit design. *IEEE Design & Test of
  Computers* 20 (6), pp. 51-58, 2003. Read: abstract.
- [[KM06]] M. Kutrib, A. Malcher. Fast Cellular Automata with Restricted Inter-Cell Communication:
  Computational Capacity. *Fourth IFIP International Conference on Theoretical Computer Science (TCS
  2006), Springer* pp. 151-164, 2006. Read: abstract.
- [[KM11]] M. Kutrib, A. Malcher. Cellular automata with limited inter-cell bandwidth. *Theoretical
  Computer Science* 412 (30), pp. 3917-3931, 2011. Read: summary on its zbMATH page.
- [[KP18]] N. K. Katam, M. Pedram. Logic Optimization, Complex Cell Design, and Retiming of Single
  Flux Quantum Circuits. *IEEE Transactions on Applied Superconductivity* 28 (7), pp. 1-9, 2018.
  Read: abstract.
- [[KP91]] V. B. Kudryavtsev, A. S. Podkolzin. The main trends in the theory of homogeneous
  structures. *Discrete Mathematics and Applications* 1 (3), pp. 229-250, 1991. Read: summary on its
  zbMATH page.
- [[KPB90]] V. B. Kudryavtsev, A. S. Podkolzin, A. A. Bolotov. Osnovy teorii odnorodnykh struktur.
  *Nauka, Moscow*, 1990. Read: record.
- [[Kuz72]] O. P. Kuznetsov. Über die Kompliziertheit der Berechnungen in eindimensionalen
  iterativen Strukturen. *Fourth All-Union conference on automatic control (Tbilisi 1968)* pp.
  24-32, 1972. Read: record.
- [[LAP03]] J. Lee, S. Adachi, F. Peper, K. Morita. Embedding universal delay-insensitive circuits
  in asynchronous cellular spaces. *Fundamenta Informaticae* 58 (3-4), pp. 295-320, 2003. Read:
  abstract.
- [[LAP07]] J. Lee, S. Adachi, F. Peper. Reliable Self-Replicating Machines in Asynchronous Cellular
  Automata. *Artificial Life* 13 (4), pp. 397-413, 2007. Read: abstract.
- [[LK88]] P. Lee, Z. M. Kedem. Synthesizing linear array algorithms from nested FOR loop
  algorithms. *IEEE Transactions on Computers* 37 (12), pp. 1578-1598, 1988. Read: record.
- [[LLS]] LifeWiki. *Logic Life Search.* Read: web page.
- [[LN96]] J. D. Lohn, R. W. Newcomb. Automated discovery of self-replicating structures in cellular
  space automata models. *Report (a thesis by its abstract), University of Maryland*, 1996. Read:
  abstract.
- [[LNF22]] R. Lupoiu, S. S. H. Ng, J. A. Fan, K. Walus. Automated Atomic Silicon Quantum Dot
  Circuit Design via Deep Reinforcement Learning. arXiv:2204.06288, 2022. Read: abstract.
- [[Loo21]] A. Lööw. Lutsig: a verified Verilog compiler for verified circuit development. *ACM
  SIGPLAN International Conference on Certified Programs and Proofs* pp. 46-60, 2021. Read: full
  text.
- [[LPF99]] X. Liu, M. C. Papaefthymiou, E. G. Friedman. Maximizing performance by retiming and
  clock skew scheduling. *Annual ACM/IEEE Design Automation Conference* pp. 231-236, 1999. Read:
  abstract.
- [[LRD21]] S. Lee, H. Riener, G. D. Micheli. Irredundant Buffer and Splitter Insertion and
  Scheduling-Based Optimization for AQFP Circuits. arXiv:2109.00291, 2021. Read: abstract.
- [[LRD22]] S.-Y. Lee, H. Riener, G. De Micheli. Beyond local optimality of buffer and splitter
  insertion for AQFP circuits. *ACM/IEEE Design Automation Conference* pp. 445-450, 2022. Read: full
  text.
- [[LS91]] C. E. Leiserson, J. B. Saxe. Retiming synchronous circuitry. *Algorithmica* 6, pp. 5-35,
  1991. Read: full text.
- [[LSH11]] Y. Liu, R. S. Shelar, J. Hu. Simultaneous Technology Mapping and Placement for Delay
  Minimization. *IEEE Transactions on Computer-Aided Design of Integrated Circuits and Systems* 30
  (3), pp. 416-426, 2011. Read: abstract.
- [[LSP97]] Jinan Lou, Salek, Pedram. An exact solution to simultaneous technology mapping and
  linear placement problem. *IEEE International Conference on Computer Aided Design (ICCAD)
  ICCAD-97* pp. 671-675, 1997. Read: abstract.
- [[LXM26]] Y. Li, H. Xiao, T. Ma, L. Yao, Q. Han, G. Xie. Feedback-Aware Placement and Routing for
  Sequential Quantum-Dot Cellular Automata Circuits. *International Journal of Circuit Theory and
  Applications*, 2026. Read: abstract.
- [[Mah26]] Y. Mahmud. How Much Can You Trust a Lean 4 Hardware Proof? Trust Boundaries, Ecosystem
  Audit, and Certificate-Checking Costs. arXiv:2612.19369, 2026. Read: abstract.
- [[Mak70]] A. Y. Makarevskij. Realization of Boolean functions by unidimensional iterative arrays
  of automata. *Automation and Remote Control 1970* pp. 1821-1823, 1970. Read: record.
- [[Mar95]] N. Margolus. CAM-8: A Computer Architecture Based on Cellular Automata.
  arXiv:comp-gas/9509001, 1995. Read: full text of its section on spacetime circuitry.
- [[MC25]] M. O. Myreen, M. Carneiro. GOL in GOL in HOL: Verified Circuits in Conway's Game of Life.
  *Interactive Theorem Proving (ITP 2025)*, LIPIcs 352, pp. 25:1-25:18, 2025. arXiv:2504.00263.
  Read: parts.
- [[MCBJ08]] A. Mishchenko, M. Case, R. Brayton, S. Jang. Scalable and scalably-verifiable
  sequential synthesis. *IEEE/ACM International Conference on Computer-Aided Design (ICCAD)*, pp.
  234-241, 2008. Read: abstract.
- [[MCCB07]] A. Mishchenko, S. Cho, S. Chatterjee, R. Brayton. Combinational and sequential mapping
  with priority cuts. *IEEE/ACM International Conference on Computer-Aided Design (ICCAD)*, pp.
  354-361, 2007. Read: abstract.
- [[MD24]] D. S. Marakkalage, G. De Micheli. Fanout-Bounded Logic Synthesis for Emerging
  Technologies. *IEEE Transactions on Computer-Aided Design of Integrated Circuits and Systems* 43
  (5), pp. 1415-1428, 2024. Read: abstract.
- [[Mel71]] V. I. Meliya. Analysis of automata embedded in isotropic logical homogeneous structures.
  *Automation and Remote Control 1971* pp. 618-623, 1971. Read: record.
- [[MI96]] K. Morita, K. Imai. Self-reproduction in a reversible cellular space. *Theoretical
  Computer Science* 168 (2), pp. 337-366, 1996. Read: abstract.
- [[Mod20]] A. Modanese. Lower Bounds and Hardness Magnification for Sublinear-Time Shrinking
  Cellular Automata. arXiv:2007.12048, 2020. Read: abstract.
- [[Mon78]] D. Monjau. Ein Verfahren zur Synthese kombinatorischer Schaltfunktionen in einer
  zellularen Struktur. *Elektronische Informationsverarbeitung und Kybernetik* 14, pp. 257-273,
  1978. Read: record.
- [[Mor08]] K. Morita. Reversible computing and cellular automata: a survey. *Theoretical Computer
  Science* 395 (1), pp. 101-131, 2008. Read: abstract.
- [[MPS22]] G. Meuli, V. Possani, R. Singh, S.-Y. Lee, A. T. Calvino, D. S. Marakkalage and others.
  Majority-based Design Flow for AQFP Superconducting Family. *Design, Automation & Test in Europe
  Conference & Exhibition (DATE)* pp. 34-39, 2022. Read: abstract.
- [[MR92]] J. Mazoyer, N. Reimen. A linear speed-up theorem for cellular automata. *Theoretical
  Computer Science* 101 (1), pp. 59-98, 1992. Read: summary on its zbMATH page.
- [[MT99]] J. Mazoyer, V. Terrier. Signals in one-dimensional cellular automata. *Theoretical
  Computer Science* 217 (1), pp. 53-80, 1999. Read: summary on its zbMATH page.
- [[Muk68]] A. Mukhopadhyay. Representation of Events in the von Neumann Cellular Model. *Journal of
  the ACM* 15 (4), pp. 693-705, 1968. Read: abstract.
- [[MVA21]] A. Mahmoud, F. Vanderveken, C. Adelmann, F. Ciubotaru, S. Hamdioui, S. Cotofana.
  Achieving Wave Pipelining in Spin Wave Technology. *TechRxiv preprint*, 2021. Read: abstract.
- [[MW24]] A. Modanese, T. Worsch. Embedding Arbitrary Boolean Circuits into Fungal Automata.
  *Algorithmica* 86 (7), pp. 2069-2091, 2024. Read: abstract.
- [[Myr23]] M. O. Myreen. First Steps in Verified Placement, Routing and Timing. *Talk. Record and
  abstract at Cassyni*, 2023. Read: abstract.
- [[Nak08]] K. Nakamura. Languages not recognizable in real time by one-dimensional cellular
  automata. *Journal of Computer and System Sciences* 74 (7), pp. 1095-1102, 2008. Read: record.
- [[ND88]] H. W. Nelis, E. F. Deprettere. Automatic design and partitioning of systolic/wavefront
  arrays for VLSI. *Circuits, Systems, and Signal Processing* 7 (2), pp. 235-252, 1988. Read:
  record.
- [[Neh03]] C. Nehaniv. Self-reproduction in asynchronous cellular automata. *NASA/DoD Conference on
  Evolvable Hardware* pp. 201-209, 2003. Read: abstract.
- [[NH21]] H. Nishimura, K. Hasebe. Compositional Object Synthesis in Game of Life Cellular Automata
  Using SAT Solver. *Advances in Swarm Intelligence (ICSI 2021), Lecture Notes in Computer Science*
  pp. 543-552, 2021. Read: record.
- [[Nie03]] M. D. Niemiec. Synthesis of Complex Life Objects from Gliders. *New Constructions in
  Cellular Automata, Oxford University Press*, 2003. Read: abstract.
- [[NK01]] M. Niemier, P. Kogge. Exploring and exploiting wire-level pipelining in emerging
  technologies. *Annual International Symposium on Computer Architecture (ISCA)* pp. 166-177, 2001.
  Read: full text.
- [[NK01b]] I. Neumann, W. Kunz. Tight coupling of timing-driven placement and retiming. *IEEE
  International Symposium on Circuits and Systems (ISCAS)* 5, pp. 351-354, 2001. Read: abstract.
- [[NW06]] T. Neary, D. Woods. P-completeness of Cellular Automaton Rule 110. *Lecture Notes in
  Computer Science, Springer* pp. 132-143, 2006. Read: summary on its zbMATH page.
- [[Oll02]] N. Ollinger. The Quest for Small Universal Cellular Automata. *Lecture Notes in Computer
  Science, Springer* pp. 318-329, 2002. Read: summary on its zbMATH page.
- [[Oll03]] N. Ollinger. The Intrinsic Universality Problem of One-Dimensional Cellular Automata.
  *STACS 2003*, Lecture Notes in Computer Science 2607, Springer, pp. 632-641, 2003. Read: record.
- [[Oll08]] N. Ollinger. Universalities in cellular automata: a (short) survey. *HAL hal-00271840*
  pp. 102-118, 2008. Read: abstract.
- [[Oll09]] N. Ollinger. Intrinsically Universal Cellular Automata. *The Complexity of Simple
  Programs 2008*, EPTCS 1, pp. 199-204, 2009. arXiv:0906.3213. Read: full text.
- [[Oll12]] N. Ollinger. Universalities in Cellular Automata. *Handbook of Natural Computing,
  Springer* pp. 189-229, 2012. Read: abstract.
- [[OR11]] N. Ollinger, G. Richard. Four states are enough! *Theoretical Computer Science* 412
  (1-2), pp. 22-32, 2011. Read: abstract.
- [[Pel06]] O. Pell. Verification of FPGA Layout Generators in Higher-Order Logic. *Journal of
  Automated Reasoning* 37 (1-2), pp. 117-152, 2006. Read: summary on its zbMATH page.
- [[Pes95]] U. Pesavento. An Implementation of von Neumann's Self-Reproducing Machine. *Artificial
  Life* 2 (4), pp. 337-354, 1995. Read: abstract.
- [[Pet73]] E. I. Petrov. To the problem of realisation of symmetric functions by homogeneous
  arrays. *Problemy Peredachi Informatsii* 9 (4), pp. 92-94, 1973. Read: record.
- [[PLK20]] D. Park, D. Lee, I. Kang, S. Gao, B. Lin, C.-K. Cheng. SP&R: Simultaneous Placement and
  Routing framework for standard cell synthesis in sub-7nm. *Asia and South Pacific Design
  Automation Conference (ASP-DAC)* pp. 345-350, 2020. Read: abstract.
- [[PLL24]] H. Pan, C. Lan, Y. Liu, Z. Wang, L. Shang, X. Zeng and others. Physically Aware
  Synthesis Revisited: Guiding Technology Mapping with Primitive Logic Gate Placement. *IEEE/ACM
  International Conference on Computer-Aided Design* pp. 1-9, 2024. Read: abstract.
- [[Pod75]] A. S. Podkolzin. The existence time of configurations in homogeneous structures. *USSR
  Computational Mathematics and Mathematical Physics* 15 (3), pp. 183-194, 1975. Read: record.
- [[Pod78]] A. S. Podkolzin. On universal homogeneous structures. *Problemy Kibernetiki* 34, pp.
  109-131, 1978. Read: record.
- [[Pod87]] A. S. Podkolzin. On the temporal complexity of Boolean mappings realizations in two-
  dimensional homogeneous automata. *Fundamentals of Computation Theory (FCT 1987), Lecture Notes in
  Computer Science 278, Springer* pp. 354-358, 1987. Read: review on its zbMATH page.
- [[PP19]] G. Pasandi, M. Pedram. PBMap: a path balancing technology mapping algorithm for single
  flux quantum logic circuits. *IEEE Transactions on Applied Superconductivity* 29 (4), 2019. Read:
  abstract.
- [[PSP19]] G. Pasandi, A. Shafaei, M. Pedram. SFQmap: A Technology Mapping Tool for Single Flux
  Quantum Logic Circuits. arXiv:1901.00894, 2019. Read: abstract.
- [[PZY25]] H. Pan, K. Zhu, F. Yang, X. Zeng, S. Liu, Y. Xiao and others. Rethinking Logic
  Rewriting: Technology-Aware Subgraph Matching with Exact Synthesis. *ACM Transactions on Design
  Automation of Electronic Systems* 30 (5), pp. 1-29, 2025. Read: abstract.
- [[QFT]] QuestForTetris (PhiNotPi, El'endia Starman, K Zhang, Muddyfish, Kritixi Lithos, Mego,
  Quartata). Tetris write-up. *GitHub repository, as it stood on 2026-12-24*. Read: web page.
- [[QG86]] P. Quinton, P. Gachet. Automatic design of systolic chips. *Computers and Computing,
  proceedings of a conference dedicated to N. Gastinel, Grenoble 1985* pp. 327-346, 1986. Read:
  record.
- [[RCL98]] J. A. Reggia, H.-H. Chou, J. D. Lohn. Cellular Automata Models of Self-replicating
  Systems. *Advances in Computers* pp. 141-183, 1998. Read: record.
- [[Ren11]] P. Rendell. A Universal Turing Machine in Conway's Game of Life. *International
  Conference on High Performance Computing & Simulation* pp. 764-772, 2011. Read: abstract.
- [[Ren16]] P. Rendell. Turing Machine Universality of the Game of Life. *Emergence, Complexity and
  Computation 18, Springer*, 2016. Read: abstract.
- [[Renn04]] J.-P. Rennard. Implementation of Logical Functions in the Game of Life.
  arXiv:cs/0406009, 2004. Read: abstract.
- [[Rev78]] O. M. Revin. An algorithm for the synthesis of two-dimensional iterative systems.
  *Cybernetics* 14 (6), pp. 933-935, 1978. Read: record.
- [[RLN04]] R. Ravichandran, N. Ladiwala, J. Nguyen, M. Niemier, S. K. Lim. Automatic cell placement
  for quantum-dot cellular automata. *ACM Great Lakes symposium on VLSI* pp. 332-337, 2004. Read:
  abstract.
- [[RMS00]] H. F. Restrepo, D. Mange, M. Sipper. A Self-Replicating Universal Turing Machine: From
  von Neumann's Dream to New Embryonic Circuits. *Artificial Life VII, MIT Press* pp. 3-12, 2000.
  Read: abstract.
- [[RSS24]] F.-X. Reichl, F. Slivovsky, S. Szeider. eSLIM: Circuit minimization with SAT based local
  improvement. *Theory and Applications of Satisfiability Testing (SAT 2024), LIPIcs, article 23*,
  2024. Read: abstract.
- [[RT24]] M. Ríos-Wilson, G. Theyssier. Intrinsic universality in automata networks II: Glueing and
  gadgets. *Theoretical Computer Science* 1016, art. 114779, 2024. Read: abstract.
- [[RT24a]] M. Ríos-Wilson, G. Theyssier. Intrinsic universality in automata networks I: Families
  and simulations. *Theoretical Computer Science* 997, art. 114511, 2024. Read: abstract.
- [[SB02]] D. P. Singh, S. D. Brown. Integrated retiming and placement for field programmable gate
  arrays. *ACM/SIGDA tenth international symposium on Field-programmable gate arrays* pp. 67-76,
  2002. Read: abstract.
- [[SB08]] E. Sapin, L. Bull. Evolutionary Search for Cellular Automata Logic Gates with
  Collision-Based Computing. *Complex Systems* 17 (4), pp. 321-338, 2008. Read: full text.
- [[SBCC04]] E. Sapin, O. Bailleux, J.-J. Chabrier, P. Collet. A New Universal Cellular Automaton
  Discovered by Evolutionary Algorithms. *GECCO 2004*, Lecture Notes in Computer Science, Springer,
  pp. 175-187, 2004. Read: abstract.
- [[Sig89]] J. Signorini. How a SIMD machine can implement a complex cellular automata? a case
  study: von Neumann's 29-state cellular automaton. *ACM/IEEE Conference on Supercomputing
  (Supercomputing '89)* pp. 175-186, 1989. Read: abstract.
- [[SKC24]] G. H. Smith, B. Kushigian, V. Canumalla, A. Cheung, S. Lyubomirsky, S. Porncharoenwase
  and others. FPGA Technology Mapping Using Sketch-Guided Program Synthesis. *ACM International
  Conference on Architectural Support for Programming Languages and Operating Systems, Volume 2* pp.
  416-432, 2024. Read: abstract.
- [[Smi72]] A. R. Smith. Real-time language recognition by one-dimensional cellular automata.
  *Journal of Computer and System Sciences* 6 (3), pp. 233-253, 1972. Read: summary on its zbMATH
  page.
- [[SN24]] H. Sayama, C. L. Nehaniv. Self-Reproduction and Evolution in Cellular Automata: 25 Years
  After Evoloops. *Artificial Life* 31 (1), pp. 81-95, 2024. Read: abstract.
- [[SOI07]] K. Slind, S. Owens, J. Iyoda, M. Gordon. Proof producing synthesis of arithmetic and
  cryptographic hardware. *Formal Aspects of Computing* 19 (3), pp. 343-362, 2007. Read: abstract.
- [[SS26]] T. Seufert, C. Scholl. Certified Sequential Sweep Without Unrolling. arXiv:2607.27498,
  2026. Also TU Wien Academic Press, DOI 10.34727/2026/isbn.978-3-85448-093-8_51. Read: full text.
- [[Ste03]] A. M. Stepanenkov. On the complexity of testing primality by homogeneous structures.
  *Discrete Mathematics and Applications* 13 (4), pp. 343-354, 2003. Read: record.
- [[STE07]] C. Soviani, O. Tardieu, S. A. Edwards. Optimizing sequential cycles through Shannon
  decomposition and retiming. *IEEE Transactions on Computer-Aided Design of Integrated Circuits and
  Systems* 26 (3), pp. 456-467, 2007. Read: full text of its conference version.
- [[STS20]] F. Sill Torres, P. A. Silva, G. Fontes, M. Walter, J. A. M. Nacif, R. S. Ferreira and
  others. On the impact of the synchronization constraint and interconnections in quantum-dot
  cellular automata. *Microprocessors and Microsystems* 76, art. 103109, 2020. Read: abstract.
- [[STW18]] F. Sill Torres, M. Walter, R. Wille, D. Große, R. Drechsler. Synchronization of Clocked
  Field-Coupled Circuits. *IEEE 18th International Conference on Nanotechnology (IEEE-NANO)* pp.
  1-5, 2018. Read: abstract.
- [[TD23]] A. T. Calvino, G. De Micheli. Depth-Optimal Buffer and Splitter Insertion and
  Optimization in AQFP Circuits. *Asia and South Pacific Design Automation Conference* pp. 152-158,
  2023. Read: full text.
- [[TD24]] A. T. Calvino, G. De Micheli. Algebraic and Boolean Methods for SFQ Superconducting
  Circuits. *Asia and South Pacific Design Automation Conference (ASP-DAC)* pp. 588-593, 2024. Read:
  abstract.
- [[Ter12]] V. Terrier. Language Recognition by Cellular Automata. *Handbook of Natural Computing,
  Springer* pp. 123-158, 2012. Read: record.
- [[Ter96]] V. Terrier. Language not recognizable in real time by one-way cellular automata.
  *Theoretical Computer Science* 156 (1-2), pp. 281-287, 1996. Read: summary on its zbMATH page.
- [[Tha70]] J. W. Thatcher. Universality in the von Neumann cellular model. *A. W. Burks (ed.),
  Essays on Cellular Automata, University of Illinois Press* pp. 132-186, 1970. Read: review on its
  zbMATH page.
- [[Tha70b]] J. W. Thatcher. Self-describing Turing machines and self-reproducing cellular automata.
  *A. W. Burks (ed.), Essays on Cellular Automata, University of Illinois Press* pp. 103-131, 1970.
  Read: record.
- [[The21]] G. Theyssier. The Mirage of Universality in Cellular Automata. arXiv:2112.01090, 2021.
  Read: full text.
- [[TIP06a]] Y. Takada, T. Isokawa, F. Peper, N. Matsui. Construction universality in purely
  asynchronous cellular automata. *Journal of Computer and System Sciences* 72 (8), pp. 1368-1385,
  2006. Read: abstract.
- [[TIP06b]] Y. TAKADA, T. ISOKAWA, F. PEPER, N. MATSUI. UNIVERSAL CONSTRUCTION AND
  SELF-REPRODUCTION ON SELF-TIMED CELLULAR AUTOMATA. *International Journal of Modern Physics C* 17
  (07), pp. 985-1007, 2006. Read: abstract.
- [[TLRD21]] E. Testa, S.-Y. Lee, H. Riener, G. De Micheli. Algebraic and Boolean optimization
  methods for AQFP superconducting circuits. *Asia and South Pacific Design Automation Conference
  (ASP-DAC)*, pp. 779-785, 2021. Read: abstract.
- [[TSO94]] N. Togawa, M. Sato, T. Ohtsuki. Maple: A Simultaneous Technology Mapping, Placement, And
  Global Routing Algorithm For Field-programmable Gate Arrays. *IEEE/ACM International Conference on
  Computer-Aided Design* pp. 156-163, 1994. Read: abstract.
- [[TSZ17]] E. Testa, M. Soeken, O. Zografos, F. Catthoor, G. De Micheli. Exact Synthesis for Logic
  Synthesis Applications with Complex Constraints. *Conference paper, record of EPFL Infoscience*,
  2017. Read: abstract.
- [[TTB00]] A. Tabbara, B. Tabbara, R. K. Brayton, A. Newton. Integration of retiming with
  architectural floorplanning. *Integration* 29 (1), pp. 25-43, 2000. Read: record.
- [[VG23]] D. I. Vasilev, E. E. Gasanov. A Lower Bound on Complexity of a Locator Cellular Automaton
  Solution for the Closest Neighbor Search Problem. *Moscow University Mathematics Bulletin* 78 (5),
  pp. 244-252, 2023. Read: record.
- [[VOL06]] V. Vankamamidi, M. Ottavi, F. Lombardi. Clocking and Cell Placement for QCA. *Sixth IEEE
  Conference on Nanotechnology* 1, pp. 343-346, 2006. Read: abstract.
- [[Wai74]] R. T. Wainwright. Life is universal! *Winter Simulation Conference (WSC '74)* pp.
  449-459, 1974. Read: abstract.
- [[WDW24]] M. Walter, J. Drewniok, R. Wille. Ending the Tyranny of the Clock: SAT-Based Clock
  Number Assignment for Field-Coupled Nanotechnologies. *IEEE 24th International Conference on
  Nanotechnology (NANO)* pp. 68-73, 2024. Read: abstract.
- [[WGT81]] S. M. Walters, F. G. Gray, R. A. Thompson. Self-Diagnosing Cellular Implementations of
  Finite-State Machines. *IEEE Transactions on Computers* C-30 (12), pp. 953-959, 1981. Read:
  record.
- [[WHW21]] M. Walter, W. Haaswijk, R. Wille, F. S. Torres, R. Drechsler. One-pass Synthesis for
  Field-coupled Nanocomputing Technologies. *Asia and South Pacific Design Automation Conference*
  pp. 574-580, 2021. Read: full text.
- [[WMPW03]] N. Weaver, Y. Markovskiy, Y. Patel, J. Wawrzynek. Post-placement C-slow retiming for
  the Xilinx Virtex FPGA. *ACM/SIGDA International Symposium on Field Programmable Gate Arrays
  (FPGA)*, pp. 185-194, 2003. Read: full text.
- [[WNW22]] M. Walter, S. S. H. Ng, K. Walus, R. Wille. Hexagons are the bestagons: design
  automation for silicon dangling bond logic. *ACM/IEEE Design Automation Conference* pp. 739-744,
  2022. Read: abstract.
- [[WRJ23]] H. Wang, C. Rizzi, L. Josipović. MapBuf: Simultaneous Technology Mapping and Buffer
  Insertion for HLS Performance Optimization. *IEEE/ACM International Conference on Computer Aided
  Design (ICCAD)* pp. 1-9, 2023. Read: abstract.
- [[Wro83]] E. Wrobel. A synthesis method for two-dimensional cellular arrays. *Podstawy Sterowania*
  13, pp. 107-117, 1983. Read: record.
- [[WW22]] M. Walter, R. Wille. Efficient Multi-Path Signal Routing for Field-coupled
  Nanotechnologies. *ACM International Symposium on Nanoscale Architectures* pp. 1-6, 2022. Read:
  abstract.
- [[WWG18]] M. Walter, R. Wille, D. Große, F. Sill Torres, R. Drechsler. An Exact Method for Design
  Exploration of Quantum-dot Cellular Automata. *Design, Automation and Test in Europe (DATE)*,
  2018. Read: full text.
- [[WWS19]] M. Walter, R. Wille, F. Sill Torres, D. Große, R. Drechsler. fiction: An Open Source
  Framework for the Design of Field-coupled Nanocomputing Circuits. arXiv:1905.02477, 2019. Read:
  parts.
- [[WWS19b]] M. Walter, R. Wille, F. S. Torres, D. Große, R. Drechsler. Scalable design for
  field-coupled nanocomputing circuits. *Asia and South Pacific Design Automation Conference* pp.
  197-202, 2019. Read: abstract.
- [[WWS20]] M. Walter, R. Wille, F. Sill Torres, R. Drechsler. Bail on Balancing: An Alternative
  Approach to the Physical Design of Field-Coupled Nanocomputing Circuits. *IEEE Computer Society
  Annual Symposium on VLSI (ISVLSI)* pp. 66-71, 2020. Read: full text.
- [[WWS20b]] M. Walter, R. Wille, F. Sill Torres, D. Große, R. Drechsler. Verification for
  Field-coupled Nanocomputing Circuits. *ACM/IEEE Design Automation Conference (DAC)* pp. 1-6, 2020.
  Read: abstract.
- [[XLC19]] W.-L. Xu, J. Lee, H.-H. Chen, T. Isokawa. Universal Computation in a Simplified Brownian
  Cellular Automaton with von Neumann Neighborhood. *Fundamenta Informaticae* 165 (2), pp. 139-156,
  2019. Read: abstract.
- [[YBH21]] E. Yu, A. Biere, K. Heljanko. Progress in Certifying Hardware Model Checking Results.
  *Computer Aided Verification (CAV 2021), Lecture Notes in Computer Science* pp. 363-386, 2021.
  Read: full text.
- [[YFB22]] E. Yu, N. Froleyks, A. Biere, K. Heljanko. Stratified Certification for k-Induction.
  *Formal Methods in Computer-Aided Design (FMCAD 2022), TU Wien Academic Press*, 2022. Read:
  abstract.
- [[Yoe70]] M. Yoeli. The Synthesis of Multivalued Cellular Cascades. *IEEE Transactions on
  Computers* C-19 (11), pp. 1089-1095, 1970. Read: record.
- [[ZDT17]] O. Zografos, A. De Meester, E. Testa, M. Soeken, P.-E. Gaillardon, G. De Micheli and
  others. Wave pipelining for majority-based beyond-CMOS technologies. *Design, Automation & Test in
  Europe Conference & Exhibition (DATE), 2017* pp. 1306-1311, 2017. Read: full text.
- [[ZXL25]] H. Zeng, Z. Xu, H. Li, S. Wang, Q. Ma. Compiler Bugs Detection in Logic Synthesis Tools
  via Linear Upper Confidence Bound. arXiv:2509.01149, 2025. Read: abstract.

[AB24]: https://doi.org/10.1109/iccd63220.2024.00088
[Abr67]: https://zbmath.org/?q=an:0189.29202
[ACM95]: https://doi.org/10.1080/00207729508929108
[Agin97]: https://hdl.handle.net/1721.1/43474
[AL91]: https://doi.org/10.1109/iccd.1991.139915
[Ala74]: https://doi.org/10.1016/0025-5564(74)90088-1
[ALR26]: https://arxiv.org/abs/2608.13780
[AO75]: https://zbmath.org/?q=an:0308.68042
[APG]: https://esolangs.org/wiki/APGsembly
[ARS17]: https://doi.org/10.1007/978-3-319-63390-9_1
[Ban71]: https://hdl.handle.net/1721.1/149397
[BC13]: https://doi.org/10.1007/978-3-642-39799-8_14
[BC71]: https://zbmath.org/?q=an:0244.94026
[BC79]: https://zbmath.org/?q=an:0435.94033
[BCJ23]: https://arxiv.org/abs/2312.02799
[BCKL98]: https://doi.org/10.1109/92.711317
[BD24]: https://doi.org/10.1109/asp-dac58780.2024.10473879
[BF96]: https://doi.org/10.1007/bfb0105395
[BH25]: https://doi.org/10.1109/alife-cis64968.2025.10979835
[BKC73]: https://zbmath.org/?q=an:0284.94012
[BKK00]: https://doi.org/10.1007/3-540-44612-5_20
[BLT24]: https://doi.org/10.23919/date58400.2024.10546721
[BM05]: https://doi.org/10.1007/11428848_53
[BMO18]: https://arxiv.org/abs/1805.00059
[Bon19]: https://hdl.handle.net/11427/31573
[BR21]: https://doi.org/10.1007/s11047-021-09857-z
[BTA00]: https://doi.org/10.1007/10722167_5
[Bur70]: https://zbmath.org/?q=an:0235.94041
[BYD24]: https://doi.org/10.1145/3649329.3658267
[Car20]: https://nicholas.carlini.com/writing/2020/digital-logic-game-of-life.html
[Car22]: https://nicholas.carlini.com/writing/2022/multiplexing-circuits-game-of-life.html
[CCH07]: https://doi.org/10.1109/tcad.2007.906467
[CCP26]: https://doi.org/10.1109/access.2026.3687715
[CCR19]: https://doi.org/10.1109/iccd46524.2019.00067
[CCT06]: https://doi.org/10.1109/iccad.2006.320094
[CCTP08]: https://doi.org/10.1145/1350763.1350768
[CDW26]: https://doi.org/10.1145/3748173.3779185
[CGL17]: https://arxiv.org/abs/1701.01045
[Che09]: https://hdl.handle.net/1721.1/52781
[CHH17]: https://doi.org/10.1007/978-3-319-63046-5_14
[Chi71]: https://zbmath.org/?q=an:0235.94027
[CHS20]: https://doi.org/10.1109/tcad.2019.2962782
[CL04]: https://doi.org/10.1109/tcad.2004.837718
[CM05]: https://doi.org/10.1109/tcad.2005.846371
[CMBK07]: https://doi.org/10.1145/1278480.1278631
[Col69]: https://doi.org/10.1109/t-c.1969.222663
[Coo04]: https://doi.org/10.25088/complexsystems.15.1.1
[CSC24]: https://doi.org/10.1145/3676536.3676784
[CY03]: https://doi.org/10.1145/775832.775887
[DKP09]: https://doi.org/10.1109/reconfig.2009.31
[Dou01]: https://zbmath.org/?q=an:1050.68150
[DWN26]: https://doi.org/10.1109/tcad.2025.3605537
[DWW23]: https://doi.org/10.1145/3611315.3633241
[EH08]: https://doi.org/10.1109/fccm.2008.21
[EK95]: https://doi.org/10.1007/3-540-60275-5_63
[Epp02]: https://doi.org/10.1017/9781316135167.031
[Fet73]: https://zbmath.org/?q=an:0296.68071
[FFN21]: https://doi.org/10.29292/jics.v16i1.480
[FIC]: https://github.com/cda-tum/fiction
[FLH21]: https://doi.org/10.1016/j.physd.2021.133052
[FY26]: https://doi.org/10.1007/978-3-032-32589-1_17
[FYP25]: https://doi.org/10.1007/978-3-031-98668-0_14
[GDC10]: https://doi.org/10.1145/1707801.1706301
[GG01]: https://doi.org/10.1142/s0218196701000486
[GG07]: https://doi.org/10.1142/9789812770837_0007
[GG19]: https://arxiv.org/abs/1902.05720
[GGT24]: https://doi.org/10.1016/j.tcs.2023.114355
[GIO06]: https://doi.org/10.1016/j.entcs.2005.10.003
[GLC93]: https://doi.org/10.1007/978-1-4615-3206-4
[GMP18]: https://doi.org/10.1016/j.jcss.2017.07.010
[GMRT11]: https://doi.org/10.1016/j.tcs.2010.10.005
[GP15]: https://doi.org/10.4230/LIPIcs.STACS.2015.367
[Gra16]: https://doi.org/10.70675/e9553d05z41e5z475aza30fz49293151e3a3
[GSM26]: https://doi.org/10.1016/j.jer.2026.12.042
[GSW15]: https://arxiv.org/abs/1504.01434
[GW17]: https://arxiv.org/abs/1709.02655
[GW19]: https://arxiv.org/abs/1909.08224
[HCT21]: https://doi.org/10.1109/iccad51958.2021.9643456
[HKB18]: https://zbmath.org/?q=an:1467.68110
[Hol70]: https://zbmath.org/?q=an:0229.68022
[HPR21]: https://doi.org/10.1145/3485494
[HRH21]: https://doi.org/10.1145/3434318
[HSM18]: https://doi.org/10.1109/dac.2018.8465888
[HSMD20]: https://doi.org/10.1109/TCAD.2019.2897703
[Hua71]: https://doi.org/10.1109/t-c.1971.223237
[Hut10]: https://doi.org/10.1162/artl.2010.16.2.16200
[HW24]: https://doi.org/10.1145/3656455
[HWHW25]: https://doi.org/10.1109/nano63165.2025.11113822
[HWS24]: https://doi.org/10.1109/isqed60706.2024.10528711
[HWW23]: https://doi.org/10.1145/3611315.3633247
[HWW24a]: https://doi.org/10.1109/nano61778.2024.10628808
[HWW24b]: https://doi.org/10.23919/date58400.2024.10546596
[HWW24c]: https://doi.org/10.1145/3649329.3663491
[HWW25]: https://doi.org/10.23919/date64628.2025.10993138
[HWW25b]: https://doi.org/10.1109/tcad.2025.3549354
[HWW25c]: https://doi.org/10.1109/lascas64004.2025.10966234
[HWW26]: https://doi.org/10.1109/nano67986.2026.11667543
[Ign71]: https://zbmath.org/?q=an:0228.94021
[IKI22]: https://doi.org/10.1007/s00354-021-00150-2
[IPW17]: https://doi.org/10.1145/3054743
[JA78]: https://doi.org/10.1109/tc.1978.1675205
[JK21]: https://doi.org/10.1109/iccd53106.2021.00085
[KAH26]: https://arxiv.org/abs/2609.00065
[KK03]: https://doi.org/10.1109/mdt.2003.1246164
[KM06]: https://doi.org/10.1007/978-0-387-34735-6_15
[KM11]: https://doi.org/10.1016/j.tcs.2011.02.026
[KP18]: https://doi.org/10.1109/tasc.2018.2856833
[KP91]: https://doi.org/10.1515/dma.1991.1.3.229
[KPB90]: https://zbmath.org/?q=an:0717.68074
[Kuz72]: https://zbmath.org/?q=an:0271.68037
[LAP03]: https://content.iospress.com/articles/fundamenta-informaticae/fi58-3-4-07
[LAP07]: https://doi.org/10.1162/artl.2007.13.4.397
[LK88]: https://doi.org/10.1109/12.9735
[LLS]: https://conwaylife.njohnston.ca/wiki/Logic_Life_Search
[LN96]: https://hdl.handle.net/1903/468
[LNF22]: https://arxiv.org/abs/2204.06288
[Loo21]: https://doi.org/10.1145/3437992.3439916
[LPF99]: https://doi.org/10.1145/309847.309919
[LRD21]: https://arxiv.org/abs/2109.00291
[LRD22]: https://doi.org/10.1145/3489517.3530661
[LS91]: https://doi.org/10.1007/BF01759032
[LSH11]: https://doi.org/10.1109/tcad.2010.2089569
[LSP97]: https://doi.org/10.1109/iccad.1997.643610
[LXM26]: https://doi.org/10.1002/cta.70724
[Mah26]: https://arxiv.org/abs/2612.19369
[Mak70]: https://zbmath.org/?q=an:0217.29304
[Mar95]: https://arxiv.org/abs/comp-gas/9509001
[MC25]: https://doi.org/10.4230/LIPIcs.ITP.2025.25
[MCBJ08]: https://doi.org/10.1109/ICCAD.2008.4681580
[MCCB07]: https://doi.org/10.1109/ICCAD.2007.4397290
[MD24]: https://doi.org/10.1109/tcad.2023.3339440
[Mel71]: https://zbmath.org/?q=an:0229.94028
[MI96]: https://doi.org/10.1016/s0304-3975(96)00083-7
[Mod20]: https://arxiv.org/abs/2007.12048
[Mon78]: https://zbmath.org/?q=an:0389.68023
[Mor08]: https://doi.org/10.1016/j.tcs.2008.01.041
[MPS22]: https://doi.org/10.23919/date54114.2022.9774558
[MR92]: https://doi.org/10.1016/0304-3975(92)90150-e
[MT99]: https://doi.org/10.1016/s0304-3975(98)00150-9
[Muk68]: https://doi.org/10.1145/321479.321491
[MVA21]: https://doi.org/10.36227/techrxiv.16616122
[MW24]: https://doi.org/10.1007/s00453-024-01222-7
[Myr23]: https://doi.org/10.52843/cassyni.0lsyf5
[Nak08]: https://doi.org/10.1016/j.jcss.2007.06.023
[ND88]: https://doi.org/10.1007/bf01602099
[Neh03]: https://doi.org/10.1109/eh.2002.1029886
[NH21]: https://doi.org/10.1007/978-3-030-78811-7_51
[Nie03]: https://doi.org/10.1093/oso/9780195137170.003.0006
[NK01]: https://doi.org/10.1109/isca.2001.937445
[NK01b]: https://doi.org/10.1109/iscas.2001.922057
[NW06]: https://doi.org/10.1007/11786986_13
[Oll02]: https://doi.org/10.1007/3-540-45465-9_28
[Oll03]: https://doi.org/10.1007/3-540-36494-3_55
[Oll08]: https://hal.science/hal-00271840
[Oll09]: https://doi.org/10.4204/EPTCS.1.19
[Oll12]: https://doi.org/10.1007/978-3-540-92910-9_6
[OR11]: https://doi.org/10.1016/j.tcs.2010.08.018
[Pel06]: https://doi.org/10.1007/s10817-006-9039-9
[Pes95]: https://doi.org/10.1162/artl.1995.2.4.337
[Pet73]: https://zbmath.org/?q=an:0314.94029
[PLK20]: https://doi.org/10.1109/asp-dac47756.2020.9045729
[PLL24]: https://doi.org/10.1145/3676536.3676676
[Pod75]: https://doi.org/10.1016/0041-5553(75)90085-3
[Pod78]: https://zbmath.org/?q=an:0417.68038
[Pod87]: https://doi.org/10.1007/3-540-18740-5_77
[PP19]: https://doi.org/10.1109/TASC.2018.2880343
[PSP19]: https://arxiv.org/abs/1901.00894
[PZY25]: https://doi.org/10.1145/3749103
[QFT]: https://github.com/QuestForTetris/tetris-writeup
[QG86]: https://zbmath.org/?q=an:0659.68080
[RCL98]: https://doi.org/10.1016/s0065-2458(08)60667-1
[Ren11]: https://doi.org/10.1109/hpcsim.2011.5999906
[Ren16]: https://doi.org/10.1007/978-3-319-19842-2
[Renn04]: https://arxiv.org/abs/cs/0406009
[Rev78]: https://doi.org/10.1007/bf01070292
[RLN04]: https://doi.org/10.1145/988952.989033
[RMS00]: https://doi.org/10.7551/mitpress/1432.003.0003
[RSS24]: https://doi.org/10.4230/LIPIcs.SAT.2024.23
[RT24]: https://doi.org/10.1016/j.tcs.2024.114779
[RT24a]: https://doi.org/10.1016/j.tcs.2024.114511
[SB02]: https://doi.org/10.1145/503048.503059
[SB08]: https://doi.org/10.25088/complexsystems.17.4.321
[SBCC04]: https://doi.org/10.1007/978-3-540-24854-5_16
[Sig89]: https://doi.org/10.1145/76263.76282
[SKC24]: https://doi.org/10.1145/3620665.3640387
[Smi72]: https://doi.org/10.1016/s0022-0000(72)80004-7
[SN24]: https://doi.org/10.1162/artl_a_00451
[SOI07]: https://doi.org/10.1007/s00165-007-0028-5
[SS26]: https://arxiv.org/abs/2607.27498
[Ste03]: https://doi.org/10.1515/156939203322556027
[STE07]: https://doi.org/10.1109/TCAD.2006.890583
[STS20]: https://doi.org/10.1016/j.micpro.2020.103109
[STW18]: https://doi.org/10.1109/nano.2018.8626294
[TD23]: https://doi.org/10.1145/3566097.3567895
[TD24]: https://doi.org/10.1109/asp-dac58780.2024.10473899
[Ter12]: https://doi.org/10.1007/978-3-540-92910-9_4
[Ter96]: https://doi.org/10.1016/0304-3975(95)00111-5
[Tha70]: https://zbmath.org/?q=an:0235.02035
[Tha70b]: https://zbmath.org/?q=an:0235.02034
[The21]: https://arxiv.org/abs/2112.01090
[TIP06a]: https://doi.org/10.1016/j.jcss.2006.04.006
[TIP06b]: https://doi.org/10.1142/s0129183106009497
[TLRD21]: https://doi.org/10.1145/3394885.3431606
[TSO94]: https://doi.org/10.1109/iccad.1994.629759
[TSZ17]: https://infoscience.epfl.ch/handle/20.500.14299/143751
[TTB00]: https://doi.org/10.1016/s0167-9260(99)00021-8
[VG23]: https://doi.org/10.3103/s0027132223050078
[VOL06]: https://doi.org/10.1109/nano.2006.1717097
[Wai74]: https://doi.org/10.1145/800290.811303
[WDW24]: https://doi.org/10.1109/nano61778.2024.10628908
[WGT81]: https://doi.org/10.1109/tc.1981.1675734
[WHW21]: https://doi.org/10.1145/3394885.3431607
[WMPW03]: https://doi.org/10.1145/611817.611845
[WNW22]: https://doi.org/10.1145/3489517.3530525
[WRJ23]: https://doi.org/10.1109/iccad57390.2023.10323639
[Wro83]: https://zbmath.org/?q=an:0524.94020
[WW22]: https://doi.org/10.1145/3565478.3572539
[WWG18]: https://doi.org/10.23919/DATE.2018.8342060
[WWS19]: https://arxiv.org/abs/1905.02477
[WWS19b]: https://doi.org/10.1145/3287624.3287705
[WWS20]: https://doi.org/10.1109/isvlsi49217.2020.00022
[WWS20b]: https://doi.org/10.1109/dac18072.2020.9218641
[XLC19]: https://doi.org/10.3233/fi-2019-1779
[YBH21]: https://doi.org/10.1007/978-3-030-81688-9_17
[YFB22]: https://doi.org/10.34727/2022/isbn.978-3-85448-053-2_11
[Yoe70]: https://doi.org/10.1109/t-c.1970.222837
[ZDT17]: https://doi.org/10.23919/date.2017.7927195
[ZXL25]: https://arxiv.org/abs/2509.01149

## 9. Appendix: queries

Sent between 2026-12-24 and 2026-12-25. O = OpenAlex, ar = arXiv, Cr = Crossref, Se = Semantic
Scholar, HA = HAL. A mark `!` says that the database refused that query. The answers, the list of
candidates and the screening decisions are kept beside this file in `sources/litreview/`, which is
not in the repository because it holds abstracts of third parties; the scripts in `tools/` make it
again.

**Circuits and compilers in cellular automata (Q0)**
- `logic synthesis cellular automata` (Cr HA O Se! ar)
- `compiler logic circuits Game of Life` (Cr O Se ar)
- `digital logic gates Conway's Game of Life circuit construction` (O ar)
- `Wireworld computer` (Cr O Se! ar)
- `von Neumann cellular automaton signal crossing logic organs` (O ar)
- `Codd cellular automaton self-replicating computer` (O ar)
- `universal Turing machine Game of Life construction` (O ar)
- `collision-based computing cellular automata logic gates gliders` (Cr O Se! ar)
- `automatic design logic gates cellular automaton rule` (O ar)
- `hardware description language cellular automaton circuit compile` (O ar)
- `verified circuits Conway's Game of Life HOL` (Cr O Se! ar)
- `quantum-dot cellular automata placement routing exact` (Cr O Se! ar)
- `field-coupled nanocomputing physical design` (Cr O Se! ar)
- `nanomagnet logic layout synthesis` (Cr O Se!)
- `cellular automata circuit design automation tool` (O ar)
- `asynchronous cellular automata delay-insensitive circuits construction` (O ar)
- `logic circuits Game of Life construction` (HA)
- `von Neumann cellular automaton signal crossing` (HA)
- `Wireworld` (HA)
- `collision-based computing logic gates cellular automata` (HA)
- `delay-insensitive circuits asynchronous cellular automata` (HA)
- `embedding circuits cellular automaton wires gates` (HA)
- `compiler cellular automaton configuration circuit` (HA)

**Synthesis and physical design with proofs (Q1)**
- `formally verified logic synthesis` (Cr HA O Se! ar)
- `verified hardware synthesis proof assistant netlist` (Cr O Se! ar)
- `translation validation logic synthesis` (Cr O Se! ar)
- `formally verified placement and routing` (Cr O Se!)
- `proof-producing synthesis hardware theorem prover` (Cr O Se! ar)
- `resolution proofs combinational equivalence checking` (Cr O Se!)
- `certifying hardware model checking` (Cr O Se! ar)
- `verified high-level synthesis Coq` (Cr O Se! ar)
- `verified Verilog synthesis` (Cr O Se! ar)
- `formally verified FPGA toolchain technology mapping` (Cr O Se! ar)
- `proof-carrying hardware` (Cr O Se!)
- `certificates k-induction model checking witness circuits` (O ar)
- `certified sequential equivalence checking retiming proof` (Cr O Se ar)
- `certified hardware synthesis proof assistant` (HA)
- `certificates model checking hardware` (HA)

**Libraries and gates found by search (Q2)**
- `automatic gate design silicon dangling bond logic` (Cr O Se! ar)
- `standard cell layout synthesis SAT optimal` (Cr O Se! ar)
- `reinforcement learning design atomic silicon quantum dot circuits` (O ar)
- `SAT search patterns Game of Life` (Cr O Se! ar)
- `search program oscillators spaceships Game of Life algorithm` (O ar)
- `exact synthesis emerging technologies logic` (Cr O Se! ar)
- `counterexample-guided inductive synthesis circuits` (Cr O Se! ar)
- `superoptimization boolean circuits SAT` (Cr O Se! ar)
- `evolutionary design logic gates cellular automata` (O ar!)
- `logic gates excitable medium automatic discovery` (O ar)
- `gate library design field-coupled nanocomputing` (Cr! O Se! ar)
- `SAT solver Game of Life patterns search` (HA)
- `automatic search gliders cellular automata` (HA)
- `exact synthesis SAT Boolean circuits` (HA)

**Speed of logic and real-time computation (Q3)**
- `real-time cellular automata language recognition` (Cr HA O Se! ar)
- `cellular automata computation time lower bound speed of light information` (O ar)
- `firing squad synchronization minimal time solution` (Cr O Se! ar)
- `light cone cellular automata signals speed computation` (O ar)
- `linear speed-up cellular automata` (Cr HA O Se! ar)
- `fastest logic gate cellular automaton delay minimal` (O ar)
- `real-time computation two-dimensional cellular automata` (Cr O Se! ar)
- `signals cellular automata speed` (HA)
- `firing squad synchronization minimal time` (HA)
- `cellular automata Boolean functions computation time bound` (HA)
- `two-dimensional cellular automata real time von Neumann neighbourhood` (HA)

**Mapping, retiming and placement together (Q4)**
- `simultaneous retiming and placement` (Cr O Se! ar)
- `simultaneous technology mapping and placement` (Cr O Se ar)
- `integrated retiming placement FPGA` (Cr O Se!)
- `physical synthesis retiming interconnect pipelining` (Cr O Se! ar)
- `exact placement routing SAT SMT optimal layout` (Cr O Se! ar)
- `interconnect pipelining registers wires retiming` (Cr O Se!)
- `retiming with interconnect delay placement-driven` (Cr O Se! ar)

**Pipelining without a clock margin (Q5)**
- `wave pipelining synthesis` (Cr O Se! ar)
- `wave pipelining majority emerging technologies` (Cr O Se! ar)
- `single flux quantum path balancing retiming DFF insertion` (Cr O Se! ar)
- `buffer splitter insertion AQFP` (Cr O Se! ar)
- `C-slow retiming` (Cr O Se! ar)
- `bit-serial arithmetic digit-serial pipelined` (Cr O Se!)
- `gate-level pipelining superconducting logic synthesis` (Cr O! Se! ar)
- `path balancing technology mapping` (Cr O! Se! ar)
- `wave pipelining FPGA` (Cr O! Se!)

**Universality of rules (Q6)**
- `universality in cellular automata survey` (Cr O! Se! ar)
- `intrinsic universality cellular automata` (Cr HA O! Se ar)
- `search universal cellular automata glider gun logic gates` (Cr O! Se! ar)
- `logical universality Life-like cellular automaton glider gun` (Cr O! Se! ar)
- `universality proof cellular automaton rule 110` (Cr O! Se! ar)
- `small universal cellular automata` (Cr HA O! Se! ar)
- `machine-checked proof universality cellular automaton` (Cr O! Se! ar)
- `two-dimensional cellular automaton few states computation universal von Neumann neighbourhood` (Cr O! Se! ar)
- `universality cellular automata survey` (HA)
- `universal cellular automaton von Neumann neighbourhood states` (HA)
- `Turing universality Game of Life proof` (HA)
- `decidability universality cellular automata` (HA)
- `Banks universal cellular automaton` (HA)

**Construction and self-reproduction (Q7)**
- `universal constructor cellular automata implementation` (Cr O! Se! ar)
- `von Neumann self-reproducing automaton implementation` (Cr O! Se! ar)
- `self-replicating loops cellular automata` (Cr O! Se! ar)
- `self-reproduction cellular automata construction arm tape` (Cr O! Se! ar)
- `self-constructing pattern Game of Life universal constructor` (Cr O! Se ar)
- `evolvable self-replicating cellular automata machines` (Cr O! Se! ar)
- `self-reproducing cellular automata universal constructor` (HA)
- `von Neumann self-reproducing automaton` (HA)
- `construction universality cellular automata` (HA)
