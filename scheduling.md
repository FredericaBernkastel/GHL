# GHL: race scheduling and memo reclaim, defined

This document defines the two algorithms that decide how fast a universe runs once its engines
exist: which engine advances the universe and when another one is tried (the race), and when
the recursion's memo gives memory back and what it keeps (the reclaim). The code follows the
definitions one to one, in one module: `ghl/src/race.rs` (the schedule, the trials, the
recursion's flight and its steps, the reclaim in flight); the section numbers below are cited
there in brackets. Measurements that led here: `research/logs/2026-12-11/bench-ui`.

The definitions hold for a universe that is driven in strides: a session (`ghl::live`),
`Universe::step_for`, `Universe::step_within`, `Universe::advance`. The one blocking call
`Universe::step(n)` keeps its own race (every engine at once, the first to finish), which has
no frames to serve; it shares the reclaim's rule (section 6).

## 1. Model

**Universe.** A rule and a state σ(g) for every generation g. Every engine computes the same
σ: a change of engine never changes the state, only where it is held.

**Engines.** E = {R, C, D}.

| | engine | advances by | time of n generations |
|---|---|---|---|
| R | the recursion (memoized quadtree, host) | one step of 2^k generations, which cannot be split | τ(σ, k), anything from constant to ∝ 2^k |
| C | plain cells on the host (tiles or events) | single generations | ∝ n |
| D | plain cells on the device (shared-tile kernel) | dispatches of at least 16 generations | ∝ n, plus a latency per dispatch |

C and D are *linear*: their seconds per generation do not depend on the stride's length. R's
do: its *pace* at step k is π(k) = τ(k) / 2^k.

Each engine can take the state as a list of 64×64 blocks and give it as one, where the state
fits the engine (C: a quarter of the memory limit; D: the grid a device keeps; R: always). A
state of more than 2^16 live blocks is not copied for a trial.

**Threads.** The universe's thread S takes commands, cuts frames, and runs the strides of a
linear engine. An engine that is *out* runs on a thread of its own: R and C at normal priority, below S
and the frames, which are raised, whether king or challenger; below normal they got no core beside a
program that keeps them all busy, and an engine without one can neither win nor lead; D above normal, as it computes next to nothing and is in calls of
the graphics interface most of the time, whose locks the frames need as well.

**Target.** A run has a target generation G: 2^62 at full speed, g + n for a step of n
generations or a paced tick.

**Objective.** At every moment, the greatest generation reached, under three conditions:

1. *exactness*: the universe's state is σ(g) for its generation g at all times;
2. *service*: a command is taken, and a frame of the current state cut, within one frame
   interval δ of its arrival, whatever the engines are doing;
3. *memory*: the recursion's memo holds at most L bytes (the host memory limit), the rebuild
   of a reclaim included.

There is no bound on how long the generation may stand still. Property P4 below gives the one
that follows from the rules.

## 2. The schedule

The schedule is the tuple (κ, trial, due, T):

* the **king** κ ∈ E holds σ(g), g the universe's generation, and is the only engine that
  advances the universe. After a load, an edit or a rewind the state lies in the quadtree and
  κ = R. κ is not stored: it is whoever holds the state (plain cells, the device's grid, else
  the quadtree);
* at most one **trial** (x, f, t₀): a challenger x ≠ κ that took a copy of σ(f) at time t₀ and
  runs from it on its own thread;
* for every engine e, the earliest time due(e) of its next trial and that trial's length T(e).

Where the engines run:

* a linear king runs on S, in strides that fill the frame's budget β (section 4);
* a king R *flies* in a run within a time budget (`step_for`, `step_within`): it is out, takes
  steps of its own choosing (section 5), and S only reads where it stands (section 7). In a
  stride of a given length (`advance(n)`: a paced session) it runs on S, the stride being its
  step;
* a challenger is always out. It runs up to the *aim*: the end of the stride in progress in
  `advance`, the run's target G otherwise.

## 3. The race

**Start of a trial.** No trial is in progress, every engine of an earlier one is home, the
configuration fixes no engine, and for some engine e ≠ κ: now ≥ due(e), the universe has the
engine, the caller lets it race, and at least 64 generations are left to the aim. Among
several the earliest due is taken (C before D before R among equals: the cheapest to ask
first). The copy of σ(f) is made without stopping the king:

* from plain cells on S, at memory speed (one copy of their tiles into a buffer kept from the
  last copy);
* from the device by a read-back that S polls between strides;
* from the quadtree by R's own thread at its next landing when it flies; on S when R is home,
  if the copy takes no more than two slices of 1 ms.

**The copy of a king in flight.** A walk of the quadtree reads every live block of 64×64 cells
from all over the memo: 50 µs a block of a memo of a gigabyte, seconds for a universe of 2^15
blocks, and all of it the king's time. Four rules bound it.

1. *Asked once, made once.* The trial leaves its ask with the flight; the flight makes the copy
   at its next landing and keeps it until the trial takes it, whether the flight is out or came
   home in between. (A copy that was dropped and asked for again every time the flight left
   cost a king that comes home every frame the copy's time over and over.)
2. *The box first.* The ask says what the challenger takes: the events a box of 2^24 cells with
   their margin, the device a dense grid of what a run of strides keeps there, every engine at
   most B_max blocks. The flight finds the box of the live cells along the quadtree's edges,
   in tens of microseconds, and makes no copy of a state the challenger does not take.
3. *A block once.* A block that is the same node of the quadtree as one copied before is
   copied from that one, not walked again.
4. *The universe does not wait for it.* The walk ends when the universe wants the engine (a
   command, an interrupt); the copy then counts as not made.

**A trial that does not come about.** A trial can end before the challenger runs, for one of
two reasons, and they rest differently.

* *Refused*: the challenger does not take a state of this size (its box, its blocks, its
  memory: rule 2, B_max, or its own load). A state an engine does not take now is seldom one
  it takes a moment later. With c the time the copy took the king's thread (0 where none was
  made) and j the number of e's refusals in a row,

    due(e) ← now + 2^(min(j, 6) − 1) · m(e) · max(c, T₀),  T(e) ← min(2 T(e), T_max).

* *Missed*: the moment did not allow it (no engine at hand, no copy in time, a walk the
  universe did not wait for, an odd generation of an alternating rule). It rests as a trial
  that was lost at once, due(e) ← now + max(m(e) · max(c, T₀), T₀): the recursion, which does
  not rest (below), waits T₀ all the same, so that the moment can pass.

In both cases no trial of e begins before paid(e) = now + 2^(min(j, 6) − 1) · m · c (j = 1 for a
trial that was missed), whatever else makes it due (a change of content, below). A trial in
which the challenger ran sets j to 0; one that failed before its first judgement counts as run
(a challenger on the device that outruns its grid in 5 ms was refused nothing). So a challenger
that cannot take the king's state costs the king a look at the box every 2, 4, …, 64 s, and one
whose copy was made in vain costs a ninth of the king's time at the most.

**Alternating rules.** The recursion steps a rule that alternates (B0) from even generations
only. A linear king therefore stands on even generations between its strides: where a stride
ends on an odd one, the next is one generation long. Without this a king that once stood on
an odd generation stays on odd ones (its strides are powers of two), and the recursion is never
tried again (b026s1-unidimensional-spaceships.rle: 28 187 trials in a minute, none held).

**Standing and rate.** a_x(t) is the generation the challenger stands at, a_κ(t) the king's:
its generation after its last stride, for a king in flight the generation of its last landing
(a step in progress counts for nothing until it lands). b_x(t) and b_κ(t) are the times the two
*ran* since the copy: the challenger's includes taking the copy into its own structures (its
handicap), the king's its strides (in flight: its steps). The rates and the *lead* are

  r_x = (a_x − f) / b_x,  r_κ = (a_κ − f) / b_κ,  λ = r_x / r_κ.

