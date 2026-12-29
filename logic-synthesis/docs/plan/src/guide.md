<!-- The text of the guide in docs/roadmap.html. build.py beside this file puts it into the page, page.js sets it.
     # part          ## id | circle in the figure | title | summary          ::: demo NAME          ::: items ID ID ...
     [[some.item]] is a link with the item's state; §V-A leads to that part of the paper's statements.
     Before a paragraph, a point or a table, for the margin beside it:
     ::: says III-B-4 1-2     statements 1 and 2 of what the plan quotes of the paper under that id; without numbers, all of it
     ::: state logic          how far that area is        ::: first N22     what that direction says is to be tried first
     ::: risks K01 K05        what may go wrong           ::: ladder rules    how far that ladder has been climbed
     ::: wide                 the table that follows runs across the margin -->

# What this is about

## aim | | From a description to a pattern that computes | Three conjectures, and what would follow from them

People have built circuits inside cellular automata since von Neumann, cell by cell and by hand: gates, adders, memories, displays. Such a circuit is tied to one rule, and whether it does what it should is known from watching it run. Hardware was made in this way once. Today a circuit is *described*, and programs turn the description into silicon.

This project asks for the same in a cellular automaton, and for more than that, since here the medium itself is a small piece of logic that can be reasoned about without remainder. Three conjectures say what is asked (§I):

::: says I-1
1. **Synthesis.** Give a program the description of a circuit in any hardware language, the rule of a cellular automaton that can compute, and some constraints. It returns a pattern of cells that computes the circuit.
::: says I-2
2. **Optimisation and proof.** The pattern can be made better step by step; it can be proved to be right, not tested; and in the end it can be proved that nothing better exists.
::: says I-3
3. **Universality.** Whether a rule can compute at all is certified by a program that looks for the parts and proves them.

::: says I-6 2-3
The circuits are to take a bit in every generation and to answer sooner than those that people have made. The scope is a whole design flow with a proof for every stage, and beyond it seven questions that a review of the literature found nobody to have answered. It is meant to be published, and it is open at the end.

::: says II-4
One thing would follow for the medium: whoever can describe a circuit could have it, in any rule that has parts, without having learnt the rule. Another reaches further. A proof about a chip is a proof about a model of the chip. Here it can go down to the law of the place itself, 317 gates that hold in every cell. No model lies between the proof and the thing, because the rule is all there is.

## found | | What there is to build on | The rule as a circuit, a fast simulator, and a set of hand-made parts with their experiments

