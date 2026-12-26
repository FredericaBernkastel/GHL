# Logic Synthesis in Cellular Automata of Radius 1: Contracts, Certificates and Light-Cone Timing

**Liserotte W.** (independent researcher)

**Abstract**: Circuits in cellular automata are built by hand. For Hutton32b, a rule of 32 states on the von Neumann neighbourhood, a sheet of 52 documented components carries a bit a generation on every wire and uses an estimated 16 to 24 of the 32 states. This paper sets out what it takes to synthesise such circuits from a hardware description, and to prove them. It gives a formal setting: a region of cells as a finite-state machine, contracts that compose, implementations of a synchronous specification with ports, phases and a period, and a basis of tiles. A light-cone basis has period 1 and wires whose latency is their length. In this setting the paper argues eight propositions, in outline and by hand. A basis implements every specification at its period, with loops closed by look-ahead or by interleaving. Correctness is an invariant of a circuit made of copies of the rule's netlist, and optimality within bounds is decidable. Under a scheme, universality has certificates that a machine can check. In a layout whose wires all run with one diagonal of the grid, timing is settled on the netlist before placement, and a circuit without state tolerates unbalanced paths if its inputs are held. The paper lays out a flow of synthesis with a certificate for every stage, sets it against a review of 228 sources, and names seven aims that the sources read do not reach. Nothing of the flow is built, and no machine has checked a proof.

**Index Terms**: Cellular automata, logic synthesis, formal verification, retiming, placement and routing, technology mapping, universality, von Neumann neighbourhood.

---

**Code and data**: This paper is the README of the crate `logic-synthesis` in the repository <https://github.com/FredericaBernkastel/GHL>. The crate is a library, to be used by [GHL-UI](../ui); it holds a solver for satisfiability ([`src/sat.rs`](src/sat.rs)) and nothing else yet. [roadmap.md](roadmap.md) sets out the programme of work, and [research/literature.md](research/literature.md) the review of the literature with its method. The text is kept in [research/whitepaper_src.md](research/whitepaper_src.md) and built into this file by `research/tools/build_readme.py`, which numbers its sections, equations and references. The components that a pattern can be built of are documented for Hutton32b, each with its ports, timing and limits measured in GHL, in the [component basis reference](https://fredericabernkastel.github.io/Hutton32-Computer/component-basis.html), called the reference below; the pattern that holds them, `component-basis.rle`, is called the sheet.

**Status**: A working paper. A statement marked *Proposition*, *Lemma* or *Corollary* is argued here in outline, and none has been checked by a proof assistant. A statement marked *Conjecture* is open. Numbers given as marks are those of the reference and no results of this paper, which reports no experiment.

**AI use**: This paper was written with the help of Claude Fable 5.2 <<noreply@anthropic.com>>, which also searched and screened the literature; [research/literature.md](research/literature.md) says how.

## Introduction {#intro}

Circuits in cellular automata have been built by hand since von Neumann's automaton, for which organs of uniform size and delay were specified in 1970 [[Tha70]]. The practice has gone far. For Hutton32b, a rule of 32 states on the von Neumann neighbourhood, the reference documents 52 components of one sheet, among them logic gates, delay elements and a source of period 1, with their functions, delays and limits held by 429 experiments (Section {S:hutton}). Its gates have a bit period of one generation, and its wires move a signal one cell a generation, the fastest that a rule of radius 1 allows. What is missing is everything that the design of circuits has had for decades: a description at the level of registers, a tool that turns it into a layout, and a proof that the layout computes what was described. The nearest work compiles circuits to the Game of Life with tiles on a grid and no proof [[Car20]], or proves one fixed machine [[MC25]] (Section {S:related}).

This paper starts from three conjectures.

> **Conjecture 1 (synthesis).** Given the description of an IP in any high-level HDL, a Turing-complete rule of radius 1 in netlist form, and a set of constraints, a pattern that implements the IP in the rule can be synthesised.

> **Conjecture 2 (optimisation and proof).** The synthesised pattern can be optimised, its correctness can be formally proved, and its optimality can be formally proved. The netlist form of the rule makes this possible, by a proved descent (Definition 3).

> **Conjecture 3 (universality).** Given a rule in netlist form, its Turing-completeness can be certified by a semi-decision procedure.

Three terms of the conjectures are defined further on. A *proved descent* (Definition 3) is a search in which a cheaper pattern that is right on a finite sample of the inputs is proposed, takes the place of the present pattern only if it is proved right on every input, and otherwise leaves an input on which it fails, which joins the sample. To *certify* is to exhibit a certificate, a finite set of statements that a machine checks (Definition 5). A *semi-decision procedure* ends with a proof on every rule that has the property asked for, and is not required to end on a rule that lacks it (Section {S:undecidable}).

The observation behind Conjecture 2: the circuits of `component-basis.rle` were made by hand and use 16 to 24 of the 32 states of Hutton32b, whereas a synthesiser can consider every state and every transition of the rule. The figure is an estimate; step 1 of the programme (Section {S:programme}) measures it.

**Aim.** The project aims at serial logic: period 1, a bit a generation on every wire, which is the period of the circuits of the reference. Its synthesised circuits are to be faster than those made by hand. Under the pulse convention a wire carries no more than a bit a generation, so at period 1 faster means less latency (Section {S:cost}). And they are pipelined from the start, under the principle that no cell should sit idle (Section {S:pipelining}). Beyond the conjectures, the project sets out to build a whole flow of synthesis for this medium, with a proof for every stage, and to answer questions that the sources read for this paper leave open (Sections {S:flow} and {S:agenda}).

**Contributions.** The paper makes the conjectures precise and says what holds of each.

- *A setting* (Section {S:setting}): rules in netlist form, a region of cells as a finite-state machine, contracts and their composition (Proposition 1), implementations of a specification (Definition 1), their connection (Corollary 1), and a basis of tiles (Definition 2), of which a light-cone basis is the fastest kind.
- *Synthesis* (Section {S:synthesis}): a basis of period $`T`$ implements every specification at period $`T`$, period 1 included, with loops closed by look-ahead or by interleaving (Proposition 2), and what a set of bounded constraints means is decidable (Proposition 3). Turing-completeness is not the property that synthesis uses.
- *Correctness and optimality* (Section {S:proof}): correctness is an invariant of a circuit built of copies of the rule's netlist (Proposition 4); the proved descent of Conjecture 2 is defined (Definition 3), and it holds a proved object at every step and proves optimality when its source of candidates is complete; optimality is relative to a cost and a set of candidates, with three such sets and two bounds from below (Proposition 5).
- *Universality* (Section {S:universality}): in one dimension no procedure decides intrinsic universality, which is why Conjecture 3 asks for a semi-decision procedure; under a scheme, a certificate is a finite set of statements that a machine can check (Definition 5), and the search for one is such a procedure (Proposition 6).
- *A flow* (Section {S:flow}): the stages of the design automation of circuits adapted to this medium, each with a certificate. Two statements are new here and were not found in the sources read: in a monotone layout the timing does not depend on the placement (Proposition 7), and a circuit without state works with paths that are not balanced when its inputs are held (Proposition 8).
- *Seven aims* (Section {S:agenda}) that a review of the literature with 228 references did not find reached, each with the nearest work found, and a programme of work (Section {S:programme}).

**What the paper is not.** It reports no experiment and no implementation: of the programme the crate holds a solver. Its propositions are argued in outline and by hand. Section {S:limits} collects what this leaves open.

Section {S:related} places the work. Section {S:setting} gives the definitions. Sections {S:synthesis} to {S:universality} take the conjectures in turn, Section {S:flow} sets out the flow, Section {S:agenda} the aims, and Section {S:programme} the order of work. Section {S:discussion} collects what holds, what is open and what limits the paper.

## Background and Related Work {#related}

### Circuits in cellular automata {#nearest}

[[@MC25]] build, in the HOL4 proof assistant, a verified compiler that turns a configuration of the Game of Life into a tiling of logic gates, themselves patterns of Life, that simulates it. The gates are specified by symbolic simulation of the rule and composed with the delays of the signals taken into account. The circuit in that work is one fixed machine; Conjecture 1 asks for the same guarantee for a circuit that is given as input. [[@Car20]], from whose gates the compiler of [[MC25]] starts, compiles circuits drawn in a logic simulator to patterns of Life, without proofs: a program places the pattern of a gate for every gate of the drawing on a grid of tiles, with signals of period 60, and in the last part of the series it chooses the delays on the wires by solving a linear system [[Car22]]. The oldest relative of a basis that the search found is that of [[@Tha70]], known here by its review: organs for von Neumann's automaton made uniform in size and in delay, which simplifies their connection. Two Soviet papers, known here by their reviews, embed circuits in planar homogeneous structures: an algorithm for combinational circuits of elements with at most four inputs [[Chi71]], and a proof that any network with $`n`$ inputs and $`n`$ outputs fits a planar strip of NOR elements of width $`n+2`$ [[BKC73]]. The reviews name no rule and no delays. A search of the literature found no flow that adds to this the optimisation of the logic, a library of cells of different latencies, the least latency as the aim, or a proof. What it found, and how it searched, is in [research/literature.md](research/literature.md).

### The nearest technologies {#technologies}

A circuit on a field-programmable gate array has a clock that is brought to its flip-flops, and its timing is a set of inequalities with margins. A circuit on a light-cone basis has no clock to distribute and no margin to keep: its timing is the equation ({E:timing}) on every edge. Four technologies are nearer to it.

- *Wave pipelining* is pipelining inside logic, without latches or registers between the stages [[BCKL98]]. A circuit of period 1 is like it in that no register is inserted and the delays of paths have to agree, here exactly. It is unlike it in that every cell is itself a register.
- *Superconducting logic.* In dc-biased single-flux-quantum circuits path balancing is required for correct operation, and technology mapping is done so that balancing costs little [[PP19]]. The cells of another family take their data in timing windows and have limits of fan-out, so that path balancing and fan-out are constraints of logic optimisation [[TLRD21]]. Both are constraints of this medium: path balancing, whose price is the padding of Section {S:pipelining}, and fan-out by a tile.
- *Registers in the routing.* One family of gate arrays has flip-flops throughout its routing. They simplify retiming, which affects all stages of clustering, placement and routing, and more performance still comes from changing the design itself [[LCC16]]. Here every cell of routing is such a flip-flop, and none can be bypassed.
- *Field-coupled nanocomputing*, quantum-dot cellular automata among it, is the nearest: cells in clocked zones on a grid, each zone holding its signal. Placement and routing are harder there than in CMOS because of synchronisation: paths have to balance, and paths that part and meet again have to agree [[FFN21]]. It has an exact method of placement and routing, for some tens of gates [[WWG18]], and one that decides the logic with them, for a few [[WHW21]]. Its open framework, `fiction`, lays circuits out mostly under one clocking scheme, in which information flows in two directions of the grid only; Section {S:lag} takes this discipline over. The framework checks a layout against a netlist together with its throughput, and these checks do not accept a layout with a loop [[FIC]]. Its clock is a scheme of zones given from outside, where here the only clock is the generation, and its cells are devices, where here they are states of a rule.

Three things together distinguish this medium from these four, as far as the sources read show. There is no fabric: the plane is free, and the library of cells is not given by a maker but has to be found (Section {S:search}), as it has begun to be for one of the four (Section {S:agenda}). The delay of a wire is geometry: the number of its cells, to be met exactly and not within a margin. And a finished pattern can be proved against the medium itself, which is a netlist of a few hundred gates and not a device with tolerances.

### The search of the literature {#litsearch}

What is said of prior work in this paper rests on a search that is recorded, with its queries, its screening and its limits, in [research/literature.md](research/literature.md): a review of 228 references on the seven aims of Section {S:agenda}. It was a search by one screener, through open bibliographic databases and, for two bodies of older work, through reviews in zbMATH that the author of the crate fetched by hand. Most sources were read in the abstract alone, and the databases of the publishers of design automation were not searched directly. A statement here that something was not found is a statement about that search. The list of references marks how each source was read.

## Setting {#setting}

### Rules and their netlist form {#rules}

A *rule* is a triple $`R=(Q,N,f)`$.

- $`Q=\{0,\,\text{…},\,n-1\}`$ is the set of *states*. State 0 is the *ground*.
- $`N=(\nu_0,\,\text{…},\,\nu_{k-1})`$ is the *neighbourhood*, with $`\nu_0=(0,0)`$, $`\nu_i\in\{-1,0,1\}^2`$ and $`N=-N`$. The von Neumann neighbourhood has $`k=5`$, the Moore neighbourhood $`k=9`$.
- $`f:Q^k\to Q`$ is the *local function*, with $`f(0,\,\text{…},\,0)=0`$.

A *configuration* is a map $`c:ℤ^2\to Q`$. The rule sends it to the configuration

```math
F(c)(z)=f\bigl(c(z+\nu_0),\,\text{…},\,c(z+\nu_{k-1})\bigr),\qquad z\in ℤ^2 . \qquad ({E:rule})
```

One application of $`F`$ is a *generation*. Two distinct cells are *beside* each other if their difference lies in $`N`$. The *distance* $`\mathrm{dist}(z,z')`$ of two cells is the least number of steps in $`N`$ that lead from one to the other, and infinite if none do: the Manhattan distance for the von Neumann neighbourhood, the Chebyshev distance for the Moore neighbourhood.

Let $`B=\lceil\log_2 n\rceil`$, and let a state be written as a word of $`B`$ bits. A *netlist* of $`R`$ is a Boolean network $`\Phi_R`$ with $`kB`$ inputs and $`B`$ outputs that computes $`f`$ on these words. For a rule that is given as a Golly rule table, the program [`ruletable2netlist`](../ruletable2netlist) of this repository builds such a network from the transitions of the table and makes it smaller by a proved descent (Definition 3, Section {S:correctness}): a smaller network is kept only if it is proved to compute $`f`$ on every neighbourhood. For Hutton32b ($`n=32`$, $`B=5`$, von Neumann neighbourhood) the network kept in [`research/bitslice/compiled`](../research/bitslice/compiled/Hutton32b.netlist) has 353 gates and is checked on all $`32^5=33\,554\,432`$ neighbourhoods.

### A region is a finite-state machine {#region}

Let $`D\subset ℤ^2`$ be finite. Its *outer boundary* is $`\partial^{+}D=(D+N)\setminus D`$, and its *inner boundary* is $`\partial^{-}D=\{z\in D:\ z+N\nsubseteq D\}`$.

