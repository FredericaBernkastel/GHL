# Queries for zbMATH Open

zbMATH Open did not answer this session's scripts (connection reset on `api.zbmath.org`, a bot
check on `zbmath.org`). The queries below were then run by hand, on 2026-12-25: fifteen lists of
results were exported, in two rounds (495 records, 402 new to the review), and twelve pages of
single works saved. What they gave is in `literature.md`. The other databases got the plain queries of the
last section.

Still open after that run: the works listed under "Works whose zbMATH review would replace a
missing abstract" below.

## How to use it

- Paste a line into the one-line search at <https://zbmath.org/>.
- The syntax below is written from memory of zbMATH's help page: `&` and, `|` or, `!` not,
  `"..."` phrase, `*` wildcard, fields `ti:` title, `au:` author, `cc:` classification, `py:`
  year, `so:` source, `any:` anywhere. If a line is refused, drop the field names: the plain
  words work.
- Classification codes used (also from memory; zbMATH shows each name on hover):
  `68Q80` cellular automata, computational aspects; `37B15` cellular automata, dynamical aspects;
  `68Q06` networks and circuits as models of computation; `94C10`, `94C11` switching theory and
  logic design; `68W35` hardware implementations of algorithms; `68V15` theorem proving;
  `68Q60` specification and verification.
- What to bring back from a query: the result list as BibTeX (zbMATH exports a whole list), saved
  into `logic-synthesis/research/sources/zbmath/`. I merge, remove what the review already has,
  screen the titles, and ask for the reviews of the few that pass.
- What to bring back for a single work: the text of its review, nothing else. The bibliographic
  record is already here. Either the one-page PDF that the document's page offers, saved as
  `<key>.pdf` into the same folder, or the review text pasted into one file `reviews.txt` there,
  each under its key. A work that zbMATH lists without a review can be skipped.

## Where zbMATH should add most

The search was thinnest on the theory of cellular automata: real time and speed, universality,
von Neumann's and Codd's automata. Sections A, C and D below come first.

## A. Speed of computation in a cellular automaton (the review found no work on the least latency of a fixed Boolean function)

```text
cc:68Q80 & ("Boolean function*" | "Boolean circuit*" | "logic* gate*") & (time | delay | depth | latency)
cc:68Q80 & "real time" & (recogni* | language*)
cc:68Q80 & ("two-dimensional" | 2D) & "real time"
cc:68Q80 & ("speed-up" | "speed up" | "speedup" | acceleration)
cc:68Q80 & signal* & (speed | "minimal time" | construct*)
cc:68Q80 & ("firing squad" | synchroni*) & (minimal | optimum | "lower bound")
cc:68Q80 & ("light cone" | "speed of light" | causal*)
"iterative array*" & "real time"
cc:68Q80 & ("communication complexity" | bandwidth | "inter-cell")
```

## B. Circuits, components and compilers inside a cellular automaton

```text
cc:68Q80 & (circuit* | "logic gate*" | wire*) & (construct* | embed* | implement*)
cc:68Q80 & ("logic synthesis" | compil* | "design automation" | layout | placement | routing)
cc:68Q80 & "von Neumann" & (29 | "signal crossing" | organ* | pulser | "transmission state*")
cc:68Q80 & (Wireworld | "Game of Life") & (circuit* | "Turing machine" | comput*)
cc:68Q80 & ("delay-insensitive" | asynchronous) & circuit*
"cellular automat*" & ("collision-based" | glider*) & ("logic gate*" | adder | circuit*)
cc:68Q80 & cc:(94C10 | 94C11 | 68W35 | 68Q06)
cc:68Q80 & (serial | "bit-serial" | pipelin* | retiming | systolic)
```

## C. Universality of rules

```text
cc:68Q80 & "intrinsic* universal*"
cc:68Q80 & universal* & (survey | overview)
cc:68Q80 & universal* & "von Neumann neighbo*"
cc:68Q80 & universal* & (small | minimal | "number of states" | "few states")
cc:68Q80 & universal* & (undecidab* | decidab*)
cc:68Q80 & universal* & ("Boolean circuit*" | "logic* gate*" | "circuit simulation")
cc:68Q80 & universal* & (Coq | Isabelle | HOL | Lean | "proof assistant" | "machine-checked" | "formal* verif*")
cc:68Q80 & universal* & (search | evolutionary | genetic | automatic*)
au:Banks & "cellular"
au:Codd & "cellular automata"
au:Ollinger & universal*
au:Theyssier & (universal* | simulation)
au:Morita & universal* & (reversible | "von Neumann")
```