::: wide
| What | What it gives | Where |
|---|---|---|
| The rule as a netlist | Hutton32b in 317 gates, 133 AND, 91 OR, 60 XOR and 33 NOT, at most 55 of them one behind another, checked against the table on all 33 554 432 neighbourhoods; Hutton32 in 342 | [`hutton32b.netlist`](https://github.com/FredericaBernkastel/GHL/blob/master/ghl/src/rule/generated/hutton32b.netlist) |
| A compiler for rules | any rule table that Golly reads as such a netlist, checked against the table | [`ruletable2netlist`](https://github.com/FredericaBernkastel/GHL/tree/master/ruletable2netlist) |
| GHL | patterns and their files, rules by name, and a universe that is stepped fast enough for millions of cells | [`ghl`](https://github.com/FredericaBernkastel/GHL/tree/master/ghl) |
| The component basis reference | 52 parts made by hand, each with its region, ports, function and timing, and 429 experiments that GHL runs | [its page](https://fredericabernkastel.github.io/Hutton32-Computer/component-basis.html) |
| Models | 51 of the parts described as clocked logic, printed in the hardware language Spade | [`hdl/src`](https://github.com/FredericaBernkastel/Hutton32-Computer/tree/master/doc/wiki/hdl/src) |
| Systems made by hand | a decimal counter with its display, a converter to decimal digits, two pixel displays, a memory with its decoder, a demultiplexer; without contracts, and not measured yet | [Hutton32-Computer](https://github.com/FredericaBernkastel/Hutton32-Computer) |
| The paper | definitions and eight propositions, argued by hand; no machine has checked one of them | [its text](https://github.com/FredericaBernkastel/GHL/blob/master/logic-synthesis/README.md) |
| The literature | a review of 228 references on the seven aims, with how each was read | [`literature.md`](https://github.com/FredericaBernkastel/GHL/blob/master/logic-synthesis/research/literature.md) |
| This crate | regions and their machines, in step with GHL, and a solver; the first functions of the workspace are proved in Lean | [`src`](https://github.com/FredericaBernkastel/GHL/tree/master/logic-synthesis/src), [the proofs](https://github.com/FredericaBernkastel/GHL/tree/master/tools/lean-coverage) |

The parts made by hand are the starting point and the mark to beat. They are also the answer sheet: a program that finds them again without having seen them has passed a test whose answers were known before.

# The medium

## cells | | A world that updates itself | One rule for every cell, and a small circuit that is the whole law of the place

Take a plane of square cells. Each cell is in one of a few **states**. Once in every **generation** all cells change together, and what a cell becomes depends on its own state and those of its four neighbours, by a rule that is the same everywhere. This is a cellular automaton of radius 1. There is nothing else in it: no wires, no gates, no clock but the generation. Whatever computes here is a **pattern**, an arrangement of states that does something useful when the rule is applied to it again and again.

The project makes such patterns from the description of a circuit. It begins with one rule, Hutton32b, which has 32 states. State 0 is the **ground**: ground among ground stays ground, so an empty plane stays empty. Eight other states are arrows, four that are quiet and four that are excited. An excited arrow excites the cell it points at one generation later. So a row of arrows is a wire:

::: demo wire

::: says III-A-3
Written as a table, the rule has 32⁵ rows, one for each choice of a cell and its neighbours, more than 33 million. Written as logic it is small: 317 gates that take the 25 bits of a neighbourhood and give the 5 bits of the next state, checked against the table on every row. These gates run the pictures in this text.

::: says III-B-4
They do more than that. Put a copy of them into every cell of a pattern, feed the results back through flip-flops, and the pattern *is* a circuit of the ordinary kind, clocked once a generation (§III-B). Every question about it, whether it computes what it should, whether a better one exists, becomes a question about a circuit, and half a century of methods for such questions applies. The project rests on this one step. It holds for every rule that has a netlist, and any rule table can be given one.

::: items machine.step machine.clauses find.signal

## registers | | A wire is a row of registers | Why a bit a generation, why "faster" means "sooner", and why no cell should sit idle

::: says III-E-9 2
On a chip a wire is a connection. Here it is a row of cells, each of which holds a bit for a generation and hands it on. A wire of 30 cells is 30 flip-flops: it takes in a bit every generation, holds 30 of them at once, and gives each back 30 generations later. Two things that a designer elsewhere has to work for are given. The circuit is pipelined to the last cell, whatever it computes. And a wire can carry a new bit in every generation.

The number of generations that stand for one bit is the **period** of a signal. Period 1 is the fastest there is, since a cell has one state a generation; logic of this period is called serial here. It is the aim for Hutton32b and for every rule that allows it. Longer periods make circuits easier to build, because pulses that come rarely do not get into each other's way, and they pay for the ease with every bit that is ever processed.

::: says III-E-6
Nothing in a cellular automaton moves faster than a cell a generation, because a cell sees no further than its neighbours. A wire at period 1 runs at that speed and fills every generation. In the picture of space and time its signals lie on the edge of what can be reached at all, the light cone, and a set of parts with such wires is called a **light-cone basis** (§III-E).

If signals cannot run faster, and already carry a bit a generation, then *faster* can mean only one thing: less **latency**, an answer that comes sooner after its question. Latency is the first cost in everything below.

The second cost follows from the first picture. Where every cell is a register, waste can be seen. *No cell should sit idle* is the principle, and there are three ways to be idle, each with a number (§IV-C):

::: says IV-C-4
- A *slot* of a port is idle if it carries no bit of a word. The measure is the **duty**, the word bits that a port carries divided by the generations. The serial adder made by hand takes a word of 8 bits every 12 generations: a duty of 2/3.
- A *loop* is idle if fewer bits go round in it than it has cells for.
- A *cell* is idle if it stays at ground inside the frame of the circuit, or if it only makes a bit wait. The measures are the **fill** of the frame, the share of its cells that are not ground, and the **padding** of a wire, its delay less the distance of its ends.

::: says IV-C-9 3
Full in all three respects is the ideal and cannot always be had: a bare wire beside a gate has to make up for the gate's time, and in any layout that is padding. So the principle is a cost to be driven down, next after latency, and every report gives these numbers from the first circuit on. One mistake is easy to make: fill is raised by a smaller frame, not by more cells. A detour fills cells too, and is padding.

::: items contract.framing contract.measures bench.by-hand

## gates | | Gates are made of cells | OR costs nothing, NOT is dear, and nobody knows whether AND has to cost anything

Where two wires end in one cell, that cell is excited when either brings a pulse. This is an OR, and it costs nothing, neither a cell nor a generation. Another kind of cell, the **confluent** cell, is excited when all wires that point at it bring a pulse together: an AND. It hands its signal to every arrow beside it that leads away, so it is the fan-out as well. If opposite each of two inputs an arrow leads away, the same cell lets both signals pass straight on: two wires cross at no more than the cost of a step.

In one point Hutton32b differs from Hutton32, from which it was made. A confluent cell between two inputs that face each other is excited when they agree. This is an XNOR, and with one input that is never driven it is a NOT.

::: demo gates

::: says VIII-3 2-3
Under each gate its streams are set so that an output bit stands beneath the input bits it comes from. How far the output had to be moved is the latency of the gate: 3 generations for the OR, 4 for the other two. Input and output lie 3 cells apart, so a bare wire would take 3 generations as well. What a gate costs *beyond a wire* is its **excess**, and it is the number that counts:

| Gate of the sheet | Latency | Cells between the ports | Beyond a wire | Frame |
|---|---|---|---|---|
| OR | 3 | 3 | 0 | 1 × 3 |
| AND, XNOR | 4 | 3 | 1 | 1 × 3, 3 × 3 |
| NOT | 7 | 4 | 3 | 3 × 3 |
| XOR | 10 | 6 | 4 | 6 × 3 |
| NAND | 11 | 7 | 4 | 5 × 3 |

Who comes from chips finds this list upside down. There the NOT is the cheapest gate of all; here it costs three generations and the OR is free. The list decides how logic is written: with AND, OR and XNOR, and with inversions moved to where an XNOR takes them up for nothing (§VII-A).

These are the costs of gates that people made, and not the prices of the medium. The NOT is the XNOR with an idle input, and the rest of what it costs is the way round the cell of that input. Whether an AND with an excess of 0 exists is not known. Finding out is one of the two questions that the project can take up without building anything first ([[speed.and]]).

One property of the XNOR causes trouble again and again. It is excited when its inputs agree, and two silent inputs agree. So it sends a pulse in every generation in which nothing comes, from the first on, long before data has reached it. The chapter on contracts shows what that does.

::: items check.tiles check.excess contract.marks speed.and

## time | | Distance is time | Signals must meet to the generation, and there is a way of laying out circuits in which they always do

::: says II-3
Two bits that are to meet in a gate have to arrive in the same generation. Not within a margin, as on a chip: a bit that comes one generation late meets the successor of its partner. Since delay is length, the timing of a circuit is its geometry. That is the difficulty of this medium, and it has a remarkable way out.

Let all wires of a layout run only east and south, say. Call the diagonals on which *x* + *y* is constant **fronts**. Then every step of every wire leads to the next front, and whatever way a wire takes, it needs the same time from one front to another:

::: demo routes

A and B go forward only. One is straight with a single bend, the other a staircase, and their signals cross every front together and arrive together, after 18 generations. C goes two steps back north. Each step back costs two generations, one for the step and one to make it good, and its signal arrives 4 generations after the others.

::: says VII-C-10 2
This gives the flow its central idea. Measure every signal from the front and not from zero: its **lag** is the number of generations it is behind a wire that left with it and met no gate. Wires, bends and crossings add no lag. A gate adds its excess. So the lag of every signal is known from the netlist alone, before anything has a place, and so is every place where a signal must be held back to meet another. There a **delay element** is put in, a confluent cell in the wire, for one generation each. After that the circuit may be laid out in any way whatever, as long as its wires run forward, and its timing is right (§VII-C, Proposition 7). On a chip one places first and then learns whether the timing holds. Here it is settled first, and placing cannot spoil it.

::: says X-B-4 3
That a bend and a crossing take no longer than a straight cell, and that a confluent cell in a wire adds one generation, is read off the reference today. The whole idea stands on these three small statements, so they are among the first things to be proved ([[check.unit-wires]]).

::: says III-E-11
Three things have to be said against it. On this grid a detour adds a step and a step back, so all wires between two cells have delays of one parity, and an odd generation can come from a delay element alone. A circuit with a loop needs a wire that runs back; it is counted, as above, and led back last. And a layout whose wires all run forward may be larger than one whose wires may turn: what this discipline costs nobody has measured ([[joint.price]]). It is a discipline that a layout may follow, not a law of the medium.

::: says IV-B-9 4
The rest is arithmetic on differences. If *a* is the generation in which a gate's output begins, every wire says that one *a* is another plus a known number. Such a system has a solution exactly if no loop contradicts itself, and among all solutions the one with the fewest delay elements is found by a linear program, with a second solution that proves that there are no fewer (§IV-C).

::: items check.unit-wires timing.lags layout.monotone timing.least-padding joint.price

## loops | | What goes round | A loop holds as many bits as it has cells; six ways to live with that, and why one of them is ruled out

An adder that takes its numbers bit by bit needs the carry of one bit for the next. The carry goes back to where it came from: a loop. In a loop time is strict. If the netlist has one flip-flop in it, a bit has to come round in one generation, and on this grid the shortest way round is four cells long, with no gate in it at all. A loop of 12 generations with one flip-flop can take a new bit only every 12 generations. This ratio, generations by flip-flops, is the **iteration bound** of the loop (§IV-B).

::: demo loop

::: says IV-B-14 3
The loop above has twelve cells and holds twelve bits, whether they are used or not. There are six ways to close a loop that asks for more generations than it has flip-flops:

1. **A shorter one**: a tighter layout, or faster gates. The search for the shortest carry loop is on the list ([[search.carry-loop]]).
::: says IV-B-16
2. **Unrolling**, where it goes round a known number of times. An adder for 8 bits becomes a chain of eight stages without a loop. The hand did it this way.
::: says IV-B-17
3. **Interleaving**: twelve additions share the loop, one in each generation. No logic is added, and the loop is full. It serves whoever has twelve additions to make.
4. **Look-ahead**: what the carry will be several bits later is computed directly from the inputs. The loop may then take that many generations, at the price of logic in front of it.
5. **Shannon decomposition**: both results are computed ahead, for a carry of 0 and for a carry of 1, and the loop is left with the choice between them.
6. **A longer period**: one bit every twelve generations, on every wire.

::: says IV-C-10 4
The last one is ruled out for Hutton32b, and for every rule with a light-cone basis. It gives away everywhere what the medium offers, for the sake of one loop. If the first five fail, the flow stops, names the loop and says by how much it is too long. In a rule whose wires cannot carry a bit a generation anyway, the period is a cost like the others, and a later chapter comes to that.

::: items timing.loops timing.interleave timing.look-ahead timing.shannon timing.no-longer-period

# What is built, step by step

## s0 | s0 | A region is a machine | The one object that is simulated, proved and searched, written once

Cut a finite set of cells out of the plane. What will happen in it depends on its own cells and on those just outside that it reads, the outer boundary. What it does to the rest goes through those of its cells that are read from outside. So a **region** is a finite-state machine: its state is its cells, its input what the boundary shows, its output its own edge (§III-B). Contracts are statements about such machines, proofs prove them, and searches look for their first state.

::: says III-B-3
The machine is written once and used in two ways. One walk over the netlist of the rule *computes*: on machine words, for 64 environments side by side. The same walk *writes*: the gates as clauses, a formula whose solutions are all runs of the region in all environments at once. Simulation and proof then rest on one definition. If they had two, a difference between them would make each worthless for the other. Whatever is constant in a region, above all its ground, adds nothing to the formula, and most of a frame is ground.

Everything else that concerns patterns exists in GHL and is not written again: the files of Golly, the rules by name, a universe that is stepped and where cells are set and read. A second copy would have to be kept equal to the first. GHL steps cells very fast and gives cells back; it gives no formulas, and that small part is what this crate adds. The price of leaning on GHL is that the crate shares its licence and builds where it builds, which today is x86-64 alone. That is a fault of GHL to mend and no limit of its design ([[machine.all-targets]]).

::: says X-B-1 2
How is it known that the machine is right? It was held against GHL cell by cell and generation by generation: in the 429 experiments of the reference, over their whole length, and in the 24 boxes of the sheet, on three operating systems.

At scale there are two levels. A layout of a million cells is stepped as cells by GHL and as a netlist of tiles by the crate, and the two have to agree at every port. The crate never steps a large region cell by cell.

## s1 | s1 | Count before you search | Which states and rows the hand-made circuits use, and which nobody ever used

The circuits of the sheet were made by hand, by somebody who had learnt what the states are good for. By an estimate they use 16 to 24 of the 32 states. A program has no habits. It can consider every state and every one of the 33 million rows of the table. This is the observation behind Conjecture 2, and the reason to expect that there are better gates than those we know.

::: says IX-1 2-3
An estimate is no number, so the first step counts: which states and which rows occur in the experiments of the reference, and which never do. The count has three uses. It takes the place of the estimate. It orders a search: the states that hands have found useful first, all 32 after. And once cells have been found by search it says what the search adds, in rows that a found cell needs and no hand has used. If there are none, the observation falls, and that would be a result.

There is one use it must not have. The census counts experiments and not circuits. A row that no experiment reaches may be reached by an input that nobody sent. It orders a search and never stands in a proof.

What remains when hands and search have both been counted is a list of rows that nothing uses. On them the rule could be changed without breaking a single known circuit, which opens a question of its own, in the last chapter.

## s2 | s2 | Say what a pattern does | What a part promises, and what it needs from its surroundings to keep the promise

To put parts together without looking into them one has to know what each promises and what it needs. That is its **contract**: as long as the surroundings keep to an assumption, the part keeps a guarantee (§III-C). A contract here gives the region; the ports, each with its cell, its phase (the generation of its first bit) and the states it may show; for every output the one cell that reads it; and the function, as gates and flip-flops with their first values. Two clauses belong to this medium. The part has to leave the ground about it alone, since a wire that ends in ground *builds*: it writes cells. And it must not disturb the wires that feed it.

Such things are easy to forget, and the reference shows it. Its half adder has a table that is right: sum and carry of two bits, 16 generations later. Load it with empty wires, send nothing, and wait:

::: demo half

Three ones leave the sum before any input has come. The inverting cells are excited when nothing arrives, and these ones are theirs. A circuit behind that counts pulses has counted three. The table was right and not enough. So the state in which a circuit starts is part of its contract: here, the state in which a long past of zeros would have left it. Loaded so, it is silent until it is asked.

::: says III-C-5
From contracts comes the statement on which all building rests (§III-D, Corollary 1). If parts lie so that they touch each other at their ports alone, and what one shows at a port is what the other expects there, then every part keeps its guarantee and the whole does what follows from its parts. It is **correct by construction**, and nobody has to look inside again.

Today the reference has regions, functions and timing as prose and tables, and 429 experiments in Python. This step makes data of it that a program reads, for all 52 components, and measures what nobody has measured: duty, fill and padding. It also learns to read a netlist off a pattern. In Hutton32b the state of a cell says what it is and where it points, so the tiles of a circuit, the delay of each wire and the netlist it computes can be read from the cells. Large patterns will be proved in this way.

::: says X-B-5 2-3
Some components are no functions of their streams: they write and erase cells, or a special signal changes what they are. Which of them the definition covers as it stands, and what the others ask for, is itself a result of the step. They come back in the tracks on other rules and on construction.

At scale one contract has to stand for many parts. *Refinement* says when one may take the place of another; *abstraction* sees joined parts as one. Without the two, a system of a thousand parts has no contract that a person can read, and no proof that follows its structure. The counter made by hand is the test, with a contract at every level of its tree.

## s3 | s3 | Proof in the place of trust | How a pattern is proved, and why the program that says "proved" need not be believed

An experiment shows what happened. It does not show what cannot happen. The project keeps the two apart in its words, and every result names its level:

| Level | What it means |
|---|---|
| tested | run in GHL against experiments |
| certified | a proof in a file, accepted by a second program |
| certified least | the same, with refutations of everything cheaper within bounds that are stated |
| mechanised | the statement, and the soundness of the check itself, proved in Lean 4 |

::: says V-A-4 2-3
**Small patterns are proved by going through everything.** A wire cell, a bend, a gate forget: after a few generations nothing of an input is left in them. If *k* generations are enough to forget, then all that the tile can ever do is seen by trying whatever its inputs may show in *k* + 1 generations. These are few cases, and machine words go through them 64 at a time (§V-A).

::: says V-A-2 4-5
**Patterns that remember** cannot be gone through. Put the pattern, its specification and a comparator into one circuit, with a wire that becomes 1 when the two differ, and show that this wire is never 1. For that one looks for a property that holds at the start, is kept by every generation and rules the error out. The proof is three formulas without a solution. Where induction over a few generations does not find the property, stronger methods are tried.

::: says V-A-5
**Large patterns are proved from their parts.** The serial adder has 444 cells. With 317 gates in each, one generation of its frame is about 141 000 gates, and nobody should hand that to a solver. It is proved from its tiles, each proved once; from its joins, that is, which tile may lie beside which, a table that also serves as the design rules of placement; from its timing, wire by wire; and from its start. What is left is whether the netlist so obtained is the one that was asked for, and that is a question about two netlists, the daily bread of circuit design. The cost of a proof then grows with the netlist and not with the cells, and a part that is used a hundred times is proved once.

At the end every component of the reference has one of three verdicts: proved against its contract; refuted, with a stream that GHL repeats; or open, with the reason.

Why should one believe a program that says "proved"? One need not. It leaves a **certificate**, a file with tiles, delays, statements and the data of their proofs, and `ca-check`, a small second program written apart from the first, goes through it. A fault in the large program then costs a certificate and not the truth. What has to be trusted shrinks to three things, counted in lines: the netlist of the rule, the definitions, and `ca-check`. The checker is tested as hard as what it checks: faults are put into certificates on purpose, and it has to refuse them.

::: state solver
The solver that finds refutations is the crate's own, about 800 lines (D01). Its answers are not taken on trust either: a solution is checked by evaluating it, a refutation by its log, clause by clause. So its standing matters less than control over it. It runs the same way every time, and it can be told to decide the cells of a pattern before all else. Whether it is fast enough is not known. That is the first risk of the whole plan, and [[solver.speed]] measures it before the search rests on it.

::: says VI-B-1 2
Two habits guard the rest. A verified contract is a *type* that the checker alone can make, and a layout is made of verified tiles alone: what reaches a user of the crate has passed the checks because the program would not compile otherwise, not because somebody ran a test. And the first goal is modest and hard: a verified light-cone basis of Hutton32b, that is, wires of every length, fan-out, crossing, gates and sources with proofs. Wires of every length cannot each have one. The proofs are of finitely many tiles, and an argument that is written down once, the **scheme**, leads from them to all wires. Layouts, other rules and universality stand on it.

## s4 | s4 | From a netlist to cells | Conjecture 1 as a program: the stages of circuit design, each changed by one fact of the medium

In goes a netlist of gates and flip-flops, the form to which any hardware description language brings the synchronous part of a design. Out comes a pattern at period 1 with a certificate. Between them lie the stages that circuit design has known for decades, and each is changed by something that holds here and not there (§VII):

| Stage | What it does | What is different here |
|---|---|---|
| Logic optimisation | fewer gates, less depth | depth is latency, generation by generation; ORs are free, inverters dear |
| Mapping | covers the netlist with cells of a library | the library is the set of proved tiles, and a cell costs differently for each input and each way of turning it |
| Timing | when each signal is where | exact, without margins, and settled before anything has a place |
| Loops | what goes round | closed at period 1, by one of five ways |
| Placement and routing | gives everything its cells | any forward way is as good as another; what may lie side by side is a table |
| Arithmetic | adders, multipliers and the like | bit by bit, where the carry is the only loop |

::: state logic
**Logic.** Sharing what occurs twice, rewriting small pieces and balancing for depth come first; then what no output can see, signals that are always equal, and states that are never reached. The passes with which the rule's own netlist was brought from 367 to 317 gates are where this starts.

::: state map
**Mapping.** A netlist is covered with cells of the library, the earliest outputs first and the fewest delay elements then. The library grows with every cell that the search finds. Whether the usual way of covering finds the best cover when each input of a cell has its own cost is an open question with an item of its own ([[map.least-lag]]).

::: state layout
**Placement and routing.** The first version lays out every netlist without a loop, by a construction that always comes to an end: existence before quality. The wires that close loops are led back last. The second version searches among partial layouts, the cheapest first, and then takes out the slack: gates are moved against the flow and cuts of surplus wire removed, and neither can harm the timing. Layouts whose wires may turn are built beside it, where routes have a length to keep and compete for cells. Small circuits are laid out exactly, with a proof that no smaller frame will do, so that one knows what the quick methods leave on the table.

::: state timing
**The start.** A circuit with a memory has to begin somewhere, and here its wires hold bits from the first generation on. So it is loaded as if it had been running: every tile is in the state in which a possible past would have left it. If the first state of a machine has no past, because the machine leaves it for good, a source that fires once stands in for it (§IV-B).

::: says VII-D-5 4-5
**Rate and area.** A wire carries a bit a generation and no more. Who needs more unfolds the circuit to several wires side by side; the bound of each loop stays where it was, so look-ahead or interleaving goes with it. Who has slots to spare folds two operations onto one operator. Words are set in their slots as tightly as the loops allow, and where several streams share loops, a timetable says which runs when.

::: state arith
::: says VII-G-2 2
**Arithmetic.** Bit by bit, almost everything is an adder with something around it, and its carry is the only loop. There is a way to do without. An adder of *three* streams can return two, one of sums and one of carries, a carry simply arriving a slot later, and has no loop at all. Long sums are kept in this form, and the carry is resolved once, at the end. Adders, multipliers, dividers, converters, shifts and filters are generators: each gives its netlist and its contract for every width, with a proof for all widths at once where induction finds one.

::: says VIII-1 2
**Every pass owes a proof.** Three forms serve them all. Two netlists come with a refutation of their difference. Potentials or lags are checked wire by wire. A layout is checked against the table of joins. A pass without a certificate does not go in. The front end, a tool outside that turns a language into a netlist, is trusted for nothing: the specification of a certificate is the netlist that came in.

::: state system
**The mark to beat.** This is the serial adder of the sheet, eight half adders in a chain, laid out by hand. Give it two numbers:

::: demo adder

::: says V-B-5
It takes 157 generations. The first input and the output lie 43 cells apart, and nothing can cross that in less than 43. Between 43 and 157 there is room for a better adder, and the first targets of the flow are to use some of it: the same chain laid out anew; the same after optimisation; a full adder with its carry in a loop, interleaved; the carry by look-ahead, and by Shannon decomposition; and an adder of three numbers that hands its carries on as a stream of their own and has no loop. If none of them is faster, the record names the loop or the wire that costs the difference. That would be a result as well.

(Try 255 and 1. A carry can travel eight bits in this chain and no further, so the sum comes out as 0. A list of examples might never show it. A contract has to say it.)

::: says VII-F-12 2-4
**At scale** the ladder goes from operators to a counter, a memory, a display, a processor and a computer. The adder has eight half adders in 444 cells. If that is a guide, a processor of some thousands of gates takes about a hundred thousand cells, and more with its memory. What that asks for is plain: layouts whose making takes little longer than they are large, proofs that follow the hierarchy, components that are laid out and proved once and placed as often as they are used, a change that remakes its own window alone, and a search that is called for cells and windows and never for a system. The flow then chooses the treatment of every loop itself, by cost, says what the other ways would have cost, and puts a lower bound beside every latency.

::: state use
**A flow becomes a tool** when somebody else can use it. The constraints lie in one file: ports with their fronts and phases, bounds on latency, cells and frame, and for each loop its treatment or the freedom to choose. A request that cannot be met is answered with a proof that it cannot, which is more than a search that gives up (§IV-D). Reports name what costs: the path that sets the latency, the loop that sets the number of streams, the wires that hold the delays, the cells that stay at ground. Designs enter from Spade or Verilog, a circuit can be watched in GHL-UI with its netlist beside it, and the crate is released with its library of proved cells.

## s5 | s5 | Cells that nobody drew | A search through all patterns of a few cells that ends either with a better gate or with a proof that there is none

So far everything arranges cells that people have found. The medium holds far more. A square of 3 × 3 cells has 32⁹ patterns, about 3.5 · 10¹³, and one of 4 × 4 has 1.2 · 10²⁴. One of them may be an AND that costs nothing, or an XNOR that takes both of its inputs from the front. This step looks (§V-C).

::: says V-C-7 1-4
It does not look by trying them. *Is there a pattern that is right for every input?* is a question with two halves, and each gets a solver of its own. The first proposes: a formula over copies of the rule's 317 gates, one copy for each cell and generation, in which the cells of the pattern are the unknowns, five bits each, asks for one that is right on the few inputs collected so far. The second checks the proposal on all inputs. If it fails, the input that shows it joins the collection, and the first has to do better. In the end a pattern passes, and is proved. Or no pattern is right even on the inputs collected, and then there is none.

::: says V-C-1 2-3
The second ending is worth as much as the first. Lower the cost and ask again, and when the answer is no, the last pattern found is the best there is, within the region that was searched. Hence a rule that holds for the whole project: **both answers count**. A question is answered by a pattern or a theorem, or by a refutation within bounds that are stated. A search that is given up is reported with what it covered.

Several things keep the questions small. A pattern may be turned and mirrored, and need not be sought eight times. Latencies below the distance of the ports are ruled out without a search. The states that the census found come first. Each of these reductions is measured alone, because each could be wrong, and one that saves nothing is left out. The search is tried on known answers before it is believed: the bend, the crossing, the AND and the XNOR of the sheet, from their contracts alone.

::: says V-C-10 9
Then it goes to work, on the gates of the sheet first. After them come *windows*: a piece of a working circuit has a contract from its neighbours, and one that asks less than "right for every input", since the piece has to be right only for what occurs there. Any pattern that keeps this contract may take its place.

::: says V-C-13 4
Two warnings go with every result. A bound says nothing beyond its region: a refutation on 4 × 4 cells leaves 5 × 5 open. And the best parts do not make the best whole.

## s6 | s6 | Find again what is known | A basis from the netlist of the rule alone, with the hand-made one as the answer to compare with

Suppose the sheet did not exist. Could a program find a set of working parts from the netlist of the rule and nothing else? If so, no rule needs an expert who has lived with it for years, and Conjecture 3 has its procedure: one that takes a rule and, if the rule can compute, shows that it can (§VI-E).

::: says VI-B-2
It needs three things: the netlist, bounds on the patterns, and a **scheme**, which says what to look for. The scheme for Hutton32b says that a wire is one cell wide, has two states and moves a cell a generation. Then the first stage is quick. It goes through the table for pairs of states that pass a bit along. Four pairs are known, one for each direction; whatever else passes is a finding. The second stage is the search of the last step, with the contracts that the scheme names: corner, fan-out, crossing, gates, and the element that shifts the parity. The third puts the certificate together.

::: says VI-E-8 1
Hutton32b is the place to try this because the answers are known and are not used. The first test is small: wire and corner, from the netlist alone. If the search stops on the way, the stage at which it stops and what it cost are the result.

At scale the search is given less. That a wire is one cell wide, of two states and of speed one is a choice of the scheme, and a search that leaves it open may propose schemes of its own. And the same is asked of two more rules, whose parts their literature built by hand.

## s7 | s7 | Where a crossing costs | Rules that are less kind, and what the flow does when wires cannot cross, or cannot carry a bit a generation

Hutton32b is kind. A crossing costs a step of wire, a delay costs a cell, and a wire takes a bit in every generation. Other rules offer less, and the flow has to know what to do.

::: says VII-F-15 2-4
**If a crossing takes time, or has to be built,** the trick with the fronts fails at first: which wires cross is known only once they are routed, and then the lags change. There are two ways to settle it before (§VII-F). In the *planar flow* the netlist is rearranged so that no wire crosses another, by doubling a node or by building a crossing from three XOR gates, whichever is cheaper at each level. Or the order of the nodes on every front is chosen first. That fixes which wires cross, and each crossing becomes a gate like any other, with an excess of its own.

::: says VII-E-2 6
**If a delay costs many cells, or no wire carries a bit a generation,** exact meeting is too dear. *Relaxed synchronisation* holds every input for *x* slots in place of one. Signals then need not arrive together; it is enough that they overlap, and every output is right in a stretch of slots whose length is known exactly (§VII-E, Proposition 8). The bargain is plain: delay elements saved against a throughput divided by *x*. It asks for contracts that name the stretch in which an output is right, and, for machines with state, for a register that opens once in *x* slots, a pattern that has to be found first. In such rules the period is a cost like latency and cells. For Hutton32b it stays 1.

::: says VI-E-3
Each kind of signal needs a scheme of its own: wires with a direction, as in Hutton32b; wires without one, on which a pulse is followed by a state of rest that keeps it from turning back; and patterns that travel through empty space, as the gliders of the Game of Life do.

The rules are taken in tiers. Hutton32 comes first: it is the parent of Hutton32b, its netlist exists, and the comparison says in generations and cells what the XNOR is worth. Then von Neumann's rule with 29 states and Nobili's with 32; then rules with other signals, WireWorld, Codd's rule, that of Banks and the Game of Life; and at last a whole class of 4096 rules, gone through without exception. The same benchmarks run in every rule that has a basis, so that rules are compared by what their circuits cost.

## s8 | s8 | Numbers that anyone can get again | What is measured, what it is compared with, and why losses are printed too

A claim of this project is a number with a command that produces it, from a clean checkout, with the machine, the time and the exact source in its record. No number is typed into a text. What failed is kept beside what worked, and a circuit on which the flow loses to the hand is named under the table.

Every pattern that is made is reported with the same measures:

| Measure | What it says |
|---|---|
| latency | generations from a question to its answer |
| frame and fill | cells of the rectangle, and how many are off the ground |
| duty | bits of words that a port carries, by generations |
| padding | delay of the wires beyond the distance of their ends |
| lag | generations behind the front at the outputs, and the delay elements it took |
| volume | cells of the frame times generations between two results: what one result costs |
| gap | latency and frame beside the bounds that are proved for them |
| proof | the level: tested, certified, certified least, mechanised |

One word of the hand-made adder has a volume of 444 cells times 12 generations, 5328.

::: says IX-9 2
Three things are compared. The circuits and systems made by hand are the first. The second is the flow itself, held to tiles of one size on a grid: that is how circuits were built in cellular automata from 1970 to the compilers for the Game of Life, and it shows what cells of different sizes and speeds are worth, without a tool from outside. The third is the flow with one of its techniques switched off, each in turn. The circuits are the 51 components of the sheet that have a model, the adders in every form, the arithmetic part of a public suite, and small functions on which the nearest technology reports its results.

The programme measures itself as well: the lines that have to be trusted; the share of the Rust code that Lean has checked; the size of certificates and the time to check them, beside the time to make the design; the share of faults that the checker catches; the functions and regions that the atlas covers; the rows of the table that a search uses and no hand did; the gap to the bounds; the rules with a certificate, a refutation or bounds. For the time of a run, or the size of a search, no mark is set before one has been measured.

# What is asked, track by track

## t1 | t1 | Can everything be proved? | Certificates from every pass, a checker that is itself proved, and the code under both

*A step builds something; a track asks something. There is one for each aim that a review of 228 references did not find reached (§VIII). The hypotheses are what the project expects and has not shown. They stand here to be refuted as much as to be proved.*

**What is known.** There are verified tools for the front of a design flow, certificates for the equality of circuits after optimisation and after retiming, and one verified compiler, for one machine in the Game of Life. Tests of a commercial place-and-route engine find errors in it. No flow was found whose every stage leaves a proof.

**What is expected.** Every pass has a certificate that is checked in little more time than it takes to read (H1.1). What has to be trusted stays small, with a checker of a few thousand lines (H1.2). Proving costs less than doing: all certificates of a design are checked in less time than the design took (H1.3). And the programs themselves can be proved, not only what they return (H1.4).

::: says X-B-2 2
**The statements.** The definitions and propositions of the paper were argued by hand. They are written again in Lean 4, in the order in which the flow leans on them: the setting and Lemma 1; the statement on joined parts; the timing; correctness as an invariant; then bounds, certificates and the synthesis from a basis. A refutation from the crate's solver may become a theorem as it is, since Lean has a checker for such logs whose soundness is proved. At the end stands one sentence for one circuit: *this pattern implements this machine under this rule*, with nothing assumed but Lean's logic.

**The code.** All Rust code of the workspace is to be proved, through hax, which carries Rust functions and the contracts written on them into Lean (D05). The badge in the repository's README shows the share of lines so far. It says that what the contracts state is proved, and not that they state enough. In each crate one statement carries the others:

| Crate | The statement that matters |
|---|---|
| `ca-rule` | a netlist evaluated on machine words gives, bit for bit, what its gates give one case at a time |
| `ca-check` | what it accepts holds by the definitions |
| `logic-synthesis` | a pattern that it returns has been accepted by `ca-check` |
| `ruletable2netlist` | the netlist it returns equals the table on every neighbourhood |
| `ghl` | a universe stepped by *n* generations is the rule applied *n* times, whichever engine steps it |

`ca-rule` comes first, because every other crate stands on it and it is the smallest. `ghl` comes last: it has more than four fifths of the lines, and all of the code that hax does not take, which is unsafe code, threads and the engines on the graphics card. Whether a function counts when its proof rests on an assumption about such code is a decision that is open (D17).

**A result is** for every pass the size of its certificates, the time of the check and the share of faults that were caught; the trusted base in lines; the pass that resists, if one does; and the theorem about one circuit.

**What stays open.** A theorem that begins at the meaning of a hardware description and not at the netlist.

## t2 | t2 | What is the best library of a rule? | An atlas: for every small function the least cell, with a proof that there is nothing less

**What is known.** In three other media gates were found by programs, and in cellular automata single patterns and whole rules. A search for logic cells with ports and timing, exact and with refutations, was not found.

**What is expected.** Some gate of the sheet is not the least there is, and the better cell uses states or rows that no hand has used (H2.1). This is the observation behind Conjecture 2, said so that it can fail. And all functions of two inputs are within reach of the crate's own solver on regions up to 4 × 4 cells, while those of three need the reductions or a solver from outside (H2.2).

::: says VII-B-3 3
**The atlas** is a table. For each of the 16 functions of two inputs, and for every arrangement of its ports toward a front, it gives the least excess, at that excess the fewest cells, the pattern, and the refutations of everything below. No function is taken for another by swapping or negating inputs until a search has shown that the swap is free, since in this medium it can cost something. The 256 functions of three inputs follow, and with them cells that remember, sources of every short period, and whole small circuits as one cell.

**A question with a price on it.** A cell of Hutton32b holds five bits, and a cell of wire carries one. Is there a pattern that delays a stream by *k* generations in fewer than *k* cells? If so, all padding becomes cheaper at once ([[atlas.delays]]).

**A result is** the atlas with its certificates; for every gate of the sheet a better cell or a proof that there is none within the bounds; and the count of states and rows that found cells use and no hand did.

**What stays open.** What the winning cells have in common, and what that teaches the search.

## t3 | t3 | How fast is logic? | Which functions cost nothing beyond a wire, in a region of any size

**What is known.** One paper of 1987 solves the matter asymptotically, for the time that Boolean functions take in two-dimensional media of this kind. It is known here by its review alone. The exact question, for a given rule and a single gate, was not found.

::: says V-C-11 2-4
The **least excess** of a function, for given places of its ports, is the least that any cell computing it can have: any cell on regions up to a bound, or any cell at all. There are three lines of attack.

*Within bounds, exactly.* The atlas gives the least excess on small regions. A search can do no more.

::: says VIII-4 2
*For regions of any size.* A bound that holds for every region cannot come from a search over regions, but it may come from causality. At excess 0 a bit reaches every cell on its way in the earliest generation there is. So each cell meets that bit once, in the generation in which the front passes, and what it then becomes is the rule applied to the two cells behind the front, which carry the bit, and to cells that the bit has not reached. Hence whatever *any* region can do at excess 0 lies in the closure of the input signals under a handful of operations that are read off the table. If the signal of AND is not in that closure, no region of any size computes AND as fast as a wire. This is a plan of a proof and no proof. That the closure takes in everything a region can do is what has to be shown ([[speed.closure-holds]]).

*By families.* Known excesses give laws of growth. The XNOR of the sheet costs 1 generation for one input and at least 3 for the other. A tree of such cells takes the parity of at most this many bits:

| Lag | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|---|
| Bits | 1 | 1 | 1 | 2 | 3 | 4 | 6 | 9 | 13 |

Each number is the one before it plus the one three before. They grow by a factor of about 1.47 a generation. An XNOR that costs 1 for both inputs would double them. That is what one better cell is worth.

**This track waits for nothing.** The closure needs the netlist of the rule alone. It is one of the two shortest ways from here to a result.

**A result is** the table of least excesses within bounds; statements that hold for every region, where the closure decides; and laws of growth for parity, addition, comparison and multiplication.

**What stays open.** How such exact numbers stand to the result of 1987, and whether they say anything of what a rule can compute at all.

## t4 | t4 | Space and time as one problem | What it costs to settle timing first, and what all stages at once could do better

**What is known.** Pairs of mapping, placement and timing have been solved together. One method joined logic, placement and routing, for a few gates and without loops, and the framework that had it has dropped it. The lags take the timing out of the problem for layouts that run forward.

::: says VII-B-5 1
**What is asked.** What does the discipline of running forward cost? How close can the inputs and outputs of a netlist be brought, since that distance is all that placement adds to the latency? How short can a loop be laid, and with it the number of streams that share it? And how far do stages, one after another, stay behind all of them solved at once?

**What is expected.** A netlist without loops, whose ports may lie on fronts, has a forward layout as fast as any (H4.1). The reason to expect it: on every path the latency is at least the distance of its ends plus the gates on it, and a forward layout pays no more on the path that decides. What could refute it is room: wires that turn back may bring ports closer than wires that do not. And to find the least extent of a forward layout is hard in general, and easy for trees (H4.2).

**How.** Small netlists are solved exactly in both kinds of layout, and the difference is printed. For large ones a relaxation gives a bound that no layout can go below. Then come classes of netlists for which the best can be computed, beginning with trees.

**A result is** the tables of these gaps, stages beside all at once and forward beside free; statements on how hard the problems are, with proofs; and an algorithm with a proved guarantee for a class of netlists.

**What stays open.** An algorithm with a guarantee for netlists in general.

## t5 | t5 | How full can a pipeline be? | Circuits in which every cell works in every generation, or a proof of what prevents it

**What is known.** To balance paths at the least cost is a studied problem in superconducting logic, posed mostly in levels of gates. To fill loops by interleaving is classical.

::: says VIII-6 2
**What is expected.** Most of the delay elements that arithmetic needs, mapped as it is written, disappear when the form of the logic is chosen for them (H5.1): an AND of eight inputs that arrive together wants a tree, and one whose inputs come one after another wants a chain. And words can follow each other without a gap, at the price of one stream of control at the period of the words that clears the carry (H5.2).

**How.** The measure that joins the others is volume, the cells of a frame times the generations between two results. For every benchmark the best trades between latency, cells and duty are drawn, each point a certified circuit. More streams through one loop, and more wires side by side, are tried on the adder and on the processor. In rules where padding is dear, the other end of the trade is drawn: what held inputs save in cells for what they lose in throughput.

**A result is** a circuit at duty 1 without padding, or for each circuit the proof of what prevents it, and the curves of the trades.

**What stays open.** The capacity of a rule: how many bits a cell can process in a generation, over all circuits there are. The theory of area and time of integrated circuits has bounds of this kind. Whether this medium is one of its models has to be looked up before anything is claimed.

## t6 | t6 | Which rules can compute? | A verdict for every rule of a collection, and for every single rule of a class of 4096

**What is known.** That a rule is universal is proved by parts that people build. No such proof was found that a machine has checked, and no search that yields one. What a certificate has to establish in two dimensions is known exactly. There is no general method for showing that a rule is *not* universal.

::: says VI-B-4
A certificate says yes. A search that ends without one says little. To say no, one needs a property that can be read off a rule's netlist and that rules out a basis. The candidates are few so far: a rule that is linear; a rule in which every pattern on the ground dies or comes to rest; a rule that carries no signal at all. Each has to be proved, or found in the literature, before it is used.

**What is expected.** The scheme written for Hutton32b certifies its older relatives with changes to the patterns alone (H6.1). And properties of this kind exclude a large share of the class (H6.2).

**The class.** Two states, the four neighbours, and a rule that looks the same from every side. A neighbourhood then has 12 cases, and there are 2¹² = 4096 rules. Two states on this neighbourhood are enough for a universal rule. The class is small enough to give every one of its rules a certificate, a refutation, or the bounds that were searched. A few things are known by counting: 2048 of them keep the ground at rest, 1024 more do once the two states are exchanged, and 1024 have no state at rest at all. Only 8 are linear, so that property alone will not exclude many. And none has a wire with a direction, because a rule that a mirror leaves unchanged cannot tell a cell's front from its back. Signals in this class are patterns that move.

**This track waits for nothing either.** Which of these rules have moving patterns can be tabulated from their tables today ([[class.signals]]).

::: says VI-C-2 7-8
**A result is** the table of the collection; for the class the count of each verdict; the properties that exclude, with their proofs; and the theorem that a certificate makes a rule intrinsically universal, written out against the definitions.

**What stays open.** Whether intrinsic universality can be decided at all in two dimensions. The sources read do not say.

## t7 | t7 | Can circuits build circuits? | Contracts for patterns that change their own region, up to a circuit that writes another one

::: says VIII-8 4-5
In Hutton32b signals on special wires write and erase cells. That is how von Neumann's machine reproduced itself, on paper, and it is outside everything said so far: a contract fixes the region of a pattern, and here the region grows. Constructing machines are known as designs made by hand. What has been automated is the discovery of small structures that copy themselves.

The track has five stages of its own:

1. **What the sheet builds.** Which components write and erase cells, and what each of them does.
2. **A contract for a writer.** A pattern that reads a stream and, on ground that is promised to be empty, leaves a given pattern in a given place and comes to rest. For one stream the run itself is the proof. For all streams of a kind it is an induction on their length.
3. **From a pattern to its stream.** A compiler that orders the cells of a pattern so that nothing written acts before all of it is there.
4. **A circuit that builds a circuit.** A synthesised writer reads the stream of a synthesised circuit, and one certificate covers the whole.
::: says VI-C-4 2-3
5. **A store without bound.** A memory that adds a cell whenever it is full, proved by induction on its size. It is what is missing between "every finite machine can be built" and a computer in the full sense from a finite pattern on empty ground (§VI-C).

**What is expected.** A layout that runs forward can be written front by front, from its outputs back to its inputs, by an arm that withdraws: what is written lies ahead of every signal that could reach it (H7.1).

**A result is** the definitions, as an extension of those of the paper; a writer with a contract and a certificate; the compiler; one synthesised circuit that builds another; and a store that grows, with its proof.

**What stays open.** A universal constructor, a machine that reproduces itself, synthesised and certified, and circuits that are changed while they run.

# How the work is ordered

## order | | First one proved circuit, then breadth | Why the phases come in this order, and what does not have to wait

The plan has three stretches, and each gives something that stands without the next.

**Phases P1 to P3 end in one proved circuit**: a verified basis, and the reference's adder made from its model, certified, and set beside its 157 generations. This shows that contracts, a checker and a flow fit together, on one circuit of one rule, and by how much the flow beats or misses the hand. It is a proof of concept. It is where the work starts and not what it is for: one circuit says nothing of a flow, and a flow that has run once has proved one layout and no stage.

**Phases P4 to P7 make a flow that scales**: a library from the medium itself, every stage in a second version with a bound beside its results, systems up to a computer, and other rules. **Phase P8 gives answers**: for each aim a theorem, an algorithm with its guarantee, or data with certificates, fit to publish.

These do not stand in line. A track begins when what it needs exists, and two need nothing but the netlist of a rule: whether AND can be as fast as a wire, and which of 4096 rules carry a signal. They are the shortest way to a first result of research. The shortest way to a first proof is the type of a contract and the proof of tiles. The shortest way to a first synthesised circuit adds joins, certificates, a cover, the lags, and a layout that need not be good.

::: risks K01 K03 K05
The dangerous things come early, while there is room to be wrong: whether the solver bears formulas of this size, whether the tables of joins leave layouts any room, whether components have contracts at all. What the project does if one of them fails is under *Risks* below.

Two ladders say how far the flow has come. In the figure their rungs are the rings.

::: ladder circuits
| Circuits | Mark made by hand | What is to be shown |
|---|---|---|
| Gates | the gates of the sheet | each found again from its contract, and bettered or proved least within stated bounds |
| Adders | 16 and 157 generations | less latency at a duty that is not lower |
| Arithmetic | the converter to decimal digits | a library of operators with a contract and a certificate for every width that is built |
| Counter | the decimal counter with its display | a system with state and control, from a description, at the rate of the one made by hand or above it |
| Memory and display | those made by hand | regular structures from generators, under a proof that holds for every size |
| Processor | none measured | thousands of gates, loops through an arithmetic unit, a memory |
| Computer | the name of the repository of the sheet | processor, memory and display as one system, synthesised and proved from its description |

::: ladder rules
| Rules | What is asked |
|---|---|
| Hutton32b | everything above |
| Hutton32, its parent | a certificate under the same scheme, and the same benchmarks |
| The older family: von Neumann's 29 states, Nobili's 32 | certificates; crossings that cost; the parts of their literature as marks |
| Other signals: WireWorld, Codd, Banks, the Game of Life | a scheme for each kind, and held inputs where the period is long |
| A whole class of 4096 | a certificate, a refutation or bounds for every single one |

What comes out is written up in texts that name what they claim, what they rest on, and which literature has to be searched again before they claim it. A claim of being first is made only after that search. No text says that a bound within a region holds beyond it, or that a hypothesis is true.

## beyond | | Directions without an end | Eight places to go from here, each with the first thing to try

Beyond the aims lie questions that have no state in which they are done. None is an item of this plan. Each is noted with a first step, so that whoever arrives there knows where to begin.

::: first N22
- **The rule as a variable** ([[N22]]). Hutton32b was made from Hutton32 by hand, by giving a meaning to transitions that nothing used. The census lists the rows that are free, the atlas says which functions are slow. Turned round: which change of the free rows gives the fastest library, with every existing circuit still working?
::: first N23
- **Other grids** ([[N23]]). With eight neighbours a signal may run along a diagonal, and a front is another set. In three dimensions wires pass over one another. In one, nothing can cross.
::: first N24
- **A language for the medium** ([[N24]]). A hardware description whose types carry lag and duty, so that a design that cannot be balanced does not compile.
::: first N25
- **Layouts made for the simulator** ([[N25]]). GHL steps a pattern that repeats itself far faster than one that does not. Regularity is then a cost that no other medium has.
::: first N26
- **A public table of records** ([[N26]]). The least known pattern for every function and every measure, where an entry comes with its certificate and falls to a better one, or stands by a refutation.
::: first N27
- **Back to hardware** ([[N27]]). A layout that runs forward is a layout under a clocking scheme of field-coupled nanocomputing. Whether certificates, lags and an atlas are of use there is for that field to say.
::: first N28
- **Other ways of updating** ([[N28]]). Rules whose cells do not change all at once, and rules that can be run backwards, in which nothing may be erased.
::: first N29
- **A theory of speed** ([[N29]]). Rules are compared by which can simulate which. Do such simulations keep the least excesses? Then rules could be ordered by how fast they compute, and not only by whether they do.