**Lemma 1 (locality).** The states of $`D`$ in generation $`t+1`$ are a function of the states of $`D\cup\partial^{+}D`$ in generation $`t`$. The states of the cells outside $`D`$ in generation $`t+1`$ depend on $`D`$ only through $`\partial^{-}D`$ in generation $`t`$.

A *pattern* on $`D`$ is a map $`p\in Q^D`$. By Lemma 1 it defines a deterministic finite-state machine $`ℳ(D,p)`$: its states are $`Q^D`$, its initial state is $`p`$, its input in a generation is what the rest of the plane shows on $`\partial^{+}D`$, and its output is its state on $`\partial^{-}D`$. In netlist form $`ℳ(D,p)`$ is a synchronous circuit of $`B\lvert D\rvert`$ flip-flops whose next-state logic is $`\lvert D\rvert`$ copies of $`\Phi_R`$. This is the way in which the netlist form of a rule turns a question about a pattern into a question about a circuit.

### Contracts and their composition {#contracts}

An *environment* of $`D`$ is a sequence $`e=(e_0,e_1,\text{…})`$ with $`e_t\in Q^{\partial^{+}D}`$. The *run* of $`(D,p)`$ against $`e`$ is the sequence of states of $`ℳ(D,p)`$ under the inputs $`e`$, and $`g_t`$ denotes its state on $`\partial^{-}D`$ in generation $`t`$. By Lemma 1, $`g_t`$ is a function of $`p`$ and of $`e_0,\,\text{…},\,e_{t-1}`$.

A *contract* for $`D`$ is a pair $`(A,G)`$.

- The *assumption* $`A`$ is a non-empty set of finite sequences over $`Q^{\partial^{+}D}`$, closed under prefixes: what the environment may show.
- The *guarantee* $`G`$ is a set of pairs $`(e_0\,\text{…}\,e_{t-1},\ g_0\,\text{…}\,g_t)`$, closed under prefixes: what the region shows in answer.

$`(D,p)`$ *satisfies* $`(A,G)`$ if, for every $`t`$ and every $`e_0\,\text{…}\,e_{t-1}\in A`$, the pair formed with its run lies in $`G`$. Both parts of a contract are safety properties: a violation shows in some generation.

**Proposition 1 (composition).** Let $`(D_i,p_i)`$ satisfy $`(A_i,G_i)`$ for every $`i`$ of a family, the regions $`D_i`$ being pairwise disjoint, and let $`D`$ and $`p`$ be their unions. In a run of $`(D,p)`$ the environment of a component $`i`$ consists of the environment of $`D`$ on $`\partial^{+}D_i\setminus D`$ and of the inner boundaries of the other components on $`\partial^{+}D_i\cap D`$. Let $`A`$ be an assumption for $`D`$, and suppose that for every $`t`$: if the environment of $`D`$ has stayed in $`A`$ through generation $`t-1`$ and every component has kept its guarantee through generation $`t-1`$, then the environment of every component has stayed in its assumption through generation $`t-1`$. Then, against every environment in $`A`$, every component keeps its guarantee in every generation.

*Proof.* By induction on $`t`$. In generation 0 the inner boundary of a component is given by $`p_i`$, and $`(D_i,p_i)`$ satisfies its contract against the empty sequence. If all guarantees hold through generation $`t-1`$, the hypothesis places the environment of every component in its assumption through generation $`t-1`$, and satisfaction gives its guarantee through generation $`t`$. The step is sound because, by Lemma 1, the inner boundary of a component in generation $`t`$ does not depend on what the other components show in generation $`t`$.&nbsp;∎

Proposition 1 is what makes a pattern assembled from checked components correct by construction. Corollary 1 gives the form in which it is used.

### Signals, specifications, implementations {#signals}

A *signal convention* is a *period* $`T\ge 1`$ with two distinct words $`w_0,w_1\in Q^T`$. A cell *carries* the bit stream $`b=(b_0,b_1,\text{…})`$ with *phase* $`\varphi\ge 0`$ if, for every $`j\ge 0`$, its states in the generations $`\varphi+jT,\,\text{…},\,\varphi+jT+T-1`$, which form *slot* $`j`$, spell $`w_{b_j}`$, and if the generations before $`\varphi`$, cut into slots backwards from it, spell $`w_0`$ or $`w_1`$ as well, the part of a slot at the very start spelling the end of one of them. Which of the two is left open: before its phase a cell shows what was in flight when the pattern started (Section {S:frombasis}), and a contract fixes no value for it. A cell that carries a stream with phase $`\varphi`$ therefore carries one with every phase that is earlier by whole periods: the stream that begins with the slots before. Under the *pulse convention*, which the circuits of the von Neumann family of rules use, $`w_0=(q,\,\text{…},\,q)`$ and $`w_1=(q^{\ast},q,\,\text{…},\,q)`$ for a quiescent state $`q`$ and its excited form $`q^{\ast}`$: a 1 is one pulse, in the first generation of its slot. At period 1 a wire carries a bit a generation; logic of this period is called *serial* here.

A *port* is a cell with a convention, a phase and a set of *allowed* states, which is not empty: the states that a cell reading the port may show without acting back on it. An *input port* of a region $`D`$ is a port in $`\partial^{+}D`$. An *output port* of $`D`$ is a port in $`\partial^{-}D`$ together with one cell of $`\partial^{+}D`$ beside it, its *reader*. The input ports of $`D`$ and the readers of its output ports are its *open cells*, the cells of $`\partial^{+}D`$ that need not stay at the ground. They are required to be pairwise distinct: no cell is an input port twice, a reader twice, or both.

A *specification* is a deterministic Mealy machine $`M`$ with finitely many states, $`m`$ input bits and $`r`$ output bits; $`⟦M⟧`$ denotes the function it computes from streams of inputs to streams of outputs. This is the meaning given here to "an IP description in a high-level HDL", an IP being a reusable circuit block: the description is synthesizable, synchronous and has one clock, and $`M`$ is the machine obtained by elaborating it to gates and flip-flops with initial values.

**Definition 1 (implementation).** A pattern $`(D,p)`$ with $`m`$ input ports and $`r`$ output ports, all of period $`T`$, *implements* $`M`$ if it satisfies the following contract.

- *Assumption.* The input ports carry some bit streams $`x`$. Every reader shows states that its port allows. Every other cell of $`\partial^{+}D`$ stays at the ground.
- *Guarantee.* (i) *Function*: the output ports carry $`⟦M⟧(x)`$. (ii) *Containment*: in every generation the rule gives the ground for every cell of $`\partial^{+}D`$ that is not open, the cells outside $`D\cup\partial^{+}D`$ being taken at the ground. (iii) *Reading*: the cells of $`D`$ beside an input port show only states that the port allows.

If the input ports share a phase $`\varphi`$ and the output ports a phase $`\psi`$, the *latency* of the implementation is $`L=\psi-\varphi`$. What an input port shows before its phase is under no contract, so a pattern for a machine with memory has to be indifferent to it. With a phase below $`T`$ there is nothing to be indifferent to: less than a slot comes before, and under the pulse convention both words end alike.

Containment is what lets the assumption "stays at the ground" hold in a plane that is otherwise empty. With reading, it lets implementations be joined at their ports.

**Corollary 1 (connection).** Let implementations be placed with pairwise disjoint regions. Call a port a *connection* if, with the same convention and allowed states, it is an output port of one of them and an input port of another, in whose region its reader lies, and the second reads it with the phase of the first or with one that is earlier by whole periods. Call the region of a component together with its open cells its *extent*. Suppose that

- (a) two cells of different regions are beside each other only as the port and the reader of a connection, and an input port or a reader that lies in a region is that of a connection;
- (b) an open cell outside the regions is beside no region but that of its own component;
- (c) for every other cell outside the regions that is beside a region, the cells of its neighbourhood that lie in a region or are open all lie in the extent of one component, whose region it is beside.

Then, against every environment that the assumption of Definition 1 allows the union, whose ports are the ports that are not connections, every component keeps its guarantee. The union satisfies clauses (ii) and (iii) for these ports. What it computes follows from the function clauses of its components and, where a connection is read earlier than it is written, from what that port shows before its phase.

*Proof.* It is enough to show the hypothesis of Proposition 1. Let the environment of the union have stayed in its assumption, and all guarantees have held, through generation $`t-1`$. A cell of $`\partial^{+}D_i`$ that lies in another region is by (a) an open cell of the component $`i`$: an input port, which carries a stream, read from its own phase or from an earlier one, by the function clause of the component it lies in, or a reader, which shows allowed states by the reading clause of that component. A cell of $`\partial^{+}D_i`$ outside the regions is an open cell of $`i`$, for which the assumption of the union speaks, or by (b) no open cell at all, and that assumption then puts it at the ground. Together this is the assumption of $`i`$. For clause (ii), the neighbourhood of a cell as in (c) holds only cells at the ground outside the extent of its component, so the containment clause of that component gives the ground for it. Clause (iii) holds because, by (b), the cells of the union beside one of its input ports are cells of the component whose input port it is.&nbsp;∎

### A basis {#basis}

**Definition 2 (basis).** A *basis of period* $`T`$ of a rule is a finite set of patterns, its *tiles*, with a pulse convention of that period and one set of allowed states for all their ports, such that the following have implementations whose patterns are made of translates of tiles. Each is asked for every phase below $`T`$ of its inputs, or of its output if it has none, with latencies that do not depend on the phase. The input ports of a gate share a phase, and so do the output ports of a fan-out.

- (B1) *wires*: the identity on one bit, laid along any path of cells whose bends are far enough apart. By lengthening its path, a wire between two given ports takes every latency from a bound $`d_0`$ on, which depends on the path;
- (B2) the *fan-out* of a wire, and the *crossing* of two wires, for every pair of their phases, each of the two with a latency of its own;
- (B3) *gates* for a set of Boolean functions that is functionally complete together with the constant 1, for instance AND and XOR;
- (B4) a *source*, which emits a pulse in every slot, and a *one-shot*, which emits a single pulse, in a slot that can be chosen.

A basis of period 1 whose straight wires have a latency equal to the distance between their ports is a *light-cone basis*. By Lemma 1 no signal of the rule moves faster than a cell a generation, and no port carries more than a bit a generation. The signals of such a basis run along the edge of the light cone, and they fill it.

A basis is *verified* if a machine has checked the proofs of these implementations. Section {S:certificates} gives such proofs a finite form.

Wires, fan-outs, crossings and gates compute slot by slot. By the remark of Section {S:signals} an implementation of one of them for a phase below $`T`$ is therefore one for every phase that is later by whole periods, with the same latency, and what it shows before such a phase is its function of what it read.

Three remarks on the list. At period 1 every cell of a wire holds a bit: the wires are the flip-flops of serial logic, a wire of latency $`d`$ being $`d`$ of them. A pattern that is at rest, its output ports in the state $`q`$, while no pulse arrives maps streams of zeros to streams of zeros, so negation needs a source: (B4), or the one inside an inverting cell, which in Hutton32b sends a pulse in every generation in which it receives none. Such a cell sends before any data has reached it, which is why a port is left open before its phase; the reference records the effect, its half adder sending three ones that no input asked for when it is loaded with empty wires. In a rule on the von Neumann neighbourhood whose pulses advance one cell a generation, all wires between two given cells have delays of one parity, and (B1) then asks for an element that shifts the parity.

## Synthesis {#synthesis}

Conjecture 1 asks for a pattern that implements a given description. This section says which property of a rule that needs, what it gives, and what is left to an algorithm.

### The hypothesis {#hypothesis}

Turing-completeness is not the property that synthesis uses, for three reasons.

- A specification is a finite machine. Implementing it needs no store without bound, and such a store is what separates Turing universality from the ability to compute with gates. [[@GSW15]] draw this line for the rule they study: its gates are shown, and the memory that universality in the Turing sense requires is left to later work.
- For cellular automata Turing universality lacks a formal definition that is precise and general [[Oll09]]. Whichever definition is taken, it asserts that computations can be encoded in configurations, and it says nothing of ports, of a period or of a latency.
- The property that is used is known as Boolean circuit universality [[Oll09]] or logic universality [[GSW15]]: wires, gates, fan-out, crossing and clocks can be embedded in the rule. Definition 2 states it as the existence of a basis.

### Synthesis from a basis {#frombasis}

A *netlist* of a specification is a directed graph whose nodes are gates, fan-outs, sources, one-shots and the ports of the specification, and whose edges $`e=(u\to v)`$ carry $`r_e\ge 0`$ flip-flops with initial values, the edges with $`r_e=0`$ forming no cycle. The initial values, taken together, are its initial state. A *past* of length $`k`$ of a state of a machine is a state together with $`k`$ inputs that lead from it to the given one; in a past of a netlist a source counts as the constant 1 and a one-shot as an input at 0. A state has a past of every length exactly if it can be reached from a state on a cycle of the machine. A specification whose initial state $`s_0`$ has none is replaced by one that has. It is given a further input bit, under which it acts in that slot as if it were in $`s_0`$, and it starts in a state on a cycle. A one-shot feeds the bit, with its pulse in slot 0. For $`c\ge 1`$ the *$`c`$-fold interleaving* of a machine runs $`c`$ copies of it in turn, each from the initial state: copy $`i`$, for $`0\le i\lt c`$, on the slots $`i,\,i+c,\,i+2c`$ and so on.

**Proposition 2 (synthesis at the period of a basis).** Let a rule have a basis of period $`T`$.

- (a) *Layout.* A netlist over the gates of the basis whose initial state has a past of every length has an implementation of period $`T`$, made of translates of the tiles in states that they pass through, if it can be laid out with $`T\,r(C)\ge\lambda(C)`$ on every cycle $`C`$. Here $`r(C)`$ is the number of flip-flops on $`C`$, and $`\lambda(C)`$ the sum of the latencies of its nodes and of the bounds $`d_0`$ of its wires. A netlist without a cycle can always be laid out so.
- (b) *Look-ahead.* Every specification whose initial state has a past of every length has a netlist to which (a) applies, and so an implementation of period $`T`$.
- (c) *Interleaving.* For every netlist whose initial state has a past of every length there is a $`c`$ such that (a) applies to the netlist with $`c`$ flip-flops in place of every one, each with its initial value, and with every one-shot pulsing in $`c`$ slots running where it pulsed in one. This is a netlist of the $`c`$-fold interleaving of its machine.

*Proof (outline).* (a) A node $`v`$ has a latency $`g_v`$, which is 0 for a port, a source and a one-shot; write $`g_e`$ for the latency of the node that the edge $`e`$ enters. Give every node a *potential* $`a_v`$, the phase of its outputs, so that $`a_v-g_v`$ is the phase of its inputs. Slot $`j`$ of $`u`$ has to reach $`v`$ as its slot $`j+r_e`$, and it does so exactly if the wire of $`e`$ has the delay

