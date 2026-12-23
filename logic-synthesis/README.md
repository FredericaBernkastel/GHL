# logic-synthesis

Logic synthesis in two-dimensional cellular automata of radius 1: from the description of a
circuit to a pattern of cells that computes it. A library, to be used by [GHL-UI](../ui).

**Status.** A stub: the crate holds no code yet. This document states the problem the crate is to
solve. It gives the three conjectures the project starts from, the definitions that make them
precise, what can be said of each today, and the order of work that follows. A statement marked
*Proposition* is argued here in outline, and none has been checked by a proof assistant. A
statement marked *Conjecture* is open.

The components such a pattern can be built of are documented for Hutton32b, each with its ports,
timing and limits measured in GHL, in the
[component basis reference](https://fredericabernkastel.github.io/Hutton32-Computer/component-basis.html).

1. [Setting](#1-setting)
2. [The conjectures](#2-the-conjectures)
3. [Conjecture 1: synthesis](#3-conjecture-1-synthesis)
4. [Conjecture 2: optimisation, correctness, optimality](#4-conjecture-2-optimisation-correctness-optimality)
5. [Conjecture 3: universality](#5-conjecture-3-universality)
6. [Summary](#6-summary)
7. [Programme of work](#7-programme-of-work)
8. [References](#8-references)

## 1. Setting

### 1.1 Rules and their netlist form

A *rule* is a triple $`R=(Q,N,f)`$.

- $`Q=\{0,\dots,n-1\}`$ is the set of *states*. State 0 is the *ground*.
- $`N=(\nu_0,\dots,\nu_{k-1})`$ is the *neighbourhood*, with $`\nu_0=(0,0)`$,
  $`\nu_i\in\{-1,0,1\}^2`$ and $`N=-N`$. The von Neumann neighbourhood has $`k=5`$, the Moore
  neighbourhood $`k=9`$.
- $`f:Q^k\to Q`$ is the *local function*, with $`f(0,\dots,0)=0`$.

A *configuration* is a map $`c:ℤ^2\to Q`$. The rule sends it to the configuration

```math
F(c)(z)=f\bigl(c(z+\nu_0),\dots,c(z+\nu_{k-1})\bigr),\qquad z\in ℤ^2 .
```

One application of $`F`$ is a *generation*. The *distance* $`\mathrm{dist}(z,z')`$ of two cells is
the least number of steps in $`N`$ that lead from one to the other: the Manhattan distance for the
von Neumann neighbourhood, the Chebyshev distance for the Moore neighbourhood.

Let $`B=\lceil\log_2 n\rceil`$, and let a state be written as a word of $`B`$ bits. A *netlist* of
$`R`$ is a Boolean network $`\Phi_R`$ with $`kB`$ inputs and $`B`$ outputs that computes $`f`$ on
these words. [`ruletable2netlist`](../ruletable2netlist) compiles a Golly rule table to such a
network and proves it equal to the table on every neighbourhood, where the neighbourhoods can be
enumerated. For Hutton32b ($`n=32`$, $`B=5`$, von Neumann neighbourhood) the network kept in
[`research/bitslice/compiled`](../research/bitslice/compiled/Hutton32b.netlist) has 353 gates and
is checked on all $`32^5=33\,554\,432`$ neighbourhoods.

### 1.2 A region is a finite-state machine

Let $`D\subset ℤ^2`$ be finite. Its *outer boundary* is $`\partial^{+}D=(D+N)\setminus D`$, and its
*inner boundary* is $`\partial^{-}D=\{z\in D:\ z+N\nsubseteq D\}`$.

**Lemma 1 (locality).** The states of $`D`$ in generation $`t+1`$ are a function of the states of
$`D\cup\partial^{+}D`$ in generation $`t`$. The states of the cells outside $`D`$ in generation
$`t+1`$ depend on $`D`$ only through $`\partial^{-}D`$ in generation $`t`$.

A *pattern* on $`D`$ is a map $`p\in Q^D`$. By Lemma 1 it defines a deterministic finite-state
machine $`ℳ(D,p)`$: its states are $`Q^D`$, its initial state is $`p`$, its input in a generation
is what the rest of the plane shows on $`\partial^{+}D`$, and its output is its state on
$`\partial^{-}D`$. In netlist form $`ℳ(D,p)`$ is a synchronous circuit of $`B\lvert D\rvert`$
flip-flops whose next-state logic is $`\lvert D\rvert`$ copies of $`\Phi_R`$. This is the way in
which the netlist form of a rule turns a question about a pattern into a question about a circuit.

### 1.3 Contracts and their composition

An *environment* of $`D`$ is a sequence $`e=(e_0,e_1,\dots)`$ with $`e_t\in Q^{\partial^{+}D}`$.
The *run* of $`(D,p)`$ against $`e`$ is the sequence of states of $`ℳ(D,p)`$ under the inputs
$`e`$, and $`g_t`$ denotes its state on $`\partial^{-}D`$ in generation $`t`$. By Lemma 1, $`g_t`$
is a function of $`p`$ and of $`e_0,\dots,e_{t-1}`$.

A *contract* for $`D`$ is a pair $`(A,G)`$.

- The *assumption* $`A`$ is a non-empty set of finite sequences over $`Q^{\partial^{+}D}`$, closed
  under prefixes: what the environment may show.
- The *guarantee* $`G`$ is a set of pairs $`(e_0\dots e_{t-1},\ g_0\dots g_t)`$, closed under
  prefixes: what the region shows in answer.

$`(D,p)`$ *satisfies* $`(A,G)`$ if, for every $`t`$ and every $`e_0\dots e_{t-1}\in A`$, the pair
formed with its run lies in $`G`$. Both parts of a contract are safety properties: a violation
shows in some generation.

**Proposition 1 (composition).** Let $`(D_i,p_i)`$ satisfy $`(A_i,G_i)`$ for every $`i`$ of a
family, the regions $`D_i`$ being pairwise disjoint, and let $`D`$ and $`p`$ be their unions. In a
run of $`(D,p)`$ the environment of a component $`i`$ consists of the environment of $`D`$ on
$`\partial^{+}D_i\setminus D`$ and of the inner boundaries of the other components on
$`\partial^{+}D_i\cap D`$. Let $`A`$ be an assumption for $`D`$, and suppose that for every $`t`$:
if the environment of $`D`$ has stayed in $`A`$ through generation $`t-1`$ and every component
has kept its guarantee through generation $`t-1`$, then the environment of every component has
stayed in its assumption through generation $`t-1`$. Then, against every environment in $`A`$,
every component keeps its guarantee in every generation.

*Proof.* By induction on $`t`$. In generation 0 the inner boundary of a component is given by
$`p_i`$, and $`(D_i,p_i)`$ satisfies its contract against the empty sequence. If all guarantees
hold through generation $`t-1`$, the hypothesis places the environment of every component in its
assumption through generation $`t-1`$, and satisfaction gives its guarantee through generation
$`t`$. The step is sound because, by Lemma 1, the inner boundary of a component in generation
$`t`$ does not depend on what the other components show in generation $`t`$. ∎

Proposition 1 is what makes a pattern assembled from checked components correct by construction.
Its hypothesis concerns only components whose boundaries meet.

### 1.4 Signals, specifications, implementations

A *signal convention* is a *period* $`T\ge 1`$ with two distinct words $`w_0,w_1\in Q^T`$. A cell
*carries* the bit stream $`b=(b_0,b_1,\dots)`$ with *phase* $`\varphi`$ if, for every $`j\ge 0`$,
its states in the generations $`\varphi+jT,\dots,\varphi+jT+T-1`$, which form *slot* $`j`$, spell
$`w_{b_j}`$, and its states before generation $`\varphi`$ are those of a stream of zeros. Under
the *pulse convention*, which the circuits of the von Neumann family of rules use,
$`w_0=(q,\dots,q)`$ and $`w_1=(q^{\ast},q,\dots,q)`$ for a quiescent state $`q`$ and its excited
form $`q^{\ast}`$: a 1 is one pulse, in the first generation of its slot.

A *port* of a region $`D`$ is a cell with a convention and a phase, together with the set of
states that a cell reading it may show without acting back on it. An *input port* is a cell of
$`\partial^{+}D`$, read by $`D`$. An *output port* is a cell of $`\partial^{-}D`$, read by one cell
of $`\partial^{+}D`$, its *reader*.

A *specification* is a deterministic Mealy machine $`M`$ with finitely many states, $`m`$ input
bits and $`r`$ output bits; $`⟦M⟧`$ denotes the function it computes from streams of inputs to
streams of outputs. This is the meaning given here to "an IP description in a high-level HDL", an
IP being a reusable circuit block: the description is synthesizable, synchronous and has one
clock, and $`M`$ is the machine obtained by elaborating it to gates and flip-flops with initial
values.

**Definition 1 (implementation).** A pattern $`(D,p)`$ with $`m`$ input ports of phase
$`\varphi`$ and $`r`$ output ports of phase $`\psi`$, all of period $`T`$, *implements* $`M`$ with
period $`T`$ and *latency* $`L=\psi-\varphi`$ if it satisfies the following contract.

- *Assumption.* The input ports carry some bit streams $`x`$. The readers of the output ports
  show states that they are allowed. Every other cell of $`\partial^{+}D`$ stays at the ground.
- *Guarantee.* (i) *Function*: the output ports carry $`⟦M⟧(x)`$. (ii) *Containment*: the rule,
  applied to a cell of $`\partial^{+}D`$ that is neither an input port nor a reader, gives the
  ground in every generation. (iii) *Reading*: the cells of $`D`$ beside an input port show only
  states that its readers are allowed.

Containment is what lets the assumption "stays at the ground" hold in a plane that is otherwise
empty, and what makes two implementations placed apart independent of each other.

### 1.5 A basis

**Definition 2 (basis).** A *component* is a pattern with ports, together with a contract that it
satisfies. A *basis* of a rule is a finite set of components under one pulse convention, with a
*recovery time* $`\tau`$, from which the following can be assembled by Proposition 1 for every
period $`T\ge\tau`$:

- (B1) *wires*: between any two ports that are far enough apart, a wire of every delay
  $`d\ge d_0`$, for a bound $`d_0`$ that depends on their positions; a wire starts empty or with
  pulses in flight that are at least $`T`$ generations apart;
- (B2) the *fan-out* and the *crossing* of wires;
- (B3) *gates* for a set of Boolean functions that is functionally complete together with the
  constant 1, for instance AND and XOR;
- (B4) a *source*, which emits a pulse in every slot.

A basis is *verified* if every satisfaction of a contract and every hypothesis of Proposition 1
that it relies on has a proof that a machine has checked.

Two remarks on the list. A component that is still while no pulse arrives maps streams of zeros
to streams of zeros, so negation needs (B4). Where a pulse advances one cell a generation, all
wires between two given cells have delays of one parity, and (B1) then asks for one element that
shifts the parity.

## 2. The conjectures

> **Conjecture 1 (synthesis).** Given the description of an IP in any high-level HDL, a
> Turing-complete rule of radius 1 in netlist form, and a set of constraints, a pattern that
> implements the IP in the rule can be synthesised.

> **Conjecture 2 (optimisation and proof).** The synthesised pattern can be optimised, its
> correctness can be formally proved, and its optimality can be formally proved. The netlist form
> of the rule makes this possible, by a process similar to that of `ruletable2netlist`.

> **Conjecture 3 (universality).** Given a rule in netlist form, its Turing-completeness can be
> proved automatically.

The observation behind Conjecture 2: the circuits of `component-basis.rle` were made by hand and
use 16 to 24 of the 32 states of Hutton32b, whereas a synthesiser can consider every state and
every transition of the rule. The figure is an estimate; step 1 of Section 7 measures it.

Sections 3 to 5 take the conjectures in turn, and Section 6 collects the result.

## 3. Conjecture 1: synthesis

### 3.1 The hypothesis

Turing-completeness is not the property that synthesis uses, for three reasons.

- A specification is a finite machine. Implementing it needs no store without bound, and such a
  store is what separates Turing universality from the ability to compute with gates.
  [[GSW15]] draw this line for the rule they study: its gates are shown, and the memory that
  universality in the Turing sense requires is left to later work.
- For cellular automata Turing universality lacks a formal definition that is precise and
  general [[Oll09]]. Whichever definition is taken, it asserts that computations can be encoded
  in configurations, and it says nothing of ports, of a period or of a latency.
- The property that is used is known as Boolean circuit universality [[Oll09]] or logic
  universality [[GSW15]]: wires, gates, fan-out, crossing and clocks can be embedded in the rule.
  Definition 2 states it as the existence of a basis.

### 3.2 Synthesis from a basis

**Proposition 2.** If a rule has a basis, every specification has an implementation assembled
from the components of the basis, for some period and some latency.

*Proof (outline).* Write $`M`$ as a netlist over the gates of (B3): a directed graph whose nodes
$`v`$ are gates, fan-outs, sources and ports, each with a latency $`g_v`$, and whose edges
$`e=(u\to v)`$ carry $`r_e\ge 0`$ flip-flops, the edges with $`r_e=0`$ forming no cycle. Give
every node a *potential* $`a_v`$, the generation in which slot 0 of its output begins. Slot $`j`$
of $`u`$ has to reach $`v`$ as its slot $`j+r_e`$, and it does so exactly if the wire of $`e`$ has
the delay

```math
d_e = a_v-a_u-g_v+r_e\,T .
```

Place the components far apart. Choose the potentials increasing along the edges without
flip-flops, so that $`d_e\ge d_0`$ on these edges. Then choose $`T\ge\tau`$ so large that
$`d_e\ge d_0`$ on the other edges as well, and that no potential exceeds $`T`$. (B1) supplies
every wire, (B2) the crossings where routes meet, and (B4) the constant. The initial value of a
flip-flop is a pulse placed on its wire. Every hypothesis of Proposition 1 holds by Definition 2,
and the guarantees of the components compose to those of Definition 1. ∎

Two consequences of the equation hold for every layout, and not only for the one of this proof.
Summed around a cycle $`C`$ of the netlist it gives the first line below: the delay around a loop
is the period times the number of flip-flops on it. A wire is at least as long as the distance
$`\ell_e`$ of its ends, so the second line follows: the period is bounded below by the maximum
cycle ratio of the layout.

```math
\begin{aligned}
\sum_{e=(u\to v)\in C}\bigl(d_e+g_v\bigr) &= T\sum_{e\in C}r_e \cr
T &\ge \max_{C}\ \frac{\sum_{e=(u\to v)\in C}\bigl(\ell_e+g_v\bigr)}{\sum_{e\in C}r_e}
\end{aligned}
```

Timing is thus a system of difference constraints on the potentials, of the kind that retiming
solves [[LS91]], with the roles changed. In retiming the flip-flops are moved and the wires cost
nothing. Here the wires are the flip-flops, a wire of delay $`d`$ holding about $`d/T`$ bits in
flight, and the lengths of the wires are the unknowns. The wires of 47 and 46 generations that
lead from the upper row of half adders of the reference's serial adder back to its lower row are
a solution of this system, found by hand.

### 3.3 Constraints

**Proposition 3 (bounded constraints).** Fix a rule, a specification $`M`$, a finite region
$`D_{\max}`$, the ports with their conventions, and bounds on the period and on the latency.
Whether some pattern inside $`D_{\max}`$ implements $`M`$ within these bounds is decidable, and so
is the least value of any computable cost over the patterns that do.

*Proof.* There are finitely many candidates $`(D,p,T,L)`$. For each of them Definition 1 is a
safety property of a finite-state system, composed of $`ℳ(D,p)`$, of a generator of all input
streams, of $`M`$ and of a comparator. It is decided by exploring the reachable states. ∎

The proposition is not a method: a region $`D`$ carries $`\lvert Q\rvert^{\lvert D\rvert}`$
patterns. It fixes what a set of constraints means. A request that cannot be met has a proof that
it cannot be met, which is more than a search that gives up.

### 3.4 Scope

- *Language.* "Any high-level HDL" is read as any language whose synthesizable synchronous part
  elaborates to gates and flip-flops. The input of this crate is such a netlist. A front end is a
  separate tool; for the models of the reference it is the Spade compiler, through Verilog.
  Several clocks, asynchronous resets, latches and tri-state buses are outside Definition 1
  unless they are first lowered to a machine with one clock.
- *What remains open.* Proposition 2 is an argument of existence. Conjecture 1 holds for
  Hutton32b once its basis is verified (Section 5.4). It is of use only with an algorithm whose
  layouts are small and whose periods are short: placement, routing with exact delays, and the
  choice of $`T`$.
- *Nearest work.* [[MC25]] build, in the HOL4 proof assistant, a verified compiler that turns a
  configuration of the Game of Life into a tiling of logic gates, themselves patterns of Life,
  that simulates it. The gates are specified by symbolic simulation of the rule and composed
  with the delays of the signals taken into account. The circuit in that work is one fixed
  machine; Conjecture 1 asks for the same guarantee for a circuit that is given as input.
  [[Car20]], whose gates [[MC25]] start from, compiles circuits drawn in a logic simulator to
  patterns of Life, without proofs.

## 4. Conjecture 2: optimisation, correctness, optimality

### 4.1 Correctness

**Proposition 4 (correctness as an invariant).** Let $`\Pi`$ be the synchronous circuit made of
$`ℳ(D,p)`$ in netlist form, of free inputs for the bit streams and for the readers, of a counter
modulo $`T`$, of a netlist of $`M`$, and of a comparator, delayed by $`L`$, that raises an error
bit when a clause of Definition 1 is violated. Then $`(D,p)`$ implements $`M`$ with period $`T`$
and latency $`L`$ if and only if the error bit is never raised.

Three consequences.

- *Decidability and the form of a proof.* The question is decided by any method for the safety of
  sequential circuits. A proof is an inductive invariant: a predicate on the flip-flops of
  $`\Pi`$ that holds at the start, is preserved by a generation and excludes the error. Each of
  the three is the unsatisfiability of a propositional formula, and its refutation can be
  recorded and checked again by an independent program.
- *The part of the netlist form.* It sets the size of these formulas. One generation of the
  region is $`\lvert D\rvert`$ copies of $`\Phi_R`$, 353 gates a cell for Hutton32b, where the
  expanded table has $`32^5`$ rows a cell.
- *Two cases without a search for an invariant.* A component that is *still*, that is, back in
  its pattern $`p`$ at the end of every slot whatever its inputs, is checked by evaluating one
  slot on each of its $`2^m`$ input words. A pattern assembled from checked components is correct
  by Proposition 1; only the hypotheses of that proposition and the timing equation of
  Section 3.2 remain to be checked.

On the process "similar to that of `ruletable2netlist`": that program replaces a network by a
smaller one and proves the two equal on every neighbourhood before it keeps the replacement. The
discipline carries over: replace a pattern, prove its contract again, then keep it. One thing
does not carry over. A neighbourhood is a point of a finite set that can be enumerated, and the
input of a pattern is a stream. Except for still components the proof is an induction over the
generations, not an enumeration.

### 4.2 Cost

A *cost* is a function of an implementation. The natural ones are the number of cells
$`\lvert D\rvert`$ or the area of the bounding box, the period $`T`$, whose reciprocal is the
throughput, and the latency $`L`$. They trade against one another: in the exact layouts of
[[WWG18]] the constraint that signals arrive together costs area, and dropping it costs
throughput. An optimisation is therefore stated for one cost under bounds on the others.

### 4.3 Optimality

**Definition 3.** An implementation is *optimal* for a cost and a set $`S`$ of candidates if no
implementation in $`S`$ costs less.

A proof of optimality consists of a proof of correctness and of a refutation of every cheaper
candidate. `ruletable2netlist` gives no example of the second part: its optimiser is a local
search, and its 353 gates are the best found, not a minimum. By Proposition 3 optimality is
decidable whenever $`S`$ is finite. What can be done in practice depends on $`S`$.

- *(S1) Layouts of the components of a basis on a bounded grid.* Placement, routing and the
  timing equation are written as constraints and given to a solver, for grids of increasing
  size. The first grid that has a solution is minimal, and the refutations for the smaller grids
  are the proof. [[WWG18]] do this for quantum-dot cellular automata with an SMT solver; the
  largest circuit they report, a 4:1 multiplexer, took 5131 s. The software is `fiction`
  [[WWS19]].
- *(S2) All patterns on a region $`D`$.* This is the set that the observation of Section 2
  points at: every state and every transition. It has $`\lvert Q\rvert^{\lvert D\rvert}`$
  elements, for Hutton32b $`32^{9}\approx 3.5\cdot 10^{13}`$ on 3 × 3 cells and
  $`32^{16}\approx 1.2\cdot 10^{24}`$ on 4 × 4 cells. The question, whether a pattern exists
  that is right for every input, has one alternation of quantifiers, the case for which
  counterexample-guided inductive synthesis was introduced [[SL06]]: a solver proposes a
  pattern that is right on the inputs collected so far, over copies of $`\Phi_R`$; Proposition 4
  checks it on all inputs; a counterexample joins the collection. This is within reach for
  primitives, such as a corner, a crossing, a gate or a latch, and every primitive found
  enlarges the basis of (S1). Parts of circuits have been found by search in the Game of Life:
  the Snark, a stable reflector, by the program Bellman [[Snark]]; Logic Life Search reduces the
  search for a pattern to satisfiability [[LLS]].
- *(S3) A whole IP.* Decidable by Proposition 3, and out of reach. What can be stated is the gap
  between the best implementation found and a lower bound.

**Proposition 5 (lower bounds).** Let $`(D,p)`$ implement $`M`$ with period $`T`$ and latency
$`L\ge 0`$ under the pulse convention.

- (a) *Causality.* If changing the bit of the input port $`\iota`$ in slot $`j`$, and nothing
  else, changes the bit of the output port $`o`$ in slot $`j+s`$, the first line below holds.
- (b) *Counting.* If $`M`$ has $`\lvert M\rvert`$ states, all of them reachable and no two of
  them equivalent, the second line holds.

```math
\begin{aligned}
L+sT &\ge \mathrm{dist}(\iota,o) \cr
\lvert D\rvert &\ge \log_{\lvert Q\rvert}\lvert M\rvert
\end{aligned}
```

*Proof.* (a) The two runs differ first at $`\iota`$, in generation $`\varphi+jT`$. By Lemma 1 a
difference spreads by one step of $`N`$ a generation. The outputs differ at $`o`$ in generation
$`\psi+(j+s)T`$. (b) Two input histories of equal length that lead $`M`$ to different states
leave the region in different states, since all later outputs would otherwise agree; and a
region has $`\lvert Q\rvert^{\lvert D\rvert}`$ states. ∎

Both bounds are weak. Bound (b) is logarithmic in the number of states of $`M`$: a cell of
Hutton32b holds five bits. They show what a claim of optimality for a whole IP is measured
against. Optimal components do not compose to an optimal circuit, so (S1) and (S2) give
optimality for their own sets of candidates and for nothing larger.

## 5. Conjecture 3: universality

### 5.1 No decision procedure

A cellular automaton is *intrinsically universal* if it simulates every cellular automaton of its
dimension, a block of its cells standing for one cell of the other. This property is undecidable:
no algorithm takes a rule and answers whether it holds. The result was proved for one-dimensional
automata [[Oll03]] and is Theorem 3 of [[Oll09]]. For Turing universality the obstacle comes
earlier, with the definition that is lacking (Section 3.1).

A procedure in the sense of Conjecture 3 can therefore be a semi-decision at most: it may end
with a proof, and it cannot be required to end with a refutation. [[Oll09]] notes the positive
half for intrinsic universality itself: the property is recursively enumerable, since it is
enough to exhibit a simulation of one fixed universal automaton.

### 5.2 Certificates

**Definition 4.** A *certificate* for a rule is a basis whose contracts are given by finite
automata, together with the finite list of statements from which (B1) to (B4) follow by
Proposition 1: that every component satisfies its contract, and that every pair of components
that may abut meets the hypothesis of that proposition.

**Proposition 6.** (a) Whether a certificate is valid is decidable. (b) The rules that have a
certificate are recursively enumerable. (c) A rule that has a certificate implements every
specification.

*Proof.* (a) Every statement of the list is a safety property of a finite-state system.
(b) Enumerate the candidates and apply (a). (c) Proposition 2. ∎

### 5.3 What a certificate proves

- *Circuit universality*, by Proposition 6 (c).
- *Intrinsic universality*, by the classical construction: a block of cells computes the local
  function of another automaton, and copies of the block, wired to their neighbours, tile the
  plane. Banks obtained small universal rules in two dimensions in this way [[Ban71]], and in two
  dimensions [[Oll09]] identifies intrinsic universality with Boolean circuit universality. The
  construction has not been written out for Definition 2. [[MC25]] carry it out, with proofs,
  for the Game of Life simulating itself.
- *Turing universality on infinite configurations*, which intrinsic universality implies; the
  converse is false [[Oll09]]. Under such a simulation a finite configuration of the simulated
  automaton becomes an ultimately periodic configuration of the simulating rule [[Oll09]].
- *Not Turing universality from a finite pattern on the ground.* Finitely many components on
  finite regions form a finite machine. A store without bound needs one more mechanism, by which
  the pattern extends itself: the construction of new cells, in the rules of the von Neumann
  family. Its contract is over a region that grows. Its proof is an induction on the size of the
  store, and lies outside the finite checks of Proposition 6.

### 5.4 Hutton32b

For Hutton32b no search is needed: the sheet `component-basis.rle` holds the candidates. At the
time of writing the reference documents 52 of its circuits, with ports, timing and limits
measured in GHL in 429 experiments, and gives 51 of them a model in Spade that is compiled and
run against the same experiments. This is evidence by test. A certificate asks for more:
contracts as automata in place of prose and tables, proofs in place of experiments, and the
statements about components that abut. None of these has been written down yet.

### 5.5 The search

For a rule without a known basis Conjecture 3 asks for the search itself. Two kinds of precedent
exist. [[SBCC04]] found a rule other than the Game of Life by an evolutionary search, and showed
it universal by implementing logic circuits and a simulation of Life in it: the search was over
rules, and the demonstration was a construction. In the Game of Life single parts have been
found by programs (Section 4.3). In the literature consulted for this document no procedure was
found that takes one given rule and returns a basis without guidance. Whether (S2), run for the
components that Definition 2 lists, is such a procedure for rules of the size of Hutton32b is
open.

## 6. Summary

| | As stated | What holds | Open |
|---|---|---|---|
| 1 | Synthesis in a Turing-complete rule | Proposition 2: a basis suffices, and Turing-completeness is not used. Proposition 3: bounded constraints are decidable. | A verified basis of Hutton32b. An algorithm with usable area and period. |
| 2 | Optimise, prove correct, prove optimal | Proposition 4: correctness is an invariant of a circuit built of rule netlists. Optimality is relative to a cost and a set of candidates, and decidable when the set is finite. | Methods that reach beyond primitives. Lower bounds tighter than Proposition 5. |
| 3 | Prove Turing-completeness automatically | Intrinsic universality has no decision procedure. Proposition 6: a certificate is checkable, and the rules that have one are enumerable. | The search for a basis. The store without bound. |

The three conjectures share one object: a basis whose contracts a machine has checked.
Conjecture 1 composes it, Conjecture 2 proves patterns against it and searches below it, and
Conjecture 3 asks to find it.

## 7. Programme of work

The order below is proposed. Each step gives a result that stands without the later ones.

1. **Census.** Over the experiments of the reference, record the set of states and the set of
   neighbourhoods, the rows of the expanded table, that occur. The result is the measured form
   of the observation of Section 2, and its complement: the transitions that no hand-made
   circuit uses.
2. **Contracts.** Give every documented circuit a contract in the sense of Section 1: region,
   ports, convention, period, latency, and its model as the specification. The result is the
   data type of this crate, and the tables of the reference in a form that a program reads.
3. **Checker.** Decide Proposition 4 on the netlist of the rule, by evaluation for still
   components and by induction otherwise, and decide the hypothesis of Proposition 1 for
   components that abut. The result is the reference proved where it is now tested, and the
   certificate of Section 5.2 for Hutton32b.
4. **Composer.** From a netlist to a layout of components with wires of exact delay, as in
   Proposition 2, under bounds on area, period and latency. The first target is the serial adder
   of the reference, built from its Spade model and compared with the pattern made by hand.
5. **Search below the basis.** (S2) for primitives, with proofs of optimality on small regions.
6. **Search for a basis** in other rules (Section 5.5).

## 8. References

The bibliographic data were checked on 2026-12-24 against the records of arXiv, Crossref and
DataCite. [[WWG18]] was read in full; [[MC25]], [[Oll09]], [[GSW15]] and [[Car20]] in the parts
cited; the others in their abstracts or records, [[Oll03]] also through [[Oll09]].

- [[Ban71]] E. R. Banks. *Information Processing and Transmission in Cellular Automata.* PhD
  thesis, Massachusetts Institute of Technology, 1971. Project MAC report MAC TR-81.
- [[Car20]] N. Carlini. *Digital Logic Gates on Conway's Game of Life, Part 1.* 2020.
- [[GSW15]] J. M. Gómez Soto, A. Wuensche. The X-rule: universal computation in a non-isotropic
  Life-like Cellular Automaton. *Journal of Cellular Automata* 10 (3-4), 2015. arXiv:1504.01434.
- [[LLS]] LifeWiki. *Logic Life Search.*
- [[LS91]] C. E. Leiserson, J. B. Saxe. Retiming synchronous circuitry. *Algorithmica* 6,
  pp. 5-35, 1991.
- [[MC25]] M. O. Myreen, M. Carneiro. GOL in GOL in HOL: Verified Circuits in Conway's Game of
  Life. *16th International Conference on Interactive Theorem Proving (ITP 2025)*, LIPIcs 352,
  pp. 25:1-25:18, 2025. arXiv:2504.00263.
- [[Oll03]] N. Ollinger. The Intrinsic Universality Problem of One-Dimensional Cellular
  Automata. *STACS 2003*, Lecture Notes in Computer Science, Springer, pp. 632-641, 2003.
- [[Oll09]] N. Ollinger. Intrinsically Universal Cellular Automata. *The Complexity of Simple
  Programs 2008*, EPTCS 1, pp. 199-204, 2009. arXiv:0906.3213.
- [[SBCC04]] E. Sapin, O. Bailleux, J.-J. Chabrier, P. Collet. A New Universal Cellular
  Automaton Discovered by Evolutionary Algorithms. *GECCO 2004*, Lecture Notes in Computer
  Science, Springer, pp. 175-187, 2004.
- [[SL06]] A. Solar-Lezama, L. Tancau, R. Bodík, S. Seshia, V. Saraswat. Combinatorial sketching
  for finite programs. *ASPLOS XII*, ACM, pp. 404-415, 2006.
- [[Snark]] LifeWiki. *Snark.*
- [[WWG18]] M. Walter, R. Wille, D. Große, F. Sill Torres, R. Drechsler. An Exact Method for
  Design Exploration of Quantum-dot Cellular Automata. *Design, Automation and Test in Europe
  (DATE)*, 2018.
- [[WWS19]] M. Walter, R. Wille, F. Sill Torres, D. Große, R. Drechsler. fiction: An Open Source
  Framework for the Design of Field-coupled Nanocomputing Circuits. arXiv:1905.02477, 2019.

[Ban71]: https://dspace.mit.edu/handle/1721.1/149397
[Car20]: https://nicholas.carlini.com/writing/2020/digital-logic-game-of-life.html
[GSW15]: https://arxiv.org/abs/1504.01434
[LLS]: https://conwaylife.njohnston.ca/wiki/Logic_Life_Search
[LS91]: https://doi.org/10.1007/BF01759032
[MC25]: https://doi.org/10.4230/LIPIcs.ITP.2025.25
[Oll03]: https://doi.org/10.1007/3-540-36494-3_55
[Oll09]: https://doi.org/10.4204/EPTCS.1.19
[SBCC04]: https://doi.org/10.1007/978-3-540-24854-5_16
[SL06]: https://doi.org/10.1145/1168857.1168907
[Snark]: https://conwaylife.njohnston.ca/wiki/Snark
[WWG18]: https://doi.org/10.23919/DATE.2018.8342060
[WWS19]: https://arxiv.org/abs/1905.02477