A king in flight that has not landed since the copy is credited the pace of its last finished
step, so that no challenger wins for the king being in the middle of a step. In the middle of one of
2^k generations, begun e ago, its rate is no more than it would be if the step landed now,
(a_κ − f + 2^k) / (b_κ + e).

**Judgement.** The trial is judged where the king's standing is exact: after every stride of a
linear king, after every landing of a king in flight and in the middle of its steps by the bound
above, and when the trial's time is over.

* **Won** when a_x ≥ a_κ and the challenger is ahead by the lead Λ(x) of the king's time: by now it
  made what the king makes in b_x + Λ, that is λ ≥ 1 + Λ / b_x. For a linear engine Λ is μ b_x, and
  before the trial's time is over μ T₀ (31 ms) at the least; for R it is μ b_x and T₀ (250 ms) at the
  least, over or not. The challenger becomes king where it stands: g ← a_x, the old king's state is
  dropped (a king in flight gives its step up). due(old king) ← now + m(old king) · max(t, T₀) with t
  the trial's length so far and m(e) the engine's *rest* (below), T(old king) ← T₀, T(x) ← T₀,
  but T(R) stays whoever is king in between: a leap is found in long trials.
  (Over a few milliseconds a rate is mostly chance, or a moment's content: with λ ≥ 1 + μ alone the
  recursion won trials of 8 s against D after 2 ms, 14 runs of 51 of `32x32 movie.mc`, 2026-12-23.
  R asks for more because its pace is that of content its memo knows. With the lead of a linear
  engine it went on winning over D, by 35 to 180 ms, at round generations; then came to a step it
  did not know and stood on it for up to 12 s, and two runs of five did not leap within 100 s,
  their long trials cut by those wins, 2026-12-24. A leap is seconds ahead within milliseconds, and
  until then R loses nothing as challenger: it climbs on, and the king runs beside it.)