```math
d_e = a_v-a_u-g_e+r_e\,T . \qquad ({E:timing})
```

Place the components and give every edge a path, with the crossings of (B2) where paths meet; the latency of a crossing counts as delay of the wire, and every path has its bound $`d_0`$. A wire of the delay $`d_e`$ exists if $`d_e\ge d_0`$, that is, if $`a_v-a_u\ge g_e+d_0-r_e\,T`$. Constraints on differences have a solution exactly if their right sides add up to at most 0 around every cycle, which is the condition of (a). The solution can be taken with $`a_v\ge g_v`$ everywhere, one potential at the output ports, and the potential 0 at the input ports, so that nothing that the environment shows comes before slot 0. A one-shot of potential $`a`$ has its pulse in generation $`a`$. The node that an edge with flip-flops enters reads its port $`r_e`$ slots earlier than the wire writes it, and by Corollary 1 every tile keeps its guarantee. What such a node reads in its first $`r_e`$ slots is what was in flight at the start. So take a past of the initial state that reaches back as far as the largest potential, and start every tile in the state in which this past, shown at its ports, leaves it. By the remark after Definition 2 the tile is still an implementation for its phase, and what it shows before that phase is its function of the past. The first slots of every edge then hold its initial values; what a wire with flip-flops holds from further back is in the flip-flops of the state that the past begins with.

(b) Let $`n`$ be the number of states and $`f_x`$ the map that the input $`x`$ applies to them, and fix $`K\ge 1`$. A netlist without a cycle computes from the inputs the map $`h_j=f_{x_{j-1}}\circ\text{…}\circ f_{x_{j-K}}`$, as a table of $`n`$ states: the maps of single inputs are composed two by two, the older of the two delayed by flip-flops, in about $`\log_2 K`$ levels. A further part, with no cycle of its own, applies it to the state of $`K`$ slots before, $`s_j=h_j(s_{j-K})`$, which reaches it over edges with $`K`$ flip-flops, and the outputs are computed from $`s_j`$ and $`x_j`$. Every cycle leads through this part and carries $`K`$ flip-flops for each time that it does. Lay out this part first, with the wires that lead back into it and with room for the wires that bring $`h_j`$, whose number does not depend on $`K`$. This fixes $`\lambda(C)`$ for every cycle, and $`K`$ is then chosen as large as (a) asks. The flip-flops start with the values of a past of the initial state.

(c) With $`c`$ flip-flops in place of every one, what a node shows in slot $`j`$ depends on the inputs of the slots $`j,\,j-c,\,j-2c`$ and so on alone, and on these as in the netlist: this is the interleaving. A one-shot whose pulse was in slot $`s`$ now pulses in the slots $`cs,\,\text{…},\,cs+c-1`$, once for each copy; it is made of a one-shot, fan-outs, gates and edges with up to $`c-1`$ flip-flops at 0, and lies on no cycle. A past of the initial state is made of pasts of the old one, one for each copy. Fix a layout. Every cycle holds a flip-flop, so $`r(C)\ge 1`$ becomes $`c\,r(C)`$, and $`c`$ is chosen as large as the cycles ask: at period 1 the least $`c`$ is the largest of the ratios $`\lambda(C)/r(C)`$, rounded up.&nbsp;∎

The outline leaves out the routing: that the paths can be laid so that the conditions of Corollary 1 hold between them and at the components where they end, and lengthened wherever the equation asks for more delay than a path has.

Summed over the edges of a cycle $`C`$ of the netlist, the equation gives

```math
\sum_{e\in C}\bigl(d_e+g_e\bigr) = T\sum_{e\in C}r_e , \qquad ({E:cyclesum})
```

so the delay around a loop is the period times the number of flip-flops on it: at period 1 a loop takes as many generations as it has flip-flops. By Lemma 1 the delay of a wire is at least the distance $`\ell_e`$ of its ends, and therefore

```math
T \ge \max_{C}\ \frac{\sum_{e\in C}\bigl(\ell_e+g_e\bigr)}{\sum_{e\in C}r_e} : \qquad ({E:bound})
```

the period is bounded below by the maximum cycle ratio of the layout. This is the *iteration bound*, the lower bound on the period of an iteration that the loops of a program set [[PM91]], with the distance of a wire counted as time. A netlist without a cycle sets no such bound.

A netlist whose loops have fewer flip-flops than they take generations may be helped by a shorter layout or by faster tiles. Where it is not, four ways are left. A longer period is one, where the rule has a basis for it; it lowers the throughput and is not the aim here. *Unrolling* is the second, for a loop that is gone through a bounded number of times: the serial adder of the reference adds words of 8 bits with a chain of eight half adders and no loop. *Interleaving*, part (c), adds no logic but that of the one-shots: the loop that sets $`c`$ stays as long as it is, up to rounding, the others are lengthened, and all are filled with $`c`$ computations in place of one. It serves a design that has $`c`$ streams to offer. In circuit design it is the $`c`$-slow circuit of [[@LS91]], which has $`c`$ registers in place of every one and behaves as $`c`$ independent copies that take turns. For circuits of unit delay they prove that a circuit can be retimed to a period of at most $`c`$ exactly when its $`c`$-slow circuit can be retimed to hold a register on every edge; part (c) is the counterpart of that theorem for a layout, in which every cell of wire is such a register. [[@WMPW03]] describe C-slow retiming as a way to raise the throughput of designs with feedback loops by pipelining them finely: every stream becomes slower, and the total rises. In a cellular medium it was seen in 2001: for quantum-dot cellular automata, in which every clock zone holds its signal, [[@NK01]] design by hand a feedback path that carries four computations in turn. *Look-ahead*, part (b), is the general one for a single stream. It keeps the period and pays with cells: its tables have $`n\lceil\log_2 n\rceil`$ bits for $`n`$ states. For the carry of a serial adder, a machine of two states, the maps $`f_x`$ are the *generate*, *propagate* and *kill* of a carry look-ahead adder. Methods of this kind are known for finite-state machines: those of [[@LM91]] raise the throughput beyond the bound that the loops set, at the expense of latency, and are efficient for a moderate number of states. What lies on a loop can also be made less: by Shannon decomposition (Section {S:loops}).

Timing is thus a system of difference constraints on the potentials, and a layout is a retiming [[LS91]] of the netlist with $`T`$ registers in place of every flip-flop: registers are added at some points of a circuit and removed from others in a way that keeps its function, here up to the latency. Every generation of delay is a register. An edge holds as many of them as its wire and the node it enters take generations, and what is unknown is the lengths of the wires. The serial adder of the reference holds a solution found by hand: the wires that lead from its upper row of half adders back to its lower row have delays of 47 and 46 generations.

### Pipelining {#pipelining}

A circuit is pipelined when registers cut its logic into stages, so that a new input enters before the last one has left. In serial logic this is given: every cell is a register and every stage is one generation long, whatever the depth of the circuit. It is pipelining in its extreme form, and it shares with wave pipelining (Section {S:technologies}) that the delays of paths have to agree. What is left to design is how full the pipeline is. The principle of this project is that no cell should sit idle. Three kinds of idleness are told apart, each with its measure.

- *Idle slots.* A slot of a port is idle if it carries no bit of a word: a gap between two words, a guard bit, a slot in which the circuit is still busy with the last word. The measure is the *duty* of the port, the number of bits of words that it carries divided by the number of generations. The reference tests its serial adder with a word of 8 bits every 12 generations, and records that in frames of 11 the carry out of one word runs into the start bit of the next. A period longer than 1 divides the duty of every port: under the pulse convention all generations of a period but one are rest.
- *Idle loops.* A loop whose tiles and wires need $`\lambda`$ generations, and for which the netlist has $`r\lt\lambda`$ flip-flops, closes only at a longer period, and then holds a bit in $`r`$ of every $`\lambda`$ generations at best. The measure is this share. Interleaving brings it to 1: the loop that sets $`c`$ holds a bit of some copy in every generation of its delay, up to rounding. The other loops are lengthened, which is padding.
- *Idle cells.* A cell of the frame that stays at the ground does nothing, and a wire cell beyond the distance between the ends of its wire only delays its bit. The measures are the *fill* of a frame, the share of its cells that are off the ground, and the *padding* of a wire, $`d_e-\ell_e`$, which by Lemma 1 is at least 0 and which a straight wire of a light-cone basis does not have. The word slack is avoided: in timing analysis it means the margin of a path against the time that is required of it. Padding on an edge with flip-flops may be the store that the netlist asks for. Fill is raised by a smaller frame and not by more cells: a detour fills cells too, and is padding.

For a placement and paths that are given, the potentials of least total padding solve a linear program: the padding is linear in the potentials, and the constraints are those on their differences, the conditions at the ports included. It has a solution in integers, and it has the form of retiming for the least number of registers, which [[@LS91]] show to be solvable in polynomial time, the pipelining of combinational circuits at the least cost in registers being a case of it. Placement and potentials together are no linear program, and they are the problem of Sections {S:mapping} to {S:layout}. For layouts whose wires all run with one diagonal of the grid the two come apart again (Proposition 7, Section {S:lag}).

Duty 1, full loops and no padding is the ideal, and it cannot always be had. Two paths that part and meet again have to agree in the sum of $`d_e+g_e-r_e\,T`$ over their edges. Where one of them is a bare wire and the other leads through a gate, the wire has to make up for the latency of the gate in every placement, up to the size of the tiles: the way round is no shorter than the straight one. The principle is therefore a cost to be driven down, and three rules that hold from the first version of the crate. A contract records the framing of its words and their duty beside phase and latency. A layout is priced by padding and fill beside latency. And a loop with too few flip-flops is closed by a shorter layout, faster tiles, unrolling, interleaving, look-ahead or Shannon decomposition, never by a longer period.

### Constraints {#constraints}

**Proposition 3 (bounded constraints).** Fix a rule, a specification $`M`$, a finite region $`D_{\max}`$, the cells of the ports, and bounds on the period and on the phases. Whether some pattern inside $`D_{\max}`$ implements $`M`$ within these bounds is decidable. If some pattern does, the least value of any computable cost over these patterns can be computed.

*Proof.* There are finitely many candidates: a region inside $`D_{\max}`$, a pattern on it, and for the ports a convention, phases and allowed states within the bounds. For each of them Definition 1 is a safety property of a finite-state system, composed of $`ℳ(D,p)`$, of a generator of all input streams, of $`M`$ and of a comparator. It is decided by exploring the reachable states.&nbsp;∎

The proposition is not a method: a region $`D`$ carries $`\lvert Q\rvert^{\lvert D\rvert}`$ patterns. It fixes what a set of constraints means. A request that cannot be met has a proof that it cannot be met, which is more than a search that gives up.

### Scope {#scope}

- *Language.* "Any high-level HDL" is read as any language whose synthesizable synchronous part elaborates to gates and flip-flops. The input of the crate is such a netlist. A front end is a separate tool; for the models of the reference it is the Spade compiler, through Verilog. Several clocks, asynchronous resets, latches and tri-state buses are outside Definition 1 unless they are first lowered to a machine with one clock.
- *What remains open.* Proposition 2 is an argument of existence. For Hutton32b its hypothesis is what is missing: a verified light-cone basis (Section {S:hutton}). Part (b) pays for the period with cells and with latency. What is to be shown is an algorithm whose layouts have less latency than the circuits made by hand: placement, routing with exact delays, and the choice between unrolling, interleaving, look-ahead, Shannon decomposition and loops short enough to need none of them.

## Correctness and Optimality {#proof}

Conjecture 2 asks that a synthesised pattern be optimised and that its correctness and its optimality be proved, and it names the means: a proved descent.

### Correctness {#correctness}

**Proposition 4 (correctness as an invariant).** Let $`\Pi`$ be the synchronous circuit made of $`ℳ(D,p)`$ in netlist form, of free inputs for the bits that the input ports show, before their phases as well, and for the choice of every reader among its allowed states, of a counter that tells the slots, of a netlist of $`M`$ that starts at the phase of the inputs, of the delay lines that align the outputs of the two, and of a comparator that raises an error bit when a clause of Definition 1 is violated. Then $`(D,p)`$ implements $`M`$ if and only if the error bit can never be raised.

Three consequences.

- *Decidability and the form of a proof.* The question is decided by any method for the safety of sequential circuits. A proof is an inductive invariant: a predicate on the flip-flops of $`\Pi`$ that holds at the start, is preserved by a generation and excludes the error. Each of the three is the unsatisfiability of a propositional formula, and its refutation can be recorded and checked again by an independent program.
- *The part of the netlist form.* It sets the size of these formulas. One generation of the region is $`\lvert D\rvert`$ copies of $`\Phi_R`$, 353 gates a cell for Hutton32b, where the expanded table has $`32^5`$ rows a cell.
- *Two cases without a search for an invariant.* At period 1, say that a pattern has *memory* $`k`$ if, from generation $`k`$ on, its state is a function of what its inputs and its readers showed in the last $`k`$ generations. Wires and gates are of this kind: a signal passes through them and is gone. Such a pattern, with a latency of at most $`k`$, is checked by evaluation, on everything that its inputs and readers may show in $`k+1`$ generations: that the state after them is the one to which the last $`k`$ of them lead alone, and that the clauses of Definition 1 hold in each of these generations. At a longer period the state may depend on the place of the generation in its slot as well, and the stretch to evaluate grows by a period. A pattern assembled from checked ones is correct by Corollary 1; what remains to be checked is the placing, conditions (a) to (c), the timing equation ({E:timing}), and the start.

The proved descent that Conjecture 2 names is the process that made the netlist of the rule (Section {S:rules}). It is defined here for any kind of object.

**Definition 3 (proved descent).** Let $`Y`$ be a set of *objects* with a *cost* $`\kappa:Y\to ℕ`$, let $`I`$ be a set of *inputs*, and let a *specification* say of every object and every input whether the object is *right on* the input. An object is *right* if it is right on every input. A *proved descent* is a sequence of pairs $`(y_i,X_i)`$, $`i=0,1,\text{…}`$, each of a right object $`y_i`$ and a finite set $`X_i\subseteq I`$, the *sample*. A step takes a *candidate*, an object $`y'`$ with $`\kappa(y')\lt\kappa(y_i)`$ that is right on every input of $`X_i`$, decides whether $`y'`$ is right, and sets