## D. Construction and self-reproduction

```text
cc:68Q80 & ("universal construct*" | "self-reproduc*" | "self-replicat*")
cc:68Q80 & "von Neumann" & (implement* | Nobili | Pesavento | Burks | Thatcher)
cc:68Q80 & construct* & ("construction universal*" | "constructing arm" | tape)
```

## E. Patterns and gates found by search

```text
cc:68Q80 & (SAT | satisfiab* | "model checking" | "constraint*") & (pattern* | glider* | spaceship* | oscillator* | gate*)
cc:68Q80 & (evolutionary | genetic) & (glider* | "logic gate*" | universal*)
("exact synthesis" | "optimal circuit*") & (SAT | satisfiab*) & (Boolean | logic)
```

## F. Synthesis with proofs (zbMATH covers CAV, ITP, CPP, FMCAD and the Journal of Automated Reasoning)

```text
("logic synthesis" | "hardware synthesis" | "high-level synthesis") & ("formal* verif*" | "proof assistant" | Coq | HOL | Isabelle | certif*)
(placement | routing | layout) & hardware & ("theorem prov*" | "proof assistant" | Isabelle | Coq | HOL)
retiming & (verif* | equivalen* | certif* | proof*)
"equivalence checking" & (certificate* | "resolution proof*" | "proof-producing" | "proof producing")
"model checking" & hardware & (certificate* | witness*) & ("k-induction" | invariant*)
```

## G. Timing as difference constraints (retiming, cycle ratio)

```text
retiming & (placement | interconnect | wire* | "initial state*")
("cycle ratio" | "cycle mean") & (retiming | clock | "iteration bound" | "data-flow")
("wave pipelining" | "path balancing" | "C-slow")
```

## Works whose zbMATH review would replace a missing abstract

These are in the review by their record alone, or by an abstract that says little. A review of
a few lines is enough to cite them properly. Search by title or author; the key in front is the
file name to use. The first seven are from the Soviet literature on homogeneous structures, of
which the review has titles only; for works of the 1970s zbMATH usually holds a real review.
The monograph comes first: its review may say what the field proved on circuits and on time.
Then three chapters of the volume of Burks 1970 whose reviews exist as scans only.

- **`KPB90`** Kudryavtsev, Podkolzin, Bolotov. *Osnovy teorii odnorodnykh struktur.* Nauka, Moscow, 1990. Zbl 0717.68074.
- **`Pod78`** Podkolzin. *On universal homogeneous structures.* Problemy Kibernetiki, 1978. Zbl 0417.68038.
- **`Pod75`** Podkolzin. *The existence time of configurations in homogeneous structures.* USSR Computational Mathematics and Mathematical Physics, 1975. Zbl 0331.68069.
- **`Mel71`** Meliya. *Analysis of automata embedded in isotropic logical homogeneous structures.* Automation and Remote Control 1971, 1971. Zbl 0229.94028.
- **`BC71`** Bityutskij, Chistov. *Einfachste Bandstrukturen.* Izvestiya Akademii Nauk SSSR, Tekhnicheskaya Kibernetika 1971, 1971. Zbl 0244.94026.
- **`Abr67`** Abramova. *On the analysis of logical functions being realized in homogeneous structures.* Vychislitel'nye Sistemy, proceedings of a symposium, Novosibirsk 1966, 1967. Zbl 0189.29202.
- **`Fet73`** Fet. *Rechenmedien mit einfachen Zellen. I.* Vychislitel'nye Sistemy 54, Novosibirsk, 1973. Zbl 0296.68071.
- **`Tha70b`** Thatcher. *Self-describing Turing machines and self-reproducing cellular automata.* A. W. Burks (ed.), Essays on Cellular Automata, University of Illinois Press, 1970. Zbl 0235.02034.
- **`Bur70`** Burks. *Von Neumann's self-reproducing automata.* A. W. Burks (ed.), Essays on Cellular Automata, University of Illinois Press, 1970. Zbl 0235.94041.
- **`Hol70`** Holland. *Iterative circuit computers.* A. W. Burks (ed.), Essays on Cellular Automata, University of Illinois Press, 1970. Zbl 0229.68022.
- **`Ter12`** Terrier. *Language Recognition by Cellular Automata.* Handbook of Natural Computing, 2012.
- **`p90`** Delorme, Mazoyer. *Signals on Cellular Automata.* Collision-Based Computing, 2002.
- **`Cod68`** Codd. *A Self-Reproducing Universal Computer-Constructor.* Cellular Automata, Academic Press, 1968.
- **`p836`** Banks. *Universality in cellular automata.* 11th Annual Symposium on Switching and Automata Theory (swat 1970), 1970.
- **`p963`** Durand, Róka. *The Game of Life: Universality Revisited.* Cellular Automata, 1999.
- **`p59`** Lee, Adachi, Peper and others. *Delay-insensitive computation in asynchronous cellular automata.* Journal of Computer and System Sciences, 2004.
- **`IKI22`** Ishizaka, Kong, Imai. *The Weak Universality of Two-Dimensional Five-State von Neumann Neighborhood Number-Conserving Cellular Automaton.* New Generation Computing, 2022.
- **`RCL98`** Reggia, Chou, Lohn. *Cellular Automata Models of Self-replicating Systems.* Advances in Computers, 1998.
- **`p934`** Takada, Isokawa, Peper and others. *Universal Construction on Self-Timed Cellular Automata.* Lecture Notes in Computer Science, 2004.
- **`p943`** Rossier, Petraglio, Stauffer and others. *Tom Thumb Algorithm and von Neumann Universal Constructor.* Lecture Notes in Computer Science, 2004.
- **`Muk68`** Mukhopadhyay. *Representation of Events in the von Neumann Cellular Model.* Journal of the ACM, 1968.