* **A win that does not hold.** The old king o had the pace r_o in that trial, which is kept while o
  rests for it, and stood at a_o when it lost. With b the time the new king ran since, a step in
  progress included, o would by now stand at a_o + r_o b. Once that is past the generation the new
  king stands at, it has lost what it won by: due(o) ← the time of the win, a trial of the third
  engine ends as lost, and o's begins, for whose copy a step the king is in is set aside (below). In
  that trial a king that has not landed since the copy has the pace it made since it won. This happens
  once a win. If o does win the state back, the king's own trial was lost after all: its next is twice
  as long as that one was.
* **A king that stands.** However right R is to be king, a step of its flight stands the picture still
  until it lands. Once one has lasted S = 250 ms (and eight times what the last copy took), the
  device D is given the state: a trial in progress ends as lost, the step is *set aside* (left where
  it is, the copy made of the state it began at, 2 ms for 336 blocks, and taken again from what it
  memoized), and D is king as soon as it has made a generation from the copy, whatever its pace. R
  does not come home: it goes on with its step as D's challenger from the copy's generation, and has
  the state again when it lands ahead by its lead. A trial of R's in the middle of a step of 2^k that
  would win it if the step landed now is not over with its length, for 4 T_max at the most. If R lands
  before D is there, D's trial is one as any other. If D does not take the state (its box, a failure),
  it is asked again only once due(D) has come.
  (R won over D 2.4 M generations ahead, at 10.4 M of `32x32 movie.mc`, went on to 52.3 M, and took
  a step of 2^24 there for 14 s, at eight times D's pace: right, and a picture that stood for 14 s;
  2026-12-24. Until 2026-12-18 R won no trial before it leapt, for a fault in how its time was
  counted, and D ran beside it all the while: that is what this keeps, on purpose.)
* **The old king R goes on**, so, whenever an engine wins the state from it in flight and the step it
  is in would win the state back if it landed now. Else it comes home, and its next trial begins from
  a copy of the new king's state: a soup that grinds it down at the start has come to rest where the
  new king stands. (Going on from the start in every case, R leapt from a soup of 512² at 0.32 s and
  not at 0.09.)