```math
(y_{i+1},\,X_{i+1})=\begin{cases}
(y',\ X_i) & \text{if } y' \text{ is right,}\cr
(y_i,\ X_i\cup\{x\}) & \text{if } y' \text{ is not right on the input } x .
\end{cases}
```

The descent ends when no candidate is offered. How a candidate is found is left open.

A step is the loop driven by counterexamples that Section {S:optimality} takes from [[@SL06]]: a proposal that is right on a sample, a check on all inputs, a counterexample that joins the sample. The definition adds a cost that falls and an object that is right throughout. Three things follow from it.

- *What is held is proved.* Every $`y_i`$ is right by a decision over all inputs. The sample steers the search and proves nothing: a candidate that is right on the sample and wrong elsewhere costs a step and is not kept. Stopped after any step, the descent holds a right object.
- *It ends.* The cost falls with every candidate that is kept, so at most $`\kappa(y_0)`$ are kept. A candidate that is refused is not right on the samples that follow, so it is not a candidate again, and each refusal adds an input that the sample did not hold. No more candidates are refused than there are inputs, or objects, and where one of the two numbers is finite the descent ends.
- *The end is as good as the source of candidates.* At the end no candidate is offered. What this says of the objects that were never offered is the subject of Section {S:optimality}.

*The netlist of a rule.* The network of Section {S:rules} is the end of a proved descent that `ruletable2netlist` ran. The objects are the networks of two-input AND and XOR nodes with complemented edges that have the $`kB`$ bits of a neighbourhood as inputs and $`B`$ outputs. The cost is the number of nodes, the inputs are the $`n^k`$ neighbourhoods, and a network is right on a neighbourhood if its outputs there are the bits of the value of $`f`$. The first network is built from the transitions of the table and decided like a candidate. The first sample holds 4096 neighbourhoods drawn at random and, for every transition, up to six that it matches, each a second time with one cell drawn again; for a rule of at most $`2^{12}`$ neighbourhoods it holds them all. A candidate comes from the present network by replacements of single nodes. A node $`t`$ gives way to a constant, to another node or its complement, or to a new expression over two or three nodes that do not depend on $`t`$, provided that the replacement agrees with $`t`$ on every neighbourhood of the sample on which the value of $`t`$ reaches an output, and that the network gets smaller. No output changes on the sample, so the candidate is right there. One candidate holds up to 64 replacements: one at first, twice as many after every candidate that is kept, and one again after a refusal. Whether it is right is decided by evaluation on all $`n^k`$ neighbourhoods, which the program does where $`n^k\le 2^{25}`$; Hutton32b has $`32^5=2^{25}`$. A candidate that is refused is undone as a whole, and up to 16 of the neighbourhoods on which it failed join the sample. In three things the program goes beyond the definition. Between descents it changes the network at equal or greater cost, by replacements of equal size, by pairing the inputs of its trees of AND and of XOR nodes anew, and by deriving the same function again from a cover by cuts, so that other candidates arise; each change is decided like a candidate, and the program returns the cheapest network that it proved. In a last phase the cost is the number of nodes and inverters, and the network returned is written with AND, OR, XOR and NOT gates, which is what the 353 gates of Hutton32b count. And for a rule of more than $`2^{25}`$ neighbourhoods the decision is a comparison of reduced ordered binary decision diagrams of the network and of the table; where these outgrow their store, the program is no proved descent, and its [description](../ruletable2netlist/README.md) says what it does then.

*Patterns.* For Conjecture 2 the objects are the patterns on a region with given ports, the cost is one of those of Section {S:cost}, and the specification is Definition 1 for a machine $`M`$. An input is a finite run of the environment: what the input ports and the readers show, generation by generation. A pattern is right on a run if the error bit of $`\Pi`$ is not raised during it, so by Proposition 4 it is right if and only if it implements $`M`$. The netlist form of the rule enters twice. A candidate is right on the sample if a formula over copies of $`\Phi_R`$ holds, one copy for every cell of the region and every generation of every run of the sample, so a solver can propose candidates and an evaluation can test those of any other search. And the decision is that of Proposition 4: an inductive invariant if the candidate is right, and otherwise a run that raises the error bit, which joins the sample. One thing differs from the netlist of a rule. The neighbourhoods are a finite set that is enumerated, and the runs are not. Except for patterns of finite memory, for which the runs of $`k+1`$ generations decide, the decision is an induction over the generations, not an enumeration.

### Cost {#cost}

A *cost* is a function of an implementation. The natural ones are the number of cells $`\lvert D\rvert`$ or the area of the bounding box, the period $`T`$, whose reciprocal is the throughput, and the latency $`L`$. They trade against one another: in the exact layouts of [[@WWG18]] (Section {S:optimality}) the constraint that signals arrive together costs area, and dropping it costs throughput. For that technology it is reported that giving up the agreement of arrival times across a circuit makes designs about 70 % smaller, while the throughput falls by a similar share [[STS20]]. An optimisation is therefore stated for one cost under bounds on the others.

For the aim of Section {S:intro} the period is held at 1, and the cost is the latency, then the cells, with duty, fill and padding (Section {S:pipelining}) telling how well the cells are used. The circuits of the reference set the marks. Its serial adder of 8 bits, a chain of eight half adders of latency 16, has a latency of 157 generations in a frame of 37 × 12 cells. The bound from below is that of Proposition 5 (a), the distance between the ports. Three things can make a synthesised circuit faster than one made by hand: placement and routing that minimise the potentials; tiles found by search among all 32 states (Section {S:optimality}); and another structure of the circuit, a carry by look-ahead in place of eight stages, say. That any of them does is to be shown. In a rule without a light-cone basis, or in which a delay costs many cells, the period is a cost like the others, and Section {S:relaxed} says how it is traded against padding.

### Optimality {#optimality}

**Definition 4.** An implementation is *optimal* for a cost and a set $`S`$ of candidates if no implementation in $`S`$ costs less.

A proof of optimality consists of a proof of correctness and of a refutation of every cheaper candidate. A proved descent (Definition 3) gives the first part at every step. It gives the second if its source of candidates is *complete* for $`S`$: whenever a member of $`S`$ costs less than $`y_i`$ and is right on $`X_i`$, the source offers such a member, and otherwise it proves that there is none. The descent then ends at an object that is optimal for $`S`$: a member of $`S`$ that is right is right on the last sample, and the proof that the last sample admits no cheaper member is the refutation that is asked for. The descent that made the netlist of Hutton32b is not of this kind. Its candidates change a few nodes at a time, and where it ends depends on the run: its 353 gates are the best found, not a minimum. By Proposition 3 optimality is decidable whenever $`S`$ is finite. What can be done in practice depends on $`S`$.

- *(S1) Layouts of the patterns of a basis on a bounded grid.* Placement, routing and the timing equation are written as constraints and given to a solver, for grids of increasing size. The first grid that has a solution is minimal, and the refutations for the smaller grids are the proof. [[@WWG18]] do this with an SMT solver for quantum-dot cellular automata, a post-CMOS technology whose circuits are laid out as tiles on a clocked grid, and not a cellular automaton in the sense of Section {S:setting}. The longest run they report, for a 4:1 multiplexer, took 5131 s. The method is the command `exact` of the framework `fiction`, which its authors describe as applicable to rather small netlists only [[WWS19]].
- *(S2) All patterns on a region $`D`$.* This is the set that the observation of Section {S:intro} points at: every state and every transition. It has $`\lvert Q\rvert^{\lvert D\rvert}`$ elements, for Hutton32b $`32^{9}\approx 3.5\cdot 10^{13}`$ on 3 × 3 cells and $`32^{16}\approx 1.2\cdot 10^{24}`$ on 4 × 4 cells. The question, whether a pattern exists that is right for every input, has one alternation of quantifiers. That is the form which the synthesiser of [[@SL06]] solves by a loop of two solvers driven by counterexamples: one proposes a pattern that is right on the inputs collected so far, here over copies of $`\Phi_R`$; the other checks it on all inputs, here by Proposition 4; a counterexample joins the collection. With a bound on the cost that is lowered after every pattern found, the loop is a proved descent whose source of candidates is complete for the patterns on $`D`$, and the last answer of the first solver, that no cheaper pattern is right on the inputs collected, proves the last pattern optimal for this set. This is within reach for primitives, such as a corner, a crossing, a gate or a latch, and every primitive found enlarges the basis of (S1). Parts of circuits have been found by search in the Game of Life: the Snark, a stable reflector, with the program Bellman [[Snark]]; Logic Life Search reduces the search for a pattern to satisfiability [[LLS]].
- *(S3) A whole IP.* Decidable by Proposition 3, and out of reach. What can be stated is the gap between the best implementation found and a lower bound.

(S2) needs a contract and no pattern, and a circuit that exists supplies contracts for all its parts. Take a circuit that is right, made of components with contracts, and let a *window* $`W`$ be the region of one of them, or of several that lie together. Its assumption is what the contracts of the others guarantee on $`\partial^{+}W`$. Its guarantee is what the correctness of the whole uses of it: the function from what it reads to what it shows, containment, and what the others assume of it. By Proposition 1 every pattern on $`W`$ that satisfies this contract can take the place of the old one, and (S2) looks for one with fewer cells off the ground. A pattern of less latency satisfies the contract with other phases only: it does not go in place, and the wires around it are laid again. The assumption is narrower than every input, so the window has to be right only on what occurs, which is more freedom than equality with the old pattern leaves. This is a step of a proved descent on the patterns of $`W`$, and it carries over the freedom that the descent of Section {S:correctness} gives to a node of a network, which has to agree with the node it replaces only where the value reaches an output. It turns a sheet made by hand from a set of patterns into a source of contracts.

**Proposition 5 (lower bounds).** Let $`(D,p)`$ implement $`M`$ with period $`T`$ and latency $`L`$ under the pulse convention.

- (a) *Causality.* If changing the bit of the input port $`\iota`$ in slot $`j`$, and nothing else, changes the bit of the output port $`o`$ in slot $`j+s`$, then $`L+sT\ge\mathrm{dist}(\iota,o)`$.
- (b) *Counting.* If $`L\ge 0`$ and $`M`$ has $`\lvert M\rvert`$ states, all of them reachable and no two of them equivalent, then $`\lvert D\rvert\ge\log_{\lvert Q\rvert}\lvert M\rvert`$.

*Proof.* (a) Take two runs whose environments differ in that bit only. They differ first at $`\iota`$, in generation $`\varphi+jT`$. By Lemma 1 a difference spreads by one step of $`N`$ a generation. The outputs differ at $`o`$ in generation $`\psi+(j+s)T`$. (b) Hold every reader at one allowed state, and let two input histories lead $`M`$ to different states. At the ends of these histories the region is in different states. Otherwise, continued by the same inputs, the two runs would show the same outputs from there on, slot for slot because $`L\ge 0`$ and the rule is the same in every generation, and the two states of $`M`$ would be equivalent. A region has $`\lvert Q\rvert^{\lvert D\rvert}`$ states.&nbsp;∎

Both bounds are weak. Bound (b) is logarithmic in the number of states of $`M`$: a cell of Hutton32b holds five bits. They show what a claim of optimality for a whole IP is measured against. Optimal parts do not compose to an optimal circuit, so (S1) and (S2) give optimality for their own sets of candidates and for nothing larger.

## Universality {#universality}

Conjecture 3 asks that the Turing-completeness of a rule be certified by a semi-decision procedure. This section says why no more than a semi-decision can be asked, what a certificate is, and what it certifies.

### No decision procedure {#undecidable}

A cellular automaton is *intrinsically universal* if it simulates every cellular automaton of its dimension, a block of its cells standing for one cell of the other. For Turing universality the obstacle comes earlier, with the definition that is lacking (Section {S:hypothesis}). This property has a definition, and in one dimension its status is known. It is undecidable ([[Oll03]]; Theorem 3 of [[Oll09]]): no algorithm takes a rule and answers whether it holds. It is recursively enumerable, since it is enough to exhibit a simulation of one fixed universal automaton [[Oll09]].

The sources read state no such result for two dimensions, the case of this paper, and the document claims none. Conjecture 3 asks for what the one-dimensional case allows at most. A *semi-decision procedure* for a property of rules ends with a proof on every rule that has the property, and is not required to end, or to refute anything, on a rule that lacks it.

### Certificates {#certificates}

**Definition 5.** A *scheme* is an argument that derives a basis of a given period from finitely many statements about a finite set of patterns that it leaves open. Each statement says that one of the patterns satisfies a contract given by finite automata, or that two of them, placed as the argument places them, meet the conditions of Corollary 1. A *certificate* for a rule, under a scheme, is a set of patterns, with the ports, the convention and the delays that the statements name, for which all these statements hold.

A scheme is written once, for one way of building wires, crossings, gates and a source out of a few kinds of tile. What varies from rule to rule is the patterns. Wires of every length cannot each have a statement: the statements are about the tiles, a stretch of wire that hands every pulse on one generation later, say, and the step from them to (B1) belongs to the argument.

**Proposition 6.** Fix a scheme. (a) Whether a set of patterns with these data is a certificate for a rule is decidable. (b) The rules that have a certificate are recursively enumerable. (c) A rule that has a certificate implements every specification.

*Proof.* (a) There are finitely many statements. One about a contract is a safety property of a finite-state system, the machine of the pattern composed with the automata of the contract; one about a placing is a finite check. (b) Enumerate the sets of patterns with their data and apply (a). (c) The scheme derives a basis, and Proposition 2 applies.&nbsp;∎

These are the two words of Conjecture 3. To *certify* a rule is to exhibit a certificate, which a machine checks by (a). The *semi-decision procedure* is the search of (b): it ends on every rule that has a certificate under the scheme, and runs on without end on a rule that has none. With a bound on the size of the patterns the search is finite, and the question is decided within the bound. The property that is semi-decided is that the rule has a certificate under one scheme. A rule that computes by other means than those of the scheme is not found, and a search that has not ended says nothing.

### What a certificate proves {#proves}

Conjecture 3 speaks of Turing-completeness, for which cellular automata lack a definition that is precise and general (Section {S:hypothesis}). What a certificate establishes, and what it does not, is the following.