Done, and no longer listed: Smith 1972, Mazoyer and Reimen 1992, Terrier 1996, Mazoyer and
Terrier 1999, Buckley and Mukherjee 2005, Pell 2006, Ollinger 2002, Neary and Woods 2006,
Briceño and Rapaport 2021, Kutrib and Malcher 2011, Thatcher 1970 (universality), Podkolzin
1987, Kudryavtsev and Podkolzin 1991, Chistov 1971, Bityutskij, Kovalin and Chistov 1973,
Ignatushchenko 1971. The entry of the volume of Burks 1970 holds no review.

One more that the search did not find at all, named by a source it did find:

- R. Nobili, U. Pesavento. *Generalised von Neumann's automata.* 1996 (the extended rule that
  [Pesavento 1995] uses).

## The plain queries that the other databases got

O = OpenAlex, ar = arXiv, Cr = Crossref, Se = Semantic Scholar, HA = HAL; `!` = the database refused that query.

**Circuits and compilers in cellular automata**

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

**Synthesis and physical design with proofs**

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

**Libraries and gates found by search**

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

**Speed of logic and real-time computation**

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

**Mapping, retiming and placement together**

- `simultaneous retiming and placement` (Cr O Se! ar)
- `simultaneous technology mapping and placement` (Cr O Se ar)
- `integrated retiming placement FPGA` (Cr O Se!)
- `physical synthesis retiming interconnect pipelining` (Cr O Se! ar)
- `exact placement routing SAT SMT optimal layout` (Cr O Se! ar)
- `interconnect pipelining registers wires retiming` (Cr O Se!)
- `retiming with interconnect delay placement-driven` (Cr O Se! ar)

**Pipelining without a clock margin**

- `wave pipelining synthesis` (Cr O Se! ar)
- `wave pipelining majority emerging technologies` (Cr O Se! ar)
- `single flux quantum path balancing retiming DFF insertion` (Cr O Se! ar)
- `buffer splitter insertion AQFP` (Cr O Se! ar)
- `C-slow retiming` (Cr O Se! ar)
- `bit-serial arithmetic digit-serial pipelined` (Cr O Se!)
- `gate-level pipelining superconducting logic synthesis` (Cr O! Se! ar)
- `path balancing technology mapping` (Cr O! Se! ar)
- `wave pipelining FPGA` (Cr O! Se!)

**Universality of rules**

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

**Construction and self-reproduction**

- `universal constructor cellular automata implementation` (Cr O! Se! ar)
- `von Neumann self-reproducing automaton implementation` (Cr O! Se! ar)
- `self-replicating loops cellular automata` (Cr O! Se! ar)
- `self-reproduction cellular automata construction arm tape` (Cr O! Se! ar)
- `self-constructing pattern Game of Life universal constructor` (Cr O! Se ar)
- `evolvable self-replicating cellular automata machines` (Cr O! Se! ar)
- `self-reproducing cellular automata universal constructor` (HA)
- `von Neumann self-reproducing automaton` (HA)
- `construction universality cellular automata` (HA)