* **Lost** when T(x) has passed since the challenger began to run and it has not won, when it
  has not taken the copy T(x) + 2 s after it was given it (the wait for the king's landing is
  not the challenger's time), or when it failed (the state outgrew it, an error). due(x) ← now
  + m(x) · max(t, c, T₀) and T(x) ← min(2 T(x), T_max), with c the copy's time on the king's
  thread as above. (A challenger that never ran, having failed to take the copy for its size,
  rests as one that was refused.)
* A linear challenger with λ < 1/2 at T(x)/2 has lost already. R is not judged early: its
  steps double.
* **A challenger that can go no further stands.** D runs on a grid with room for a few thousand
  generations; a state that spreads uses that room up in milliseconds. D then stops where it
  is, and its trial is judged at the king's next standing as if its time were over: won under
  the condition above, lost otherwise. It does not fail: a challenger that gave itself up there
  lost whenever its 5 ms ended before the king's stride did, 27 times as fast as the king or
  not (b026s1-unidimensional-spaceships.rle, five runs of five). As king it gets the grid a
  king gets.
* **A challenger that failed while it was being made king** keeps its engine: the king stays,
  the trial is lost, and the engine is there for the next one.
* **A recursion that still gets better goes on.** When T(R) has passed, R's trial goes on while
  its home pace last got better (section 5) in the second half of the time it has run, for
  4 T_max at the most. A trial that ends on a plateau never learns what lies past it; one that
  climbs is not cut off for the plateau's length.
* **First to finish.** A challenger that stands at or past the end of the king's stride in
  progress ends that stride (it raises the universe's interrupt) once the king has run
  b_x + Λ since the copy: the judgement that follows finds it won.

A challenger faster by less than μ never wins, which is what keeps two engines of one pace
from taking turns.

**Change of content.** The king's pace is followed per stride length. When four strides in a
row of the pace's own length run more than twice as fast or twice as slow as strides of their
length did (a king in flight: two steps in a row at the length it stays at), every due(e) is
brought to now and every T(e) back to T₀, at most once a second; paid(e) stays. `Universe::race_soon`
does the same for a front end that changes the strides' length.

**A race that is asked for** (`Universe::race_again`) is no trial but a *duel*: every engine that
takes the state runs one stride of 2^k generations from σ(g), all side by side, and the first to
finish it holds σ(g + 2^k) and is king. R gets no start before D in it, as it does in a bulk run.
In `advance` the stride is the caller's. In a run within a time budget, at full speed and in a
run of steps alike, it is the first stride of the next call: a trial in progress ends undecided,
a flight comes home, and with n generations left to the target

  k = min(max(k_κ, 6), ⌊log₂ n⌋),

where k_κ is the king's own stride: a linear king's is the pace's (section 4), R's the next step of
its flight (section 5), or where that is expected to take longer than the 250 ms a king may stand
in a step, the longest that is not. R is king by its long steps, and over 64 generations it would
lose the state to C only to win it back in its next trial. The budget does not end a duel, since
one cut short decides nothing; an interrupt does. What the budget leaves after it is run by
whoever is king then. The wish waits while n < 64, while the configuration or a hold fixes the
engine, at an odd generation of an alternating rule, and past an interrupt that came before the
duel began. Where no other engine takes the state for 2^k generations the king runs the stride
alone, and the race is recorded as not held.

**Stop.** A pause, an edit, a rewind or the end of the run stops a trial at once; it counts as
neither won nor lost.

**The recursion does not rest.** m(C) = m(D) = m: a linear engine that lost is not asked again
for m times the trial's length. The recursion's rest is m(R) = m_R = 0: while it is not king its trials follow one another, each from a fresh copy of the
king's state, twice as long as the one before. What it looks for no other engine can find and
no short trial shows: a length past which its steps cost nothing, behind a plateau that Golly's
hyperspeed crosses in 1 to 15 s on the patterns measured. It runs on a thread of its own
below the king's priority, and its memo stays from one trial to the next, so that a trial on
content that recurs begins where the last one ended. A fresh copy each time, and not one flight
that goes on: content that settled since (a soup come to rest) is cheap from where the king
stands and dear from where the recursion left.

Constants: μ = 1/8, T₀ = 250 ms, T_max = 8 s, m = 8, m_R = 0, B_max = 2^16 (`tuning::Trials`:
`rest`, `rest_recursion`, `max_blocks`).

## 4. The strides of a linear king

A stride is 2^p generations. p grows by one when a stride took less than 0.3 β and shrinks by
one when it took more than 0.75 β (on the device 0.45 β and 0.8 β, and p ≥ 4); what a stride
leaves of β goes to shorter strides. A stride that is still running half a budget after the
frame was due is interrupted; a single generation always runs to its end. (These are the rules
that already paced plain cells and the device; they are not part of the race.)

**Within the band on the device.** A stride of D costs a dispatch's latency and its
generations, t(p) = L + c · 2^p, and where β is short the latency alone lies within the band:
at β = 2 ms a stride of 16 generations took 1.2 ms and one of 128 took 1.6 ms, both between
0.45 β and 0.8 β. The band then holds whatever length it is entered with, and the length a
king D starts with (its trial's pace, which has the first dispatch in it) decided its speed
for the whole run: 2^18.3 against 2^19.5 generations in a minute on Hutton-replicator.rle. So
within the band the next length's time is taken from two lengths, t(p+1) = 3 t(p) − 2 t(p−1),
with t the times of whole strides of each length, halved towards each new one; p grows by one
where that is at most 0.8 β. Where t(p−1) is not known, one stride is run a length shorter to
learn it (it cannot be late). A length p+1 that was run and took more than 0.8 β is not taken
again until the two lengths below it predict 0.6 β or less. The times are forgotten with the
king and with a change of content (section 3).

A stride of fewer than 64 generations asked of a king R is not R's to take: plain cells run it
where the content is theirs, as they always did. The generations a king R has to run before it can
fly, so that what is left to the run's target is a multiple of 64, are another matter: R runs them,
by steps shorter than its shortest in flight, and stays king. (Plain cells ran those as well, held
the state after them, and so were king without a trial: R, having won over D, lost its place 5 ms
later for 4 generations, and had to win it again from plain cells at a hundredth of D's pace.)

## 5. The recursion's flight

In flight R owns its memo, the kept states and a root, and repeats: choose k, take a step of
2^k generations, land. A landing publishes the generation it stands at.

**What a step costs.** τ(k) is the time of a step of 2^k generations from the state R stands
at, and π(k) = τ(k) / 2^k its *pace*, the seconds a generation costs. Three shapes of π occur,
and one pattern shows several of them in turn:

* *falling*: the memo knows the content, a longer step costs little more. τ is flat and π
  halves with each doubling. A universe at rest, and any periodic one once 2^k is past its
  period.
* *even*: nothing is known, τ doubles with the step, π is flat. Noise; a computation that
  never repeats (under a memory limit its π rises with the step: a longer step needs more of
  the memo at once than there is).
* *a plateau with humps*: π stays, or gets worse for a few lengths, and then falls for good.
  The lengths below a pattern's period, where each longer step has to learn the content anew
  at its own scale. On a counter circuit τ runs 3 ms, 15, 16, 36, 67, 120, 23 ms for k = 10 to
  16 and is 30 µs from there to 61; on a gun of metacells τ grows from 12 ms to 0.7 s over
  k = 6 to 22 before it falls.

A walk that goes on only while each longer step pays stops at the first hump and never learns
what lies past it; Golly's hyperspeed, which doubles the step whatever it cost, crosses every
plateau and stands the generation still for as long as the last step takes. The climb below
doubles like the second and bounds what that may cost like the first.

**Home.** R keeps a *home* length h with its pace π₀ = π(h): the shortest length with the best
pace known. A step at h is a *home step*; π₀ follows them (a quarter of each step's
difference).

**Excursion.** From home R takes the steps h+1, h+2, … in turn (two exponents at once after a
step that cost less than 0.6 of the pace before it per doubling). The excursion's *loss* is
what its steps took beyond what the home pace makes of their generations,

  ℓ = Σ (τ(kᵢ) − π₀ · 2^kᵢ).

After each of its steps, at length k with pace p:

* p ≤ (1 − ε) π₀: a better pace. Home moves to k, π₀ ← p, ℓ ← 0, and the excursion goes on from
  there.
* else, ℓ > A: it lost more than its *allowance* A = max(s, φ F), F the time R has flown since
  its climb began. R goes home, and the next excursion begins once F has doubled.
* else the next step up is taken, unless it would stand a displayed generation still for too
  long: a step that follows one that did not better the pace is taken only when its length at
  that step's pace is within the *stand* S = max(s, σ F). Otherwise R goes home until F is
  large enough for it.

Every other excursion is preceded by one *probe* at h − 1: where a generation costs less
there by ε, home moves down.

φ = 1/4, σ = 1/4, ε = 1/8, s = 20 ms (`tuning::Trials`: `allowance`, `stand`, `climb`,
`still`).

**A challenger doubles.** A challenger's flight is shown by nobody, and what it loses is its
own time while the king runs on: it has S = ∞, A = ∞ and no deadline. From its first step it
takes each length after the other, as Golly's hyperspeed does, for as long as its trial lasts;
home follows the best pace on the way. Once it is king the bounds above hold from its next
landing: an excursion that has lost more than the allowance by then ends there.

**What this bounds.**

* *Loss.* Excursions that end without a better pace begin at F₁, 2F₁, 4F₁, … and lose at most
  their allowance and one step each, so by the n-th they have lost 2φFₙ together: R makes at
  least (1 − φ)/(1 + φ) = 3/5 of the generations the home pace would have made, and 1 − φ of
  them by the time the next begins. Noise costs nothing at all: its excursions run at the home
  pace.
* *Plateaus.* An excursion whose lengths cost H seconds more than the home pace before the
  pace falls is carried through once φF ≥ H, so within 8H of flight.
* *Stillness.* A step that is not known to pay stands the generation still for at most
  max(s, σF): a quarter of the time the universe has been running. A front end that wants no
  step longer than s sets σ = 0, and then no plateau of an even pace is crossed.

**The pace changed.** Two home steps in a row off π₀ by a factor of two: π₀ is taken anew, an
excursion (after a probe below, where the pace got worse) begins at once, and every engine's
trial is due (section 3). A home step with a reclaim in it, or one taken again, goes into π₀
with what it cost and says nothing of another content.

**The memory's rent.** Where the memo is reclaimed again and again, a reclaim falls into
whichever step fills the room, and is the cost of all the steps that filled it. So the time
of a reclaim is charged to no step, and every step is charged for the room it took: with b
the bytes a step added to the memo and r the *rent*,

  τ'(k) = τ(k) − (the reclaims within it) + r · b,

and the paces above are τ'(k) / 2^k. r follows the seconds a reclaim took per byte filled
since the reclaim before (a quarter of each difference; 0 before the first reclaim). Charged
so, the steps pay the reclaims between them exactly, a length that needs more of the memo a
generation is the dearer one, and a probe or an excursion is not judged by whether a reclaim
happened to fall into it. Without the rent, home steps with a reclaim in them were left out of
π₀, which then stood at what the memo had allowed while it was empty: on a pattern that fills
512 MB every two seconds the home length stayed sixteen times too long.

Bounds on k: 6 ≤ k ≤ 62, 2^k ≤ G − a, and k ≤ the memory's ceiling while one is set (section 6).
Below home by a bound, steps are taken at the bound and not judged; h and π₀ stay.

**The first step.** A king begins at k = 6, and keeps h, π₀ and F from flight to flight (an
edit or a rewind forgets them). A challenger begins at the exponent of the generations the
king makes in 16 ms, within [6, 30].

**Deadline.** A step may run for max(50 ms, 4 × what it is expected to take): its length at
π₀ at home, at the pace of the step before on an excursion. S watches the clock and has the
step given up; what it memoized stays. An excursion's step given up ends the excursion as one
that lost its allowance. A home step given up moves home down by 1, then 2, 4, 8 exponents for
steps given up in a row, and π₀ is taken anew. A step after a reclaim has no deadline: the memo
holds less than the pace was learned with. One taken again after it was given up for the universe
has the deadline of any other, as it finds what it memoized. (It had none: a king called home for a
frame in its first step then stood on the next for 12 s.) The first step at a length the climb came
down to, whose pace is not known, may stand as long as one that is not known to pay, max(50 ms, σF).
Where D can stand in for R (section 3) no step has a deadline: it is D that ends the standing, and
nothing of the step is lost.

**A step taken again.** A step given up for the universe (section 7) is taken again from what
it memoized. Its time is the time of all its attempts: the last one finds the others' work in
the memo, and alone would read as a pace that is not there. (Read so, a pattern of prime
numbers at 512 MB took a step of 2^26 generations for one of 96 ms when it had cost 19 s,
went on to 2^28 and stood still for the rest of its minute.)

(`tuning::Trials`: `deadline`, `first_step`.)

## 6. The memo's reclaim

**Memo.** M is the set of nodes of the quadtree's levels with their memoized results. B(M) is
the bytes of its arrays. A node's children and its results are nodes of M.

**Roots.** The universe's root and the kept states (the origin, snapshots, the state kept for a
lost device).

**Kept set.** K₀ is the closure of the roots under *child of*: the states themselves, kept
whatever they take. Beyond it a node is kept for its *worth*, the work it saves:

* the results (full and slow) of a node kept, and the four windows a slow result was made of;
* the roots of the last steps (eight to sixteen of them), the nodes whose results their
  computations began, and the nodes those computations asked the results of, with their results.

Both are closed under *child of* again. Dropping any of it never changes a state; it costs the
time of learning a dropped result again. A computation of a full result asks for its node's nine
windows (four of them its children) and the four centres made of their results, one of a slow
result for four windows; the reclaim finds these again from the node, so the recursion marks a
node once a computation (`Asked` in `cpu/hl.rs`), not every node it asks for. A given-up step is
among the last steps: what it asked for is kept, and it goes on from where it was.

**Order of worth.** A result of level l stands for 4^l cells over 2^(l−2) generations, and a
level holds fewer nodes the higher it is. What is kept for its worth is taken from the highest
level down: at a level, first the nodes asked for, then the results of every node kept there
(they lie a level below, with what they hold). The sweep ends when the tables rebuilt of what
is kept would hold B bytes,

  B = L/2 − 2λL,

so that a reclaim leaves the rebuild's copy its place and the least room twice over. K is what
was kept when it ended. A memo whose worth fits B keeps all of it, as Golly's collector does
with the results it reaches; one that does not keeps its upper levels, from which a step taken
again finds the larger part of its work done.

**Reclaim.** The arrays are rebuilt with K alone, beside the old ones, and the nodes are
renumbered. K̂ is the bytes of what the last reclaim kept (L/8 before the first).

**Room.** The memo may grow to

  Λ = max(L − min(K̂, L/2), K̂ + λL),  λ = 1/8.

The first term is what is left of the limit once the rebuild's copy has its place: B(M) + B(K) ≤ L
holds through a reclaim, and a memo that keeps little uses nearly all of L. The second is the
least room a reclaim leaves: a memo is never reclaimed again before it grew by λL, so the cost
of reclaims per byte of new results is bounded (a memo that kept nearly L/2 would otherwise be
rebuilt for every few megabytes). Where the second term is the larger, B(M) + B(K) may pass L
by at most λL − (L − 2K̂) ≤ λL during the rebuild; the second pass below keeps that case rare.

**When.**

* *In a step* (in flight on R's thread; in a stride of R on S): a step that cannot grow the
  memo within Λ is given up, the memo is reclaimed at once, and the same step is taken again.
  What it had asked for is kept, so it goes on from where it was.
* If the step does not fit a second time, its own working set does not fit: the *ceiling*
  c ← k − d is set for 2 s (doubling to 64 s each time it is set again within twice its wait,
  back to 2 s otherwise), and k ← c. d is 1 the first time, and doubles (2, 4, 8) while steps
  in a row do not fit; a step that lands sets it back to 1. At k ≤ 10 the step is taken with
  the limit lifted instead: the shortest steps always run, and no step is taken into tables
  that may not grow (the root is not padded for a step that cannot be made).
* *Between strides* (on S, where the memo grows by taking a state from another engine): past Λ
  a reclaim begins and proceeds in the time between strides; past L it runs at once.

**In parts.** A reclaim in flight runs in parts of 2 ms, between which the universe may take
the engine (section 7); one between strides runs in parts of what the frame's budget leaves.
A reclaim that is under way belongs to the engine: it goes along when R leaves and when it
comes home, and is carried on wherever R is next. It is given up only when the universe
changed meanwhile (an edit, a rewind).

**When K₀ alone is too much.** If a reclaim leaves less than λL free, that is
(L − min(K̂, L/2)) − K̂ < λL, the states leave no room for any worth: a second pass keeps K₀
alone, and what a step costs is taken as unknown (section 5).

Before this definition a session began a reclaim at max(L/8, 2 K̂): a memo never used more
than an eighth of its limit unless what it kept forced it to (a universe given 8 GB reclaimed
at 1 GB), and a step that ran out of memory was shortened by four exponents for good. A
reclaim kept every result the last steps had asked for or none: on a gun of metacells at
512 MB it kept 340 MB, found that too much, dropped all of it, and every step of 2^23
generations was made from nothing again in 4.3 s; with the order of worth the same reclaim
keeps 109 MB and the run is at generation 2^62 after 8 s.

## 7. Frames and commands

S publishes a frame when the state or the view changed, at the display's pace.

* A linear king: S runs its strides and cuts the frame after them.
* A king in flight: S waits, a millisecond at a time, watching the step's deadline and the
  trial. The frame is *due* at seven eighths of the budget. R stops by itself at the first
  landing from which its next step is not expected to end before the frame is due (the step's
  length at the pace last seen there, else at the pace of the length it came from), if it
  landed since the last frame: short steps fill the budget, and every landing of steps longer
  than a frame is shown. S then brings it home (the engine changes hands, nothing is copied),
  the call returns the generations landed, the frame is cut from the quadtree, and R leaves
  again with the next call. **No step is given up for a frame.** While a step goes on past the
  budget the call returns with nothing run: there is nothing new to show, the generation
  stands, and R flies on.
* A command or a read that needs the quadtree (a new view, an edit, a rewind, a snapshot, a
  count) asks R home: it comes at its next landing, and when that is more than one frame
  interval away (`Universe::set_race_pause`; 1 to 16 ms) its step is given up for it. A step
  given up is taken again and goes on from what it memoized. Reads that do not need the
  quadtree (the generation, the gauges, the tracked population, the status) leave R alone.
* A look that can wait (`Session::read_when_home`) is answered at R's next time home: after
  the frame that shows a landing, after a pause. No step is given up for it. What a front end
  asks again and again goes this way: a box of the live cells asked every quarter of a second
  through a plain read gave up every step longer than that, which then landed only through
  what its attempts had left in the memo.
* A pause brings R home and it stays (`Universe::rest`). Its thread, without an engine, sleeps until
  it is given one: nothing of the race runs while a session is paused.

**Across calls.** A flight outlives the call only where the caller says so
(`Universe::set_flight_across_calls`; a session does). Elsewhere a run within a budget ends with
its call: R comes home with what it landed, a step still running half a budget later is given
up, and a challenger is told to run no further than the universe stands. A caller that lets
flights go on reads the generation from the universe, not from the sum of its reports: what R
landed before something asked it home (a read, a pause) is in no report. A step of n
generations is therefore kept as the generation it ends at, and what is left of it is that
generation less the universe's before every stride (`ghl::live`); counted down by the reports,
a step ran past its end by the lead of a recursion that had become king in flight (2216
generations on the 8-bit counter's run to 2^20).

**A stride of exactly n generations** (`Universe::advance`) is run by the king on S. A trial
that is due begins with it, its challenger told the stride's end; where the challenger stands
at the end first, or becomes king on the way, whoever is king runs what is left, so the stride
ends at its end whatever the trial did. A challenger that stands past the end of a later,
shorter run is of no generation asked for: the trial ends undecided.

## 8. Properties

**P1 (exactness).** Every engine holds σ at the generation it stands at. A change of king sets
g ← a_x ≥ g. So g never decreases and the state shown is always σ(g).

**P2 (cost of racing).** A linear engine that loses every trial is out for T₀, 2T₀, 4T₀, …
with rests of m times each: at most 1/(m + 1) of the run, on its own thread. The recursion is
out whenever it is not king and no other trial runs, on one thread below the king's priority,
with a memo within its limit. The king pays the
copy (plain cells: one copy at memory speed; the recursion: on its own thread, at a landing;
the device: a read-back polled) and what the machine's cores share. The trial's own work on S
is bounded by `RACE_SLICE` but for those copies (`Races::longest_hold`).

**P3 (a faster engine is found).** A challenger that makes 1 + μ times the king's generations
in the time each ran over some window of length T ≤ T_max, its handicap included, wins the
trial of that length, which comes after at most log₂(T/T₀) lost ones, or at once after a
change of content. A recursion whose pace gets better at least once in every doubling of the
time it has run is not cut off before 4 T_max. A plateau that costs the recursion H seconds
is crossed in the first trial of length T ≥ H: with trials back to back, within T₀ + 2T₀ + … +
T ≤ 4H of the recursion losing the state, less by what its memo kept of the trials before.

**P4 (steps, loss and stillness).** With F the time flown (section 5): excursions that find
no better pace cost at most 2φ of F together, so the run keeps (1 − φ)/(1 + φ) of the home
pace at the worst; a plateau that costs H beyond the home pace is crossed within 2H/φ; a step
not known to pay stands a displayed generation still for max(s, σF) at most, and any step
for four times what it was expected to take. On content the memo knows k reaches 62 in at
most 28 steps of equal cost.

**P5 (memory).** B(M) ≤ Λ between reclaims and B(M) + B(K) ≤ L during one, where K₀ leaves
room for it. A reclaim keeps B(K₀) or B = L/2 − 2λL, whichever is more, and is due again
after at least 2λL of new nodes, against L/8 − K̂ before.

## 9. What this replaces

| before | now |
|---|---|
| an engine stayed with for a hold of 1 to 16 s, strikes on its pace, a par | the king, due(e) and T(e) |
| a duel held in the first stride | κ = R at the start, the first trial at once |
| a look (64 generations as a duel when single generations set the pace) | a trial, at any stride |
| a long race, leaps of 16× and 4×, a leap confirmed within 8 frames | R in flight as a challenger, by the rule of section 5 |
| every challenger at once | one challenger at a time; the recursion whenever it is not king |
| the recursion's strides on S, cut to frames, given up at deadlines and taken again; a still bound of 20 ms; strides of 2^30 at most | flight: a step is never given up for a frame and has no longest length |
| a stride's length from a table of rates per length, a climb of two on trial for three strides; a step longer than 20 ms only where each doubling paid | section 5: a home length, and excursions that double the step within an allowance of the time flown |
| a step shortened by four exponents when memory ran out, and never lengthened again | the same step again after the reclaim; a ceiling that expires |
| a challenger faster by a quarter in seconds per generation, measured apart | the lead λ ≥ 1 + μ, each counted over the time it ran since one copy |
| a reclaim at max(L/8, 2 K̂) | room up to Λ = L − min(K̂, L/2) |
| every result the last steps asked for kept, or none | what is kept in order of worth, the highest levels first, within B |
| a reclaim in parts and tables grown ahead of need, in the time between the recursion's strides | in flight on R's own thread: the reclaim in parts so that R can be called home, the tables within the step |