- *Circuit universality*, by Proposition 6 (c).
- *Intrinsic universality*, by the classical construction: a block of cells computes the local function of another automaton, and copies of the block, wired to their neighbours, tile the plane. Banks built a universal automaton with two states on the von Neumann neighbourhood by encoding Boolean circuits ([[Ban71]]; Theorem 4 of [[Oll09]]). In two dimensions the criterion is exact: an automaton is intrinsically universal if and only if it simulates circuits of AND and OR gates repeatably, which means that every block of every valid configuration, a gate or a piece of wire, makes its transition after one fixed delay and can be used again [[The21]]. Simulation in which a gate works once does not suffice. A basis in the sense of Definition 2 serves every slot and is of the repeatable kind; that a certificate meets the definitions of that theorem has not been written out. [[@MC25]] carry the construction out, with proofs, for the Game of Life simulating itself.
- *Turing universality*, which intrinsic universality implies, the converse being false [[Oll09]]. The configurations that compute are then not finite: an intrinsically universal automaton encodes a finite configuration into an ultimately periodic one [[Oll09]].
- *Not Turing universality from a finite pattern on the ground.* Finitely many patterns on finite regions form a finite machine. A store without bound needs one more mechanism, by which the pattern extends itself: the construction of new cells, in the rules of the von Neumann family. Its contract is over a region that grows. Its proof is an induction on the size of the store, and lies outside the finite checks of Proposition 6.

### Hutton32b {#hutton}

For Hutton32b no search is needed: the sheet `component-basis.rle` holds the candidates, among them logic gates, delay elements and a source of period 1. They are candidates for a light-cone basis: the reference gives its gates a bit period of one generation, and its wires move a signal one cell a generation. At the time of writing it documents 52 components of the sheet. Their functions, delays and limits are held by 429 experiments run in GHL, and 51 of the components have a model in Spade, whose compiled text reproduces 339 of the experiments. This is evidence by test. A certificate asks for more: contracts as automata in place of prose and tables, proofs in place of experiments, and the statements about the patterns that are joined. None of these has been written down yet.

### The search {#search}

None of the above asks for a basis made by hand. What a search needs besides the netlist of the rule is a scheme, which says what to look for, and bounds on the patterns. With these, Proposition 6 (b) is a search that ends, and it finds a certificate if the rule has one within the bounds. Its stages differ much in cost.

1. *The signal.* For the wires of a light-cone basis, one cell wide, this is, for a direction of travel, a pair of states $`q`$ and $`q^{\ast}`$ such that in a row of cells in these two states every cell takes, in each generation, the state of the cell behind it, whatever word the row holds, and the ground beside the row stays as it is. This is a condition on a few values of the local function, so the candidates are found by going through the table, pair by pair, with no search over patterns. That a wire is one cell wide, of two states and of speed one is a choice of the scheme. In a rule whose signals travel through empty space, as the gliders of the Game of Life do, this stage is a search for patterns that move, and the scheme is another.
2. *The tiles.* A corner, a fan-out, a crossing, the gates, an element that shifts the parity: each is a contract on a region of a few cells, and a question for (S2). Where gates are found and no crossing, a crossing built of gates serves (Section {S:layout}), at the price of its latency.
3. *What is assembled.* Wires of every length, sources and one-shots follow from the tiles by the argument of the scheme, without a search.

Two kinds of precedent exist. [[@SBCC04]] found a rule other than the Game of Life by an evolutionary search, and showed it universal by implementing logic circuits and a simulation of Life in it: the search was over rules, and the demonstration was a construction. In the Game of Life single parts have been found by programs (Section {S:optimality}). In the literature consulted for this paper no procedure was found that takes one given rule and returns a basis without guidance. Whether the stages above are such a procedure for rules of the size of Hutton32b is open, and Hutton32b is the place to find out. Its sheet holds the answers: a search that is given the netlist and a scheme, and finds the wire and the corner of the sheet again, has passed its first test.

## A Flow of Synthesis {#flow}

The conjectures say what can be done. This section says what the project sets out to build: a complete flow of synthesis from a netlist to a pattern, with the main stages of the design automation of circuits, each adapted to a medium whose only clock is the generation, and each with a proof of what it did. It names the techniques that are taken over, with the change that each undergoes here. The work is open-ended: to several of its questions the sources read give no answer (Section {S:agenda}).

### Logic optimisation {#logicopt}

Before a netlist is laid out it is made smaller and shallower. One technique works on graphs of two-input AND gates and inverters, and alternates rewriting, which shares logic, with balancing, which lowers the delay [[MCB06]]. Three things change here.

- *The costs are those of the tiles at hand.* Beyond a wire between the same ports, the OR of the sheet costs nothing, its AND and its XNOR one generation, its NOT three, its XOR and its NAND four (the marks of `roadmap.md`). These are the costs of circuits made by hand, not of the medium. The NOT is an XNOR with one input that is never driven, as the reference describes it, and the rest of what it costs is the way round the cell of that input. What the medium itself charges for each function is a result of the search of Section {S:optimality}, and the internal form follows it: a graph of AND, XNOR and OR is the first candidate, an inverter being an XNOR. Optimisation for the count of one kind of gate, in networks of AND, XOR and inverters, is the model [[TSAD19]].
- *Depth is latency.* Off the loops, the depth of the logic does not limit the rate. It adds to the latency, generation by generation, and balancing serves the first aim directly. On a loop it counts against the bound of Section {S:frombasis}.
- *Don't-cares and equal signals.* A node is expressed anew with the don't-cares of a window around it, and with external ones such as unreachable states [[MBJJ09]]. A subcircuit of several outputs is resynthesised by SAT under the don't-cares of a window that encloses it [[RSS24]], which is the re-synthesis of a window of Section {S:optimality}, for netlists. Signals that are equal are found by simulation and satisfiability [[MCBE06]]; in sequential logic they are found and merged by induction, with a result that an independent prover verifies [[MCBJ08]]; and two sequential circuits that differ by retiming and optimisation can be proved equal through the signals that are equal in both, without a traversal of their states [[vE00]]. The compiler of this workspace has resubstitution with don't-cares, re-cutting and factoring for the netlist of a rule. The same passes are to run on the netlist of a circuit.

### Technology mapping {#mapping}

A netlist is covered by the cells of a library. For lookup tables a cover of least depth is found in polynomial time, by cuts of least height [[CD94]], and a search over mappings and retimings together gains depth over mapping followed by retiming [[MCCB07]]. Five things are particular here.

- *The library is the set of proved tiles*, each with the cells of its ports and its latency. Where the inputs of a tile do not share a phase, the timing equation takes a latency for each of them. The library grows with every pattern that the search of Section {S:optimality} finds.
- *A database of exact results.* Exact synthesis by satisfiability serves technology mapping and emerging technologies, with runtimes that are hard to predict [[HSMD20]]. For every function of a few inputs the best pattern within stated bounds is searched once for each arrangement of the ports, with its proof, and kept.
- *The cost of a cover is latency, then padding.* Mapping that keeps the average difference between the levels of the inputs of a gate small [[PP19]] is the model for the second.
- *Mapping, retiming and placement are one problem*, since the delay of a wire is the length of its path, and at least the distance of its ends. What [[@MCCB07]] gain by joining two of them is a reason to join all three (Section {S:agenda}).

- *Excess, by input and by orientation.* In a monotone layout (Section {S:lag}) what a tile costs in time is its excess, for each of its inputs and each way of turning it, and what a cover costs is the lag of its outputs. The library records these numbers, and mapping chooses the orientation of a tile together with the tile.

### Lag and monotone layouts {#lag}

**Monotone layouts.** Field-coupled nanocomputing has a clocking scheme, called 2DDWave in the framework `fiction`, whose authors took the way in which logic propagates in systolic arrays [[VOL06]]. Under it information flows in two directions of the grid only, to the east and to the south, and the scalable methods of placement and routing of that framework work under this scheme alone [[FIC]]. Here no scheme is imposed, and the same discipline can be chosen. What it gives is stated for a rule on the von Neumann neighbourhood.

Let $`\sigma`$ be one of the four functions $`\pm x\pm y`$ of a cell $`(x,y)`$, and call the sets of cells on which it is constant *fronts*. A step to a neighbouring cell changes $`\sigma`$ by one. A wire is *monotone* if $`\sigma`$ rises on every step of its path, and a layout is monotone if all its wires are. A basis of period 1 has *unit wires* if a wire takes one generation for every step of its path, bends and crossings included, and if it has the element of Section {S:basis} that shifts the parity, called a *delay element* here: it adds one generation to a wire in the cell where it stands. Such a basis is a light-cone basis. The *lag* of a port with the phase $`\varphi`$ in the cell $`z`$ is $`\varphi-\sigma(z)`$. The *excess* of a placed tile $`v`$ for its input $`i`$ is

```math
x_{v,i}=g_{v,i}-\bigl(\sigma(o_v)-\sigma(\iota_{v,i})\bigr), \qquad ({E:excess})
```

where $`g_{v,i}`$ is its latency from that input, $`\iota_{v,i}`$ the cell of the input port and $`o_v`$ that of the output port; a tile with several outputs has an excess for each. By Lemma 1 the excess is at least 0. It does not change when the tile is moved, and it does change when the tile is turned.

**Proposition 7 (lag).** Let a netlist be laid out in a basis of period 1 with unit wires. Let $`\theta_v`$ be the lag of the output port of the node $`v`$, and for an edge $`e`$ let $`k_e`$ be the number of delay elements on its wire and $`b_e`$ the number of steps of its path on which $`\sigma`$ falls. The timing equation ({E:timing}) holds on an edge $`e=(u\to v)`$ that enters the input $`i`$ of $`v`$ exactly if

```math
k_e+2\,b_e=\theta_v-\theta_u-x_{v,i}+r_e . \qquad ({E:lagcond})
```

- (a) *Timing before placement.* In a monotone layout $`b_e=0`$, and no position occurs in the condition. Lags for which its right side is at least 0 on every edge are found on the netlist, with its tiles and their orientations, before anything is placed. Every monotone layout whose wires have room for their $`k_e`$ delay elements then satisfies the timing equation. The least sum of the $`k_e`$ is the linear program of Section {S:pipelining}, posed on the netlist alone.
- (b) *Latency.* Between an input port $`\iota`$ and an output port $`o`$ the latency is $`\sigma(o)-\sigma(\iota)+\theta_o-\theta_\iota`$. Input ports that lie on one front with one lag share a phase. Along a path of the netlist without flip-flops the lag rises by the excess at every node and by $`k_e+2\,b_e`$ on every edge, so the lag gained is at least the largest sum of excesses on such a path.
- (c) *Loops.* Around a cycle $`C`$ of the netlist the sum of $`k_e+2\,b_e+x_{v,i}`$ over its edges is $`r(C)`$, the number of its flip-flops.

*Proof.* A path of $`n`$ steps, $`b`$ of which lower $`\sigma`$, ends where $`\sigma`$ is higher by $`n-2b`$. With unit wires the wire of $`e`$ therefore has the delay $`d_e=\sigma(\iota_{v,i})-\sigma(o_u)+2\,b_e+k_e`$. The potential of a node is the phase of its output port, $`a_v=\sigma(o_v)+\theta_v`$. Put both into the timing equation at period 1, $`d_e=a_v-a_u-g_{v,i}+r_e`$, with the latency of the input that $`e`$ enters: the terms in $`\sigma`$ gather into the excess, and the condition is left. (a) The excess and $`r_e`$ are numbers of the tiles and of the netlist, and the conditions are constraints on differences as in Section {S:frombasis}. (b) The first statement is the definition of the lag, the second that of the phase, and the third is the condition with $`r_e=0`$. (c) Sum the condition around the cycle.&nbsp;∎

As the reference describes its cells, Hutton32b has unit wires. A transmission cell excites the cell that it points to one generation later, round a bend as along a line. A crossing passes each of its two signals straight on in one generation. A confluent cell in a wire holds a signal one generation longer than a cell of wire, which makes it the delay element. Wires that meet in a cell of wire are an OR of excess 0. A confluent cell with its inputs at a right angle, and ground opposite one of them, is an AND of excess 1, and a confluent cell as a fan-out has the excess 1 as well. The XNOR takes its two inputs from opposite sides of its cell, so that one of them enters against every front: its excess is 1 for the one input and at least 3 for the other. These numbers are read off the reference; step 3 of the programme (Section {S:programme}) has to prove them.

Three things follow for the flow. Balancing is of excess and not of depth: wires, bends, crossings and ORs gain no lag, and only the tiles that have an excess are levelled, in Hutton32b the AND, the fan-out and the XNOR. A route in a monotone layout has no prescribed length: every monotone path between two cells takes the same time, and routing chooses among them for room alone. And a change that keeps a layout monotone, and leaves every wire its delay elements, keeps its timing: after a compaction only the conditions of Corollary 1 are checked again, and by (b) the latency has fallen by as much as the fronts of the ports have come closer. Ports that are to share a phase, as the definition of latency asks of the inputs, are set on one front, or the difference of their fronts is made up by delay elements.

A loop needs its way back, and (c) counts it: as steps against the front, two generations each, or as the excess of a tile whose output lies behind an input. The flow therefore lays out a netlist without the edges that close its loops as a monotone layout, with the lags settled first, and routes those edges back afterwards. (c) is the iteration bound ({E:bound}) in these terms, and Section {S:loops} says how a loop that asks for more than its flip-flops is closed. The discipline has a price that is not known: a monotone layout may set ports further apart than a layout whose wires turn back, and what that costs in latency is a question for the benchmarks.

### Loops and rate {#loops}

- *Arrival times.* The potentials of Section {S:frombasis} are times of arrival at the outputs of the nodes, and the bound on the period there is the iteration bound. Algorithms for the related problem of the cycle of greatest mean, Karp's and faster ones, are the subject of [[DG98]].
- *Skew.* To choose the delays of the clock to the flip-flops so that the period is least is a linear program [[Fis90]]. The constraints on the potentials are of the same form, with the potentials in the place of the delays of the clock.
- *The start.* A retimed circuit needs an initial state that is equivalent to the old one, and it can be computed when the old one satisfies a condition [[TB93]]. The past of Section {S:frombasis} is the form that this problem takes here.
- *Shannon decomposition.* Tight loops defeat retiming. Shannon decomposition combined with retiming, in effect a form of speculation, speeds some such circuits, about half of the benchmarks tried, at a modest cost in area [[STE07]]. Here it can reduce what lies on a loop to a choice between values that were computed ahead. Where that choice is shorter than the logic it replaces, interleaving needs fewer copies and look-ahead fewer steps.
- *Unfolding and folding.* Unfolding multiplies the tasks of an iterative program [[PM91]]. Applied to a bit-serial architecture it gives a digit-serial one, in which several bits of a sample are handled in one clock cycle [[Par91]]. Here it is a way past the limit of a bit a generation on a wire: several wires side by side. The bound of a loop stays, and look-ahead or interleaving has to go with it. Folding goes the other way: in [[PWB92]] it assigns tasks to operators and to the times at which they run. It is a use for slots that would be idle.

### Relaxed synchronisation {#relaxed}

**Relaxed synchronisation.** In the circuits above every path is balanced, and the price is padding. Field-coupled nanocomputing knows the other choice. Signals need not arrive together everywhere in a circuit [[STW18]]; the framework `fiction` then counts the throughput of a layout as one result in $`x`$ clock cycles, $`x`$ growing with the largest difference between the arrivals at a gate, and asks that the inputs stay constant for $`x`$ cycles [[FIC]]. For that technology the choice is reported to make designs about 70 % smaller at a throughput lower by a similar share [[STS20]]. It is wave pipelining (Section {S:technologies}) with a margin: several values are in the logic at once, and what bounds the rate is the spread of the paths and not their length. Here it takes the following form.

**Proposition 8 (held inputs).** Let a netlist without flip-flops, and so without cycles, compute the function $`F`$ of its input ports. Let it be laid out in a basis of period $`T`$ under the conditions of Corollary 1, its input ports sharing a phase, with wires of any delays for which the inputs of every tile share a phase up to whole periods. For a path $`P`$ of the netlist from an input port to an output port let $`D(P)`$ be the sum of the latencies of its nodes, each from the input by which the path enters it, and of the delays of its wires, and let $`\Delta`$ be the largest difference of $`D`$ between two paths to one output port. If every input port holds each of its bits for $`x`$ slots running, all of them changing in the same slots, and $`xT\ge\Delta+T`$, then for every value that the inputs hold every output port shows the bit of $`F`$ of that value in $`x-\Delta/T`$ slots running.

*Proof.* Tiles compute slot by slot (Section {S:basis}). A port that carries a stream with one phase carries one with every phase that is earlier by whole periods (Section {S:signals}), so the inputs of every tile carry streams of one phase, and its contract applies. By induction along the netlist, the bit of a port in a slot is the function of the netlist at that port, in which every path $`P`$ from an input port takes the bit that this port showed $`D(P)`$ generations before. $`\Delta`$ is a multiple of $`T`$, because the phases agree up to whole periods. Let a value be held in the $`x`$ slots that begin $`s,\,s+T,\,\text{…},\,s+(x-1)T`$ generations after the phase of the inputs. A slot of an output port that begins $`t`$ generations after that phase takes all its bits from this value exactly if $`s\le t-D(P)\le s+(x-1)T`$ for every path $`P`$ to the port. With $`D_{\max}`$ and $`D_{\min}`$ the largest and the least of these $`D(P)`$, these are the slots from $`t=s+D_{\max}`$ to $`t=s+(x-1)T+D_{\min}`$, and their number is $`x-\Delta/T`$.&nbsp;∎

With $`x`$ slots for a bit the throughput is divided by $`x`$, and the wires need no delay but what brings the phases together up to whole periods; at period 1 that is no condition at all. In a monotone layout with unit wires, without a delay element and with its input ports on one front, $`\Delta`$ is the largest difference between the sums of excesses on two paths to one output port (Proposition 7): a number of the netlist. The trade is then exact, the delay elements that balancing would place against the factor $`x`$.

Two things are left open by the proposition. Its outputs are right in a window of the slots of each value and free outside it, which is no implementation in the sense of Definition 1: the contract of such a pattern names the window, and Section {S:signals} has no convention for that yet. And a machine with state is not covered: its loops have to take a new value once in $`x`$ slots, which asks for a register that a source of the period $`xT`$ opens, a pattern to be found (Section {S:optimality}). With such a register the design is clocked logic, in which the registers hold the values and the proposition applies to the logic between them.

For Hutton32b the period stays at 1 (Section {S:intro}), and relaxed synchronisation is no part of its flow. It is in the scope of the project for other rules: those without a light-cone basis, and those in which a delay costs many cells.

### Placement and routing {#layout}

- *Placement.* For a monotone layout the netlist is placed in topological order. Two constructions of field-coupled nanocomputing are the models. One derives from orthogonal graph drawing: for networks whose nodes have at most three connections it always ends, in polynomial time, with layouts that are far from the least area [[WWS19b]], [[FIC]]. The other searches the graph of partial layouts, the cheapest first, for a cost that the caller sets [[HWW24a]], [[HWW25c]]. Here the cost is the front of the outputs, which by Proposition 7 (b) is the latency, then the frame. For layouts that are not monotone the model is placement by simulated annealing, with a cost that trades the use of wire against the delay of the critical path [[MBR00]]; here that cost is latency, padding and frame. In each of them a move has to keep the conditions of Corollary 1.
- *Routing.* In a monotone layout routing is the choice of monotone paths that keep the conditions of Corollary 1 between them. For the wires that run back, and in layouts that are not monotone, the length of a route is prescribed. The model is routing by negotiation: all signals are routed, signals negotiate for a resource that several of them want, and the more critical ones have the greater say [[ME95]]. Here a resource is a cell together with what may lie beside it; a path is found and then lengthened by detours where the plane is free. On the von Neumann neighbourhood a detour adds an even number of generations, the $`2\,b_e`$ of Proposition 7. An odd one is left to a delay element, or to placement.
- *Exact routing of a window.* For field-coupled nanocomputing, several signals are routed at once by enumerating candidate paths for every connection, joining the paths that cannot lie together in a graph, and finding a set without conflict by colouring it, by satisfiability or by heuristics; where no routing exists, the connections that stay unrouted are reported [[WW22]], [[FIC]]. Here the conflicts are the conditions of Corollary 1, each of which is violated by two components, and a refutation is the proof that a window cannot be routed.
- *Compaction.* A layout that a construction leaves is loose. On 2DDWave layouts two passes repair this: gates are moved up and to the left, against the flow, as far as they go and routed anew, and cuts of excess wire that run across the layout are removed and the parts moved together [[FIC]]. An optimisation after layout that, by the documentation of the framework, includes both is reported to lower the area of the layouts of a scalable heuristic by 45.58 % on average [[HWW25b]]; the removal of cuts is reported to lower the number of wire segments by 20.13 % and the critical path by 19.84 % on average [[HWW24c]]. Both leave a layout monotone, so by Proposition 7 they keep its timing here. The search of Section {S:optimality}, window by window, comes after them: it costs more, and it can change the tiles.
- *Fan-out trees.* Where a signal goes to many gates, the tree of fan-out tiles is built so that the branches that are needed early leave near the root, and those that are needed late share their delay on a common stem. Every fan-out on a branch adds its excess to the lag of that branch.
- *Hierarchy.* A component with a contract is laid out and proved once, and placed as often as it is used. The serial adder of the reference is eight half adders. A component whose input ports share a lag, and whose output ports share one, goes anywhere in a monotone layout with its timing unchanged.

**Crossings that cost.** Proposition 7 counts a crossing as a step of wire, which it is in Hutton32b. In a rule whose crossing holds a signal longer, or that has no crossing but one built of gates, a crossing is a tile with an excess for each of its two signals, and which wires cross is known only when they are routed: the timing is then no longer settled before placement. For such rules two ways of keeping it settled are in the scope of the project, both from field-coupled nanocomputing, where crossings are held to be unreliable or hard to make [[CCH07]], [[HWHW25]].

- *A planar flow.* The netlist is made planar before it is placed. A node is duplicated so that an edge need not cross, which removes all crossings at the price of the duplicated logic [[CCH07]], an input that is duplicated becoming a second port for the same stream [[FIC]]; or two edges that cross are given a crossing of gates, three XOR gates or a deeper network of AND, OR and NOT [[FIC]]; a later flow chooses between the two level by level [[HWW26]], [[FIC]]. A planar netlist is then placed in the order of its embedding, every level on one front [[HWHW25]], [[FIC]].
- *Crossings as nodes.* The order of the nodes on each front is chosen first, for few crossings. That fixes which edges cross; each crossing becomes a node of the netlist with its excess, and Proposition 7 (a) holds for the netlist so extended. The number of crossings is then a cost of placement beside latency and frame, as it is among the cost objectives of the search over partial layouts [[HWW25c]], [[FIC]].

A crossing of gates also gives (B2) to a rule in which gates are found and no crossing, if its gates include XOR or the means to build one without a crossing. Hutton32b needs none of this: by the reference its crossing costs no time.

### Arithmetic {#arithmetic}

The carry is where serial arithmetic has its loop. Signed-digit representations, which are redundant, limit the propagation of a carry in addition and subtraction to one position [[Avi61]], and division and multiplication digit by digit from the most significant end require a redundant digit set, at least for the result [[TE77]]. Another redundant form is a pair of streams, and in serial logic its effect is plain. An adder of three streams, least significant bit first, that gives a stream of sums and a stream of carries has no loop: its carry is a stream of its own, one slot later. A datapath that adds in this form has no carry loop. The carry is resolved only where a number in plain form is needed, at the end or for a comparison, by a loop or by an unrolled chain, and the carry out of the last bit of a word has to be kept from the next word. The loop of a carry, $`c'=g\lor(p\land c)`$ with $`g=a\land b`$ and $`p=a\lor b`$, is a first target of the search of Section {S:optimality}: the search is for its shortest form.

## Seven Aims Beyond the Sources Read {#agenda}

The search of the literature (Section {S:litsearch}) found the work named under each aim below, and none that reaches the aim. That is a statement about a search with stated limits: most sources were read in the abstract alone, and the databases of the publishers of design automation were not searched directly.

1. *A flow that proves every stage.* Verified tools exist for the front of a flow: for logic minimisation [[AL91]], and from Verilog to a netlist mapped to lookup tables, with placement and routing left to unverified tools [[Loo21]]. Certificates that a second program checks exist for equivalence after combinational optimisation [[CMBK07]] and after retiming with resynthesis [[SS26]]; the merging of sequentially equivalent nodes is verified by an independent prover [[MCBJ08]]. A verified compiler exists for one fixed machine in the Game of Life, with the places and delays of its gates in the proof [[MC25]]. Tests of a commercial place-and-route engine find errors and cannot check its decisions of placement and routing [[CDW26]]. The aim is a certificate from every pass, from logic optimisation to routing, checked by a second program, and for the finished pattern against the rule itself.
2. *A library derived from the medium.* The cells are found by search from the netlist of the rule, with proofs of optimality on bounded regions (Sections {S:optimality} and {S:search}). In other media gates have been found by search: for cascades of molecules, by model checking, which gave a complete library of combinational gates [[CCTP08]]; for silicon dangling bonds, by enumeration checked in a physical simulation [[DWW23]]. In cellular automata, a universal rule is reported as discovered by evolutionary algorithms [[SBCC04]].
3. *The speed of logic.* Proposition 5 (a) bounds latency by distance. The aim is to say which functions a given rule computes at this bound, with no generation beyond a wire, and what the least excess is for the others. The question has an asymptotic ancestor. [[@Pod87]] treats the time of realising Boolean functions in two-dimensional homogeneous structures, reduces it to storing information so that it is read out in the least time, and gives an asymptotically optimal solution; that geometry has to be counted is what sets the problem apart from that of ordinary networks. This is known here from the review of the paper alone, which does not say whether the structure is given or chosen. The literature around it, the Soviet theory of homogeneous structures, has a survey with a section on the complexity of computations [[KP91]], known here by its summary, and a monograph [[KPB90]], known by its title. The exact form, for a given rule and gate by gate, was not found. In the terms of Section {S:lag} it asks for the least excess of each function, for each arrangement of its ports toward a front. The theory of real-time cellular automata, which was searched, is about words of growing length and automata that may be chosen. In Hutton32b the reference has OR at the bound, and AND and XNOR one generation above it. Whether AND can be had at the bound is a question that (S2) can answer region by region: a pattern settles it, and a refutation holds for its region and its ports only.
4. *Space and time as one problem.* A wire is a register and a delay at once, so that a layout is a retiming. For quantum-dot cellular automata, placement, routing and timing are solved together and exactly [[WWG18]], and logic structure, placement and routing in one formulation, for a given clocking scheme, without loops, up to a few gates [[WHW21]], a method that its framework has since dropped [[FIC]]. Mapping is joined with retiming for lookup tables [[MCCB07]]. In Life, a compiler chooses the delays on its wires by solving a linear system [[Car22]]. The aim is all of them in this medium, where the length of a wire is its delay and loops have to close exactly: exactly on small cases, with bounds on larger ones. Proposition 7 takes the timing out of the problem for layouts that are monotone and have no loop. What stays joined is the loops, and every layout that is more compact than a monotone one.
5. *Full pipelines.* Circuits of duty 1, with full loops and the least padding (Section {S:pipelining}): the use of every cell in every generation as an objective of synthesis. The least cost of balancing paths under limits of fan-out is a studied problem in superconducting logic, posed mostly on logic levels [[BLT24]]; loops filled by interleaving are in [[LS91]] and [[NK01]].
6. *Universality by certificate, for many rules.* Conjecture 3 carried through a collection of rules: for each of them, under a given scheme, a certificate, or bounds within which there is none. What a certificate has to establish in two dimensions is known exactly [[The21]]. No proof of the universality of a rule that a machine checks was found, and no search that itself yields one; the nearest is the proof that Life simulates itself [[MC25]].
7. *Circuits that build circuits.* In Hutton32b signals on special transmission states write and erase cells, as the reference documents. Definition 1 fixes the region of a pattern. A contract for patterns that change their own region would bring construction into synthesis. It lies outside the definitions of this paper. In the literature searched, constructing machines are designs and not the output of a synthesis; what has been automated is the discovery of structures that replicate themselves.

## Programme of Work {#programme}

The order below is proposed. Each step gives a result that stands without the later ones. [roadmap.md](roadmap.md) sets the steps out in detail: what each starts from, what it leaves behind, and when it is done. Beyond the steps it gives three horizons, of which a first proved circuit is the nearest, the targets at scale up to a processor, a track of research for each aim of Section {S:agenda}, and directions that have no end.

1. **Census.** Over the experiments of the reference, record the set of states and the set of neighbourhoods, the rows of the expanded table, that occur. The result is the measured form of the observation of Section {S:intro}, and its complement: the transitions that no hand-made circuit uses.
2. **Contracts.** Give every documented circuit a contract in the sense of Section {S:setting}: region, ports, convention, period, latency, the framing of its words with their duty, and its model as the specification. The result is the data type of the crate, and the tables of the reference in a form that a program reads, with duty, fill and padding measured for every circuit of the sheet.
3. **Checker.** Decide Proposition 4 on the netlist of the rule, by evaluation for patterns of finite memory and by induction otherwise, and decide the conditions of Corollary 1 for patterns that are joined. The result is the reference proved where it is now tested, and the certificate of Section {S:certificates} for Hutton32b.
4. **The flow.** From a netlist to a layout of the tiles of a light-cone basis with wires of exact delay, as in Proposition 2, for the least latency and the least padding, in the stages of Section {S:flow}: logic optimisation, mapping, timing and loops, placement and routing, and a library of serial arithmetic. Every stage leaves a certificate. The first target is the serial adder of the reference: built from its Spade model, and then with other structures, against the 157 generations of the pattern made by hand and its word every 12 generations.
5. **Search below the basis.** (S2) for primitives and for windows of the circuits of the sheet, with proofs of optimality on small regions.
6. **Rediscovery.** The stages of Section {S:search} on Hutton32b, from its netlist and a scheme alone, with the sheet as the answer to compare with.
7. **Search for a basis** in other rules, and the flow for them where it differs: crossings that cost time or have to be built, and relaxed synchronisation (Sections {S:relaxed} and {S:layout}).
8. **Benchmarks and results.** Every number of this programme reproduced by one command, on the circuits of the sheet and on a set of arithmetic circuits, with the aims of Section {S:agenda} as the questions to answer.

![The programme as a directed graph of its steps](roadmap.svg)

**Fig. {F:roadmap}.** The programme of work as a directed graph, drawn from the tables of [roadmap.md](roadmap.md). The spine is the first horizon and ends in a first proved circuit; the search and the other rules fork off it; the tracks of research, one for each aim of Section {S:agenda}, branch off where the steps that they need are done. The badge under a step is its state.

## Discussion {#discussion}

### What holds and what is open {#holds}

**TABLE {T:summary}.** The three conjectures: as stated, what this paper argues, and what stays open.

| | As stated | What holds | Open |
|---|---|---|---|
| 1 | Synthesis in a Turing-complete rule | Proposition 2: a basis of some period suffices for every specification at that period, period 1 included, and Turing-completeness is not used. Loops are closed by look-ahead, or by interleaving without added logic. Proposition 3: bounded constraints are decidable. Proposition 7: in a monotone layout the timing is settled on the netlist, before placement. Proposition 8: a circuit without state works with paths that are not balanced when its inputs are held, at a throughput divided accordingly. | A verified light-cone basis of Hutton32b. Layouts with less latency than the circuits made by hand, and with no idle cells. |
| 2 | Optimise, prove correct, prove optimal, by a proved descent | Proposition 4: correctness is an invariant of a circuit built of rule netlists. Definition 3: a proved descent holds a proved pattern at every step, and ends at an optimal one if its source of candidates is complete for the set. Optimality is relative to a cost and a set of candidates, and decidable when the set is finite. | Methods that reach beyond primitives and windows. Lower bounds tighter than Proposition 5. |
| 3 | Certify Turing-completeness by a semi-decision procedure | In one dimension intrinsic universality is undecidable and recursively enumerable, so a semi-decision is the most that can be asked there. Proposition 6: under a scheme a certificate is checkable, and the search for one is a semi-decision procedure, which decides within bounds on the patterns. What is certified is a basis under the scheme, and with it circuit universality. | The search for a basis from a netlist and a scheme. The store without bound. |

The three conjectures share one object: a basis whose contracts a machine has checked. Conjecture 1 composes it, Conjecture 2 proves patterns against it and searches below it, and Conjecture 3 asks for a procedure that finds it. It need not be made by hand (Section {S:search}). The one that is made by hand supplies the contracts, and the marks to beat.

### Limitations {#limits}

- *Nothing is built.* Of the programme the crate holds a solver for satisfiability. No number in this paper is a result of it: the latencies, frames and counts of components are those of the reference, where they are evidence by test.
- *No proof is checked.* The propositions are argued in outline and by hand. The outline of Proposition 2 leaves out the routing (Section {S:frombasis}). Propositions 7 and 8 were derived for this paper and were not found in the sources read; nobody else has gone through them.
- *The basis of Hutton32b is not verified.* It is the hypothesis that Proposition 2 lacks for that rule (Section {S:hutton}). That its wires are unit wires, and the excesses of its cells (Section {S:lag}), are read off the reference and are not proved.
- *The definitions cover less than the sheet.* Definition 1 fixes the region of a pattern and asks its ports to spell one of two words in every slot. Components that write and erase cells, and outputs that are right in a window only (Section {S:relaxed}), lie outside it.
- *The bounds are weak, and optimality is local.* The bounds of Proposition 5 say little for a whole circuit, and a proof of optimality holds for its own set of candidates and for nothing larger (Section {S:optimality}).
- *The search of the literature has limits* (Section {S:litsearch}): most sources were read in the abstract alone, two bodies of older work are known by reviews or titles, and a claim that something was not found holds for that search.
- *No second reader.* The sources were searched, screened and read by the assistant named at the head of this paper, and by readers of the same kind. What is said of a source is bound to how it was read, which the list of references marks, and no person has yet set the statements beside the sources.
- *Two dimensions.* The sources read state for one dimension that intrinsic universality is undecidable and recursively enumerable, and state no such result for two (Section {S:undecidable}).

## Conclusion {#conclusion}

Circuits in a cellular automaton can be treated as circuits in any other medium are: specified at the level of registers, synthesised, and proved. This paper has given the definitions that make that statement exact for rules of radius 1, and eight propositions that say how far it holds. A basis of tiles with checked contracts is the one object on which all three conjectures rest. From it a specification is implemented at the period of the basis, and a pattern is proved from its tiles and not cell by cell. Without one made by hand it can be searched for, under a scheme that says what to look for. For a rule whose wires take a generation a cell, and a layout whose wires all run with one diagonal of the grid, timing reduces to a lag that is known before the layout exists.

None of this is built. The first step that would change that is a verified light-cone basis of Hutton32b, and the first circuit to synthesise is the serial adder of the reference, against the 157 generations of the one made by hand (Section {S:programme}). Two questions need less: whether any region of Hutton32b computes AND with no generation beyond a wire, and which rules of a small class carry a signal at all. Both can be asked of the netlist of a rule alone ([roadmap.md](roadmap.md), tracks 3 and 6).

## References {-}

Sources marked † were read in their abstract, or in a summary or review of them, alone; sources marked ‡ are known by their bibliographic record alone. The others were read in full or in the parts cited: [[WWG18]] in full and [[MC25]], [[Oll09]], [[GSW15]], [[SL06]], [[WWS19]] and [[Car20]] in the parts cited, by the assistant that wrote this paper; the pages of LifeWiki as they stood on 2026-12-24; of the framework `fiction` its README, its upgrade notes and the documentation in its source, on 2026-12-26 [[FIC]]; and the rest by readers, as [research/literature.md](research/literature.md) describes. [[Oll03]] and [[Ban71]] are cited through [[Oll09]]. The review gives the method of the search, how each source that it lists was read, and what is left to read. The bibliographic data were checked on 2026-12-24 against the records of arXiv, Crossref and DataCite and the pages of the publishers, and for the sources added since against Crossref.

{REFERENCES}

<!-- reference data: one entry a key, then the link of each key. The build numbers the entries in the order of first citation. -->

- [[AL91]] M. Aagaard, M. Leeser. A formally verified system for logic synthesis. *IEEE International Conference on Computer Design (ICCD)* pp. 346-350, 1991.
- [[Avi61]] A. Avižienis. Signed-digit number representations for fast parallel arithmetic. *IRE Transactions on Electronic Computers* EC-10 (3), pp. 389-400, 1961.
- [[Ban71]] E. R. Banks. *Information Processing and Transmission in Cellular Automata.* PhD thesis, Massachusetts Institute of Technology, January 1971. Project MAC report MAC TR-81.
- [[BCKL98]] W. P. Burleson, M. Ciesielski, F. Klass, W. Liu. Wave-pipelining: a tutorial and research survey. *IEEE Transactions on Very Large Scale Integration (VLSI) Systems* 6 (3), pp. 464-474, 1998.
- [[BKC73]] V. P. Bityutskij, Y. V. Kovalin, V. P. Chistov. The embeddability of logical circuits in planar homogeneous structures of bounded width. *Automation and Remote Control* 34, pp. 2020-2022, 1973.
- [[BLT24]] R. Bairamkulov, S.-Y. Lee, A. T. Calvino, D. S. Marakkalage, M. Yu, G. De Micheli. Technology-Aware Logic Synthesis for Superconducting Electronics. *Design, Automation & Test in Europe Conference & Exhibition (DATE)* pp. 1-6, 2024.
- [[Car20]] N. Carlini. *Digital Logic Gates on Conway's Game of Life, Part 1.* 2020.
- [[Car22]] N. Carlini. *Multiplexing Circuits on the Game of Life, Part 5.* 2022.
- [[CCH07]] A. Chaudhary, D. Z. Chen, X. S. Hu, M. T. Niemier, R. Ravichandran, K. Whitton. Fabricatable Interconnect and Molecular QCA Circuits. *IEEE Transactions on Computer-Aided Design of Integrated Circuits and Systems* 26 (11), pp. 1978-1991, 2007.
- [[CCTP08]] J. Carmona, J. Cortadella, Y. Takada, F. Peper. Formal methods for the analysis and synthesis of nanometer-scale cellular arrays. *ACM Journal on Emerging Technologies in Computing Systems* 4 (2), pp. 1-27, 2008.
- [[CD94]] J. Cong, Y. Ding. FlowMap: an optimal technology mapping algorithm for delay optimization in lookup-table based FPGA designs. *IEEE Transactions on Computer-Aided Design of Integrated Circuits and Systems* 13 (1), pp. 1-12, 1994.
- [[CDW26]] O. Cosgrove, A. F. Donaldson, J. Wickerson. Finding and Understanding Bugs in FPGA Place-and-Route Engines. *ACM/SIGDA International Symposium on Field Programmable Gate Arrays* pp. 23-33, 2026.
- [[Chi71]] V. P. Chistov. Embeddability of combinational circuits in planar homogeneous structures. *Automation and Remote Control* pp. 1108-1113, 1971.
- [[CMBK07]] S. Chatterjee, A. Mishchenko, R. Brayton, A. Kuehlmann. On resolution proofs for combinational equivalence. *Annual conference on Design automation - DAC '07* pp. 600-605, 2007.
- [[DG98]] A. Dasdan, R. K. Gupta. Faster maximum and minimum mean cycle algorithms for system-performance analysis. *IEEE Transactions on Computer-Aided Design of Integrated Circuits and Systems* 17 (10), pp. 889-899, 1998.
- [[DWW23]] J. Drewniok, M. Walter, R. Wille. Minimal Design of SiDB Gates: An Optimal Basis for Circuits Based on Silicon Dangling Bonds. *ACM International Symposium on Nanoscale Architectures* pp. 1-6, 2023.
- [[FFN21]] R. E. Formigoni, R. S. Ferreira, J. A. M. Nacif. Survey on Placement and Routing for Field-Coupled Nanocomputing. *Journal of Integrated Circuits and Systems* 16 (1), pp. 1-9, 2021.
- [[FIC]] Chair for Design Automation, Technical University of Munich. fiction: design automation for field-coupled nanotechnologies. *GitHub repository, version 0.8.0 and the main branch as it stood on 2026-12-26: README, upgrade notes, and the documentation in the source*.
- [[Fis90]] J. P. Fishburn. Clock skew optimization. *IEEE Transactions on Computers* 39 (7), pp. 945-951, 1990.
- [[GSW15]] J. M. Gómez Soto, A. Wuensche. The X-rule: universal computation in a non-isotropic Life-like Cellular Automaton. *Journal of Cellular Automata* 10 (3-4), 2015. arXiv:1504.01434.
- [[HSMD20]] W. Haaswijk, M. Soeken, A. Mishchenko, G. De Micheli. SAT-based exact synthesis: encodings, topology families, and parallelism. *IEEE Transactions on Computer-Aided Design of Integrated Circuits and Systems* 39 (4), pp. 871-884, 2020.
- [[HWHW25]] B. Hien, M. Walter, S. Hofmann, R. Wille. A Fully Planar Approach to Field-Coupled Nanocomputing: Scalable Placement and Routing Without Wire Crossings. *IEEE 25th International Conference on Nanotechnology (NANO)* pp. 649-654, 2025.
- [[HWW24a]] S. Hofmann, M. Walter, R. Wille. A* is Born: Efficient and Scalable Physical Design for Field-coupled Nanocomputing. *IEEE 24th International Conference on Nanotechnology (NANO)* pp. 80-85, 2024.
- [[HWW24c]] S. T. Hofmann, M. Walter, R. Wille. Late Breaking Results: Wiring Reduction for Field-coupled Nanotechnologies. *ACM/IEEE Design Automation Conference* pp. 1-2, 2024.
- [[HWW25b]] S. Hofmann, M. Walter, R. Wille. Efficient and Scalable Post-Layout Optimization for Field-Coupled Nanotechnologies. *IEEE Transactions on Computer-Aided Design of Integrated Circuits and Systems* 44 (10), pp. 3790-3803, 2025.
- [[HWW25c]] S. Hofmann, M. Walter, R. Wille. Physical Design for Field-coupled Nanocomputing with Discretionary Cost Objectives. *IEEE 16th Latin America Symposium on Circuits and Systems (LASCAS)* pp. 1-5, 2025.
- [[HWW26]] B. Hien, M. Walter, R. Wille. Toward Compact Planar Circuits for Atomic-Scale Computing: A Hybrid Crossing Elimination Flow. *IEEE 26th International Conference on Nanotechnology (NANO)* pp. 281-286, 2026.
- [[KP91]] V. B. Kudryavtsev, A. S. Podkolzin. The main trends in the theory of homogeneous structures. *Discrete Mathematics and Applications* 1 (3), pp. 229-250, 1991.
- [[KPB90]] V. B. Kudryavtsev, A. S. Podkolzin, A. A. Bolotov. Osnovy teorii odnorodnykh struktur. *Nauka, Moscow*, 1990.
- [[LCC16]] D. Lewis, G. Chiu, J. Chromczak and others. The Stratix 10 highly pipelined FPGA architecture. *ACM/SIGDA International Symposium on Field-Programmable Gate Arrays (FPGA)*, pp. 159-168, 2016.
- [[LLS]] LifeWiki. *Logic Life Search.*
- [[LM91]] H.-D. Lin, D. G. Messerschmitt. Finite state machine has unlimited concurrency. *IEEE Transactions on Circuits and Systems* 38 (5), pp. 465-475, 1991.
- [[Loo21]] A. Lööw. Lutsig: a verified Verilog compiler for verified circuit development. *ACM SIGPLAN International Conference on Certified Programs and Proofs* pp. 46-60, 2021.
- [[LS91]] C. E. Leiserson, J. B. Saxe. Retiming synchronous circuitry. *Algorithmica* 6, pp. 5-35, 1991.
- [[MBJJ09]] A. Mishchenko, R. Brayton, J.-H. R. Jiang, S. Jang. Scalable don't-care-based logic optimization and resynthesis. *ACM/SIGDA International Symposium on Field Programmable Gate Arrays (FPGA)*, pp. 151-160, 2009.
- [[MBR00]] A. Marquardt, V. Betz, J. Rose. Timing-driven placement for FPGAs. *ACM/SIGDA International Symposium on Field Programmable Gate Arrays (FPGA)*, pp. 203-213, 2000.
- [[MC25]] M. O. Myreen, M. Carneiro. GOL in GOL in HOL: Verified Circuits in Conway's Game of Life. *Interactive Theorem Proving (ITP 2025)*, LIPIcs 352, pp. 25:1-25:18, 2025. arXiv:2504.00263.
- [[MCB06]] A. Mishchenko, S. Chatterjee, R. Brayton. DAG-aware AIG rewriting: a fresh look at combinational logic synthesis. *Design Automation Conference (DAC)*, 2006.
- [[MCBE06]] A. Mishchenko, S. Chatterjee, R. Brayton, N. Eén. Improvements to combinational equivalence checking. *IEEE/ACM International Conference on Computer-Aided Design (ICCAD)*, 2006.
- [[MCBJ08]] A. Mishchenko, M. Case, R. Brayton, S. Jang. Scalable and scalably-verifiable sequential synthesis. *IEEE/ACM International Conference on Computer-Aided Design (ICCAD)*, pp. 234-241, 2008.
- [[MCCB07]] A. Mishchenko, S. Cho, S. Chatterjee, R. Brayton. Combinational and sequential mapping with priority cuts. *IEEE/ACM International Conference on Computer-Aided Design (ICCAD)*, pp. 354-361, 2007.
- [[ME95]] L. McMurchie, C. Ebeling. PathFinder: a negotiation-based performance-driven router for FPGAs. *ACM International Symposium on Field-Programmable Gate Arrays (FPGA)*, pp. 111-117, 1995.
- [[NK01]] M. Niemier, P. Kogge. Exploring and exploiting wire-level pipelining in emerging technologies. *Annual International Symposium on Computer Architecture (ISCA)* pp. 166-177, 2001.
- [[Oll03]] N. Ollinger. The Intrinsic Universality Problem of One-Dimensional Cellular Automata. *STACS 2003*, Lecture Notes in Computer Science 2607, Springer, pp. 632-641, 2003.
- [[Oll09]] N. Ollinger. Intrinsically Universal Cellular Automata. *The Complexity of Simple Programs 2008*, EPTCS 1, pp. 199-204, 2009. arXiv:0906.3213.
- [[Par91]] K. K. Parhi. A systematic approach for design of digit-serial signal processing architectures. *IEEE Transactions on Circuits and Systems* 38 (4), pp. 358-375, 1991.
- [[PM91]] K. K. Parhi, D. G. Messerschmitt. Static rate-optimal scheduling of iterative data-flow programs via optimum unfolding. *IEEE Transactions on Computers* 40 (2), pp. 178-195, 1991.
- [[Pod87]] A. S. Podkolzin. On the temporal complexity of Boolean mappings realizations in two-dimensional homogeneous automata. *Fundamentals of Computation Theory (FCT 1987), Lecture Notes in Computer Science 278, Springer* pp. 354-358, 1987.
- [[PP19]] G. Pasandi, M. Pedram. PBMap: a path balancing technology mapping algorithm for single flux quantum logic circuits. *IEEE Transactions on Applied Superconductivity* 29 (4), 2019.
- [[PWB92]] K. K. Parhi, C.-Y. Wang, A. P. Brown. Synthesis of control circuits in folded pipelined DSP architectures. *IEEE Journal of Solid-State Circuits* 27 (1), pp. 29-43, 1992.
- [[RSS24]] F.-X. Reichl, F. Slivovsky, S. Szeider. eSLIM: Circuit minimization with SAT based local improvement. *Theory and Applications of Satisfiability Testing (SAT 2024), LIPIcs, article 23*, 2024.
- [[SBCC04]] E. Sapin, O. Bailleux, J.-J. Chabrier, P. Collet. A New Universal Cellular Automaton Discovered by Evolutionary Algorithms. *GECCO 2004*, Lecture Notes in Computer Science, Springer, pp. 175-187, 2004.
- [[SL06]] A. Solar-Lezama, L. Tancau, R. Bodík, S. Seshia, V. Saraswat. Combinatorial sketching for finite programs. *ASPLOS XII*, ACM, pp. 404-415, 2006.
- [[Snark]] LifeWiki. *Snark.*
- [[SS26]] T. Seufert, C. Scholl. Certified Sequential Sweep Without Unrolling. arXiv:2607.27498, 2026. Also TU Wien Academic Press, DOI 10.34727/2026/isbn.978-3-85448-093-8_51.
- [[STE07]] C. Soviani, O. Tardieu, S. A. Edwards. Optimizing sequential cycles through Shannon decomposition and retiming. *IEEE Transactions on Computer-Aided Design of Integrated Circuits and Systems* 26 (3), pp. 456-467, 2007.
- [[STS20]] F. Sill Torres, P. A. Silva, G. Fontes, M. Walter, J. A. M. Nacif, R. S. Ferreira and others. On the impact of the synchronization constraint and interconnections in quantum-dot cellular automata. *Microprocessors and Microsystems* 76, art. 103109, 2020.
- [[STW18]] F. Sill Torres, M. Walter, R. Wille, D. Große, R. Drechsler. Synchronization of Clocked Field-Coupled Circuits. *IEEE 18th International Conference on Nanotechnology (IEEE-NANO)* pp. 1-5, 2018.
- [[TB93]] H. J. Touati, R. K. Brayton. Computing the initial states of retimed circuits. *IEEE Transactions on Computer-Aided Design of Integrated Circuits and Systems* 12 (1), pp. 157-162, 1993.
- [[TE77]] K. S. Trivedi, M. D. Ercegovac. On-line algorithms for division and multiplication. *IEEE Transactions on Computers* C-26 (7), pp. 681-687, 1977.
- [[Tha70]] J. W. Thatcher. Universality in the von Neumann cellular model. *A. W. Burks (ed.), Essays on Cellular Automata, University of Illinois Press* pp. 132-186, 1970.
- [[The21]] G. Theyssier. The Mirage of Universality in Cellular Automata. arXiv:2112.01090, 2021.
- [[TLRD21]] E. Testa, S.-Y. Lee, H. Riener, G. De Micheli. Algebraic and Boolean optimization methods for AQFP superconducting circuits. *Asia and South Pacific Design Automation Conference (ASP-DAC)*, pp. 779-785, 2021.
- [[TSAD19]] E. Testa, M. Soeken, L. Amarù, G. De Micheli. Reducing the multiplicative complexity in logic networks for cryptography and security applications. *Design Automation Conference (DAC)*, 2019.
- [[vE00]] C. A. J. van Eijk. Sequential equivalence checking based on structural similarities. *IEEE Transactions on Computer-Aided Design of Integrated Circuits and Systems* 19 (7), pp. 814-819, 2000.
- [[VOL06]] V. Vankamamidi, M. Ottavi, F. Lombardi. Clocking and Cell Placement for QCA. *Sixth IEEE Conference on Nanotechnology* 1, pp. 343-346, 2006.
- [[WHW21]] M. Walter, W. Haaswijk, R. Wille, F. S. Torres, R. Drechsler. One-pass Synthesis for Field-coupled Nanocomputing Technologies. *Asia and South Pacific Design Automation Conference* pp. 574-580, 2021.
- [[WMPW03]] N. Weaver, Y. Markovskiy, Y. Patel, J. Wawrzynek. Post-placement C-slow retiming for the Xilinx Virtex FPGA. *ACM/SIGDA International Symposium on Field Programmable Gate Arrays (FPGA)*, pp. 185-194, 2003.
- [[WW22]] M. Walter, R. Wille. Efficient Multi-Path Signal Routing for Field-coupled Nanotechnologies. *ACM International Symposium on Nanoscale Architectures* pp. 1-6, 2022.
- [[WWG18]] M. Walter, R. Wille, D. Große, F. Sill Torres, R. Drechsler. An Exact Method for Design Exploration of Quantum-dot Cellular Automata. *Design, Automation and Test in Europe (DATE)*, 2018.
- [[WWS19]] M. Walter, R. Wille, F. Sill Torres, D. Große, R. Drechsler. fiction: An Open Source Framework for the Design of Field-coupled Nanocomputing Circuits. arXiv:1905.02477, 2019.
- [[WWS19b]] M. Walter, R. Wille, F. S. Torres, D. Große, R. Drechsler. Scalable design for field-coupled nanocomputing circuits. *Asia and South Pacific Design Automation Conference* pp. 197-202, 2019.

[AL91]: https://doi.org/10.1109/iccd.1991.139915
[Avi61]: https://doi.org/10.1109/TEC.1961.5219227
[Ban71]: https://hdl.handle.net/1721.1/149397
[BCKL98]: https://doi.org/10.1109/92.711317
[BKC73]: https://zbmath.org/?q=an:0284.94012
[BLT24]: https://doi.org/10.23919/date58400.2024.10546721
[Car20]: https://nicholas.carlini.com/writing/2020/digital-logic-game-of-life.html
[Car22]: https://nicholas.carlini.com/writing/2022/multiplexing-circuits-game-of-life.html
[CCH07]: https://doi.org/10.1109/tcad.2007.906467
[CCTP08]: https://doi.org/10.1145/1350763.1350768
[CD94]: https://doi.org/10.1109/43.273754
[CDW26]: https://doi.org/10.1145/3748173.3779185
[Chi71]: https://zbmath.org/?q=an:0235.94027
[CMBK07]: https://doi.org/10.1145/1278480.1278631
[DG98]: https://doi.org/10.1109/43.728912
[DWW23]: https://doi.org/10.1145/3611315.3633241
[FFN21]: https://doi.org/10.29292/jics.v16i1.480
[FIC]: https://github.com/cda-tum/fiction
[Fis90]: https://doi.org/10.1109/12.55696
[GSW15]: https://arxiv.org/abs/1504.01434
[HSMD20]: https://doi.org/10.1109/TCAD.2019.2897703
[HWHW25]: https://doi.org/10.1109/nano63165.2025.11113822
[HWW24a]: https://doi.org/10.1109/nano61778.2024.10628808
[HWW24c]: https://doi.org/10.1145/3649329.3663491
[HWW25b]: https://doi.org/10.1109/tcad.2025.3549354
[HWW25c]: https://doi.org/10.1109/lascas64004.2025.10966234
[HWW26]: https://doi.org/10.1109/nano67986.2026.11667543
[KP91]: https://doi.org/10.1515/dma.1991.1.3.229
[KPB90]: https://zbmath.org/?q=an:0717.68074
[LCC16]: https://doi.org/10.1145/2847263.2847267
[LLS]: https://conwaylife.njohnston.ca/wiki/Logic_Life_Search
[LM91]: https://doi.org/10.1109/31.76483
[Loo21]: https://doi.org/10.1145/3437992.3439916
[LS91]: https://doi.org/10.1007/BF01759032
[MBJJ09]: https://doi.org/10.1145/1508128.1508152
[MBR00]: https://doi.org/10.1145/329166.329208
[MC25]: https://doi.org/10.4230/LIPIcs.ITP.2025.25
[MCB06]: https://doi.org/10.1145/1146909.1147048
[MCBE06]: https://doi.org/10.1145/1233501.1233679
[MCBJ08]: https://doi.org/10.1109/ICCAD.2008.4681580
[MCCB07]: https://doi.org/10.1109/ICCAD.2007.4397290
[ME95]: https://doi.org/10.1109/FPGA.1995.242049
[NK01]: https://doi.org/10.1109/isca.2001.937445
[Oll03]: https://doi.org/10.1007/3-540-36494-3_55
[Oll09]: https://doi.org/10.4204/EPTCS.1.19
[Par91]: https://doi.org/10.1109/31.75394
[PM91]: https://doi.org/10.1109/12.73588
[Pod87]: https://doi.org/10.1007/3-540-18740-5_77
[PP19]: https://doi.org/10.1109/TASC.2018.2880343
[PWB92]: https://doi.org/10.1109/4.109555
[RSS24]: https://doi.org/10.4230/LIPIcs.SAT.2024.23
[SBCC04]: https://doi.org/10.1007/978-3-540-24854-5_16
[SL06]: https://doi.org/10.1145/1168857.1168907
[Snark]: https://conwaylife.njohnston.ca/wiki/Snark
[SS26]: https://arxiv.org/abs/2607.27498
[STE07]: https://doi.org/10.1109/TCAD.2006.890583
[STS20]: https://doi.org/10.1016/j.micpro.2020.103109
[STW18]: https://doi.org/10.1109/nano.2018.8626294
[TB93]: https://doi.org/10.1109/43.184852
[TE77]: https://doi.org/10.1109/TC.1977.1674901
[Tha70]: https://zbmath.org/?q=an:0235.02035
[The21]: https://arxiv.org/abs/2112.01090
[TLRD21]: https://doi.org/10.1145/3394885.3431606
[TSAD19]: https://doi.org/10.1145/3316781.3317893
[vE00]: https://doi.org/10.1109/43.851997
[VOL06]: https://doi.org/10.1109/nano.2006.1717097
[WHW21]: https://doi.org/10.1145/3394885.3431607
[WMPW03]: https://doi.org/10.1145/611817.611845
[WW22]: https://doi.org/10.1145/3565478.3572539
[WWG18]: https://doi.org/10.23919/DATE.2018.8342060
[WWS19]: https://arxiv.org/abs/1905.02477
[WWS19b]: https://doi.org/10.1145/3287624.3287705

<!-- how the sources were read that research/literature.md does not list, as recorded on 2026-12-24 -->

@read SL06 parts
@read Snark web page
@read LM91 abstract
@read LCC16 abstract
@read PM91 abstract
@read MCB06 abstract
@read TSAD19 abstract
@read MBJJ09 abstract
@read MCBE06 abstract
@read vE00 abstract
@read CD94 abstract
@read DG98 abstract
@read Fis90 abstract
@read TB93 abstract
@read Par91 abstract
@read PWB92 abstract
@read MBR00 abstract
@read ME95 abstract
@read Avi61 abstract
@read TE77 abstract
