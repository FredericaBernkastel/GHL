# Works worth reading in full text

Of the works the review uses, these were read in the abstract alone, or are known by their
record alone, and the full text would change or sharpen something the project says. Each entry
says what the full text should settle.

- Part 1: the publisher's page was closed to this session's tools, or the work is behind a
  paywall. These need you. Put the PDFs into `logic-synthesis/research/sources/pdf/`, named by
  the key in front of each entry (`Muk68.pdf`), and I read them locally.
- Part 2: an open copy exists and a reader has read it in full. Listed so that you need not
  fetch them. Also read in full for the README: Leiserson and Saxe 1991, Weaver and others 2003,
  the conference version of Soviani and others, Ollinger 2009.

Old articles of *Journal of Computer and System Sciences*, *Theoretical Computer Science* and of
the ACM's journals and conferences before 2001 should be free to read on the publisher's site;
the sites refuse scripts, not readers. That is from memory, not checked.

## Part 1. Needs your access

### First: these decide what the project may claim

1. **`Pod87`** Podkolzin. *On the temporal complexity of Boolean mappings realizations in two- dimensional homogeneous automata.* Fundamentals of Computation Theory (FCT 1987), Lecture Notes in Computer Science 278, Springer, 1987. <https://doi.org/10.1007/3-540-18740-5_77>  
   By its title, the time needed to realise Boolean mappings in two-dimensional homogeneous automata, which is the README's question on the speed of logic, or one near it. Five pages. Whether the rule is given or chosen, what is bounded (generations, between which places), and what it cites: the Soviet literature on homogeneous structures was not searched. Springer's site was out of service when I tried; the zbMATH page of Zbl 0649.94025 would do for a start.
2. **`CCTP08`** Carmona, Cortadella, Takada and others. *Formal methods for the analysis and synthesis of nanometer-scale cellular arrays.* ACM Journal on Emerging Technologies in Computing Systems, 2008. <https://doi.org/10.1145/1350763.1350768>  
   The abstract says the method, model checking that returns every arrangement on a grid that behaves as a given gate, was also applied to asynchronous cellular automata. Which automata, what was found (single gates or circuits), with what bounds and run times. It is the nearest prior work to finding a cell library by exact search.
3. **`Muk68`** Mukhopadhyay. *Representation of Events in the von Neumann Cellular Model.* Journal of the ACM, 1968. <https://doi.org/10.1145/321479.321491>  
   The earliest general construction found: every regular event in von Neumann's automaton. How the finite automaton is given, how delays are made to agree (the abstract names McNaughton's "slow but well-timed elements"), the size of the result. It bears on Proposition 2 of the README.
4. **`Pel06`** Pell. *Verification of FPGA Layout Generators in Higher-Order Logic.* Journal of Automated Reasoning, 2006. <https://doi.org/10.1007/s10817-006-9039-9>  
   The only work found that proves layouts of hardware in a proof assistant. What exactly is proved of a layout (no overlap, containment, connectivity), and whether any placement is automatic.
5. **`AL91`** Aagaard, Leeser. *A formally verified system for logic synthesis.* IEEE International Conference on Computer Design (ICCD), 1991. <https://doi.org/10.1109/iccd.1991.139915>  
   The first verified logic synthesis found (Nuprl). What is proved, what stays trusted, and the cost. Known here through a survey's description only.
6. **`LXM26`** Li, Xiao, Ma and others. *Feedback‐Aware Placement and Routing for Sequential Quantum‐Dot Cellular Automata Circuits.* International Journal of Circuit Theory and Applications, 2026. <https://doi.org/10.1002/cta.70724>  
   Placement and routing for sequential quantum-dot cellular automata with feedback under timing constraints. How the delay of a loop is tied to its registers (their "absolute clock-step indices"), whether anything is exact, how it compares with the cycle equation of README Section 3.2.
7. **`GSM26`** Goswami, Sayqut, Misra and others. *A Recursive Subtree Algorithm for Quantum-dot Placement and Routing with USE Clock Synchronization.* Journal of Engineering Research, 2026. <https://doi.org/10.1016/j.jer.2026.12.042>  
   Wire detours inserted to make arrival times equal on a clocked grid. How the detours are chosen, whether parity matters, what is guaranteed. The same device as the README's padding by detours.
8. **`p674`** Chu, Young, Tong and others. *Retiming with interconnect and gate delay.* ICCAD-2003. International Conference on Computer Aided Design (IEEE Cat. No.03CH37486), 2003. <https://doi.org/10.1109/iccad.2003.159693>  
   Retiming when wires have delay. The README says a layout is a retiming with every generation of wire a register; this is the nearest formulation in circuit design. The constraints and whether the problem stays polynomial.
9. **`p706`** Lin, Zhou. *Retiming for wire pipelining in System-On-Chip.* ICCAD-2003. International Conference on Computer Aided Design (IEEE Cat. No.03CH37486), 2003. <https://doi.org/10.1109/iccad.2003.159692>  
   Registers put on long wires, treated as retiming. Same reason; and how loops limit the result.
10. **`CM05`** Casu, Macchiarulo. *Throughput-driven floorplanning with wire pipelining.* IEEE Transactions on Computer-Aided Design of Integrated Circuits and Systems, 2005. <https://doi.org/10.1109/tcad.2005.846371>  
   Flip-flops on long wires lower the throughput when the netlist has loops. Their formula for the loss; compare with the README's bound on the period and with interleaving.

### Second: real time and universality (to test the gap on the speed of logic)

11. **`Ter12`** Terrier. *Language Recognition by Cellular Automata.* Handbook of Natural Computing, 2012. <https://doi.org/10.1007/978-3-540-92910-9_4>  
   A survey of language recognition by cellular automata. Whether any result is about a fixed function of a few bits, or about the constant in the time, and not about words of growing length.
12. **`MR92`** Mazoyer, Reimen. *A linear speed-up theorem for cellular automata.* Theoretical Computer Science, 1992. <https://doi.org/10.1016/0304-3975(92)90150-e>  
   The linear speed-up theorem (known here by its title and record). What it says about constants: whether a constant number of generations can always be saved at the price of states. It would show that the "speed of logic" is a property of the rule and not of the function.
13. **`p90`** Delorme, Mazoyer. *Signals on Cellular Automata.* Collision-Based Computing, 2002. <https://doi.org/10.1007/978-1-4471-0129-1_9>  
   Signals as a tool of construction; whether signals of maximal speed carry computation.
14. **`MT99`** Mazoyer, Terrier. *Signals in one-dimensional cellular automata.* Theoretical Computer Science, 1999. <https://doi.org/10.1016/s0304-3975(98)00150-9>  
   Which signals a one-dimensional automaton can build, and at which speeds.
15. **`Smi72`** Smith. *Real-time language recognition by one-dimensional cellular automata.* Journal of Computer and System Sciences, 1972. <https://doi.org/10.1016/s0022-0000(72)80004-7>  
   The first paper on real-time recognition. For the definitions.
16. **`p576`** Kutrib, Malcher. *Cellular automata with limited inter-cell bandwidth.* Theoretical Computer Science, 2011. <https://doi.org/10.1016/j.tcs.2011.02.026>  
   Hierarchies when a cell passes only a few bits to its neighbours, and a time hierarchy step by step (from the abstract of its conference version). The nearest results on what one more generation buys.
17. **`GG07`** Gajardo, Goles. *Circuit Universality of Two Dimensional Cellular Automata: A Review.* Randomness and Complexity, From Leibniz to Chaitin, World Scientific, 2007. <https://doi.org/10.1142/9789812770837_0007>  
   A review of circuit universality in two dimensions: the list of rules shown universal by circuits, and what each proof needs of a rule.
18. **`p963`** Durand, Róka. *The Game of Life: Universality Revisited.* Cellular Automata, 1999. <https://doi.org/10.1007/978-94-015-9153-9_2>  
   Universality of Life with respect to Boolean circuits, Turing machines and cellular automata (by a machine summary of the record; unverified). The definitions: what a rule has to offer to simulate circuits.
19. **`IKI22`** Ishizaka, Kong, Imai. *The Weak Universality of Two-Dimensional Five-State von Neumann Neighborhood Number-Conserving Cellular Automaton.* New Generation Computing, 2022. <https://doi.org/10.1007/s00354-021-00150-2>  
   A five-state automaton on the von Neumann neighbourhood said to simulate any combinational circuit (so a machine summary of the record says; unverified). How its circuits are laid out and timed.
20. **`BR21`** Briceño, Rapaport. *Communication complexity meets cellular automata: Necessary conditions for intrinsic universality.* Natural Computing, 2021. <https://doi.org/10.1007/s11047-021-09857-z>  
   Necessary conditions for intrinsic universality from communication complexity, as a survey. The earlier paper of this line is for one dimension and gives no test on a rule table; whether the survey goes further.
21. **`Oll02`** Ollinger. *The Quest for Small Universal Cellular Automata.* Lecture Notes in Computer Science, 2002. <https://doi.org/10.1007/3-540-45465-9_28>  
   A small universal one-dimensional automaton (6 states, by a machine summary of the record; unverified); the method of construction.

### Third: circuits built in cellular automata

22. **`Hut10`** Hutton. *Codd's Self-Replicating Computer.* Artificial Life, 2010. <https://doi.org/10.1162/artl.2010.16.2.16200>  
   How the pattern of Codd's machine was produced (scripts or by hand), and how its four errors were found. The nearest account of building a large machine in a transmission-state automaton.
23. **`Pes95`** Pesavento. *An Implementation of von Neumann's Self-Reproducing Machine.* Artificial Life, 1995. <https://doi.org/10.1162/artl.1995.2.4.337>  
   The extended rule and the components of the constructor; how timing was handled in the design.
24. **`BM05`** Buckley, Mukherjee. *Constructibility of Signal-Crossing Solutions in von Neumann 29-State Cellular Automata.* Lecture Notes in Computer Science, 2005. <https://doi.org/10.1007/11428848_53>  
   Whether signal-crossing organs of the 29-state automaton can be constructed; the crossing is one of the tiles a basis needs.
25. **`p59`** Lee, Adachi, Peper and others. *Delay-insensitive computation in asynchronous cellular automata.* Journal of Computer and System Sciences, 2004. <https://doi.org/10.1016/j.jcss.2004.10.009>  
   Delay-insensitive circuits in an asynchronous automaton on the von Neumann neighbourhood (4 states, by a machine summary of the record; unverified): the library of elements and how circuits are assembled from it.
26. **`LAP03`** Lee, Adachi, Peper and others. *Embedding universal delay-insensitive circuits in asynchronous cellular spaces.* Fundamenta Informaticae, 2003. <https://content.iospress.com/articles/fundamenta-informaticae/fi58-3-4-07>  
   The same with 5 states; the set of primitive elements.
27. **`TIP06a`** Takada, Isokawa, Peper and others. *Construction universality in purely asynchronous cellular automata.* Journal of Computer and System Sciences, 2006. <https://doi.org/10.1016/j.jcss.2006.04.006>  
   A construction-universal asynchronous automaton; its components.
28. **`NH21`** Nishimura, Hasebe. *Compositional Object Synthesis in Game of Life Cellular Automata Using SAT Solver.* Lecture Notes in Computer Science, 2021. <https://doi.org/10.1007/978-3-030-78811-7_51>  
   Life objects joined by a pattern that a SAT solver finds. The encoding, and whether anything is guaranteed.
29. **`Ren16`** Rendell. *Turing Machine Universality of the Game of Life.* Emergence, Complexity and Computation 18, Springer, 2016. <https://doi.org/10.1007/978-3-319-19842-2>  
   A Turing machine in Life as a book. The chapters on fanout, takeout and synchronisation: routing and timing done by hand.
30. **`Sig89`** Signorini. *How a SIMD machine can implement a complex cellular automata? a case study: von Neumann's 29-state cellular automaton.* Proceedings of the 1989 ACM/IEEE conference on Supercomputing  - Supercomputing '89, 1989. <https://doi.org/10.1145/76263.76282>  
   The rule of the 29-state automaton in 13 bits a cell, and its components simulated.

### Open copies that the repositories refused to scripts (they should open in a browser)

31. **`Agin97`** Agin. *Logic simulation on a cellular automata machine.* Thesis, Massachusetts Institute of Technology, 1997. <https://hdl.handle.net/1721.1/43474>  
   A program that lays out circuits for a cellular automata machine from a netlist: chapter 5 (its section on the logic synthesis program) and appendix B. What it takes in and puts out, whether the rule is made with the circuit, how it places and routes. The nearest prior work to the whole project, known here by its abstract and by another paper on the machine.
32. **`Bon19`** Bontes. *Searching for patterns in Conway's Game of Life.* Thesis, University of Cape Town, 2019. <https://hdl.handle.net/11427/31573>  
   A SAT solver built on the grid of Life: what is kept for each cell or block, the baseline, and whether it proves that patterns do not exist. Lessons for this crate's own solver.
33. **`Oll12`** Ollinger. *Universalities in Cellular Automata*.* Handbook of Natural Computing, 2012. <https://doi.org/10.1007/978-3-540-92910-9_6>  
   Simulation of Boolean circuits in two dimensions, explained in detail: the elements a rule must offer and how delays are made to agree.
34. **`GGT24`** Grandjean, Grente, Terrier. *Inductive definitions in logic versus programs of real-time cellular automata.* Theoretical Computer Science, 2024. <https://doi.org/10.1016/j.tcs.2023.114355>  
   Real-time classes as circuits on a grid; whether anything concerns a fixed function or the constants of real time.
35. **`XLC19`** Xu, Lee, Chen and others. *Universal Computation in a Simplified Brownian Cellular Automaton with von Neumann Neighborhood.* Fundamenta Informaticae, 2019. <https://doi.org/10.3233/fi-2019-1779>  
   Any logic circuit in a 4-state automaton on the von Neumann neighbourhood: the set of elements, and whether circuits are laid out by a procedure.

### Fourth: equivalence under retiming, and retiming with mapping

36. **`p279`** Jiang, Hung. *Inductive equivalence checking under retiming and resynthesis.* 2007 IEEE/ACM International Conference on Computer-Aided Design, 2007. <https://doi.org/10.1109/iccad.2007.4397285>  
   Equivalence of circuits after retiming and resynthesis by induction. The class of transformations for which it is complete.
37. **`p409`** Liveris, Zhou, Banerjee. *Complete-k-Distinguishability for retiming and resynthesis equivalence checking without restricting synthesis.* 2009 Asia and South Pacific Design Automation Conference, 2009. <https://doi.org/10.1109/aspdac.2009.4796552>  
   The same without a restriction on the synthesis.
38. **`p679`** Cong, Wu. *Optimal FPGA mapping and retiming with efficient initial state computation.* IEEE Transactions on Computer-Aided Design of Integrated Circuits and Systems, 1999. <https://doi.org/10.1109/43.806805>  
   Mapping and retiming together, with the initial state computed. The start of a retimed circuit is the README's "past".
39. **`p680`** Cong, Wu. *An efficient algorithm for performance-optimal FPGA technology mapping with retiming.* IEEE Transactions on Computer-Aided Design of Integrated Circuits and Systems, 1998. <https://doi.org/10.1109/43.720312>  
   The algorithm behind it.
40. **`p676`** Cong, Fan, Zhang. *Architecture-level synthesis for automatic interconnect pipelining.* Proceedings of the 41st annual Design Automation Conference, 2004. <https://doi.org/10.1145/996566.996731>  
   Registers on wires decided during architectural synthesis.
41. **`LPF99`** Liu, Papaefthymiou, Friedman. *Maximizing performance by retiming and clock skew scheduling.* Proceedings of the 36th annual ACM/IEEE Design Automation Conference, 1999. <https://doi.org/10.1145/309847.309919>  
   Retiming and clock skew together as a mixed-integer program; the README treats potentials as skews.

## Part 2. Open copies that were read in full since this list was first written

42. **`The21`** Theyssier. *The Mirage of Universality in Cellular Automata.* arXiv:2112.01090, 2021. <https://arxiv.org/abs/2112.01090>  
   Read. An automaton in two dimensions is intrinsically universal exactly when it simulates AND and OR circuits repeatably.
43. **`GMRT11`** Goles, Meunier, Rapaport and others. *Communication complexity and intrinsic universality in cellular automata.* Theoretical Computer Science, 2011. <https://doi.org/10.1016/j.tcs.2010.10.005>  
   Read. Necessary conditions for intrinsic universality, in one dimension only; no test on a rule table.
44. **`BMO18`** Becker, Maldonado, Ollinger and others. *Universality in Freezing Cellular Automata.* arXiv:1805.00059, 2018. <https://arxiv.org/abs/1805.00059>  
   Read. Negative results for freezing automata, for universality within that class.
45. **`SB08`** Sapin, Bull. *Evolutionary Search for Cellular Automata Logic Gates with Collision-Based Computing.* Complex Systems, 2008. <https://doi.org/10.25088/complexsystems.17.4.321>  
   Read. The rule is searched; a rule is tested on one collision; AND gates only.
46. **`CHH17`** Cruz-Filipe, Heule, Hunt and others. *Efficient Certified RAT Verification.* Lecture Notes in Computer Science, 2017. <https://doi.org/10.1007/978-3-319-63046-5_14>  
   Read. The LRAT format and its verified checkers.
47. **`LRD22`** Lee, Riener, Micheli. *Beyond local optimality of buffer and splitter insertion for AQFP circuits.* Proceedings of the 59th ACM/IEEE Design Automation Conference, 2022. <https://doi.org/10.1145/3489517.3530661>  
   Read. Buffer and splitter insertion as scheduling; exact by SMT up to 880 gates.
48. **`TD23`** Calvino, Micheli. *Depth-Optimal Buffer and Splitter Insertion and Optimization in AQFP Circuits.* Proceedings of the 28th Asia and South Pacific Design Automation Conference, 2023. <https://doi.org/10.1145/3566097.3567895>  
   Read. Depth-optimal insertion; retiming as a heuristic when fan-out is limited.
49. **`BD24`** Bairamkulov, Micheli. *Towards Multiphase Clocking in Single-Flux Quantum Systems.* 2024 29th Asia and South Pacific Design Automation Conference (ASP-DAC), 2024. <https://doi.org/10.1109/asp-dac58780.2024.10473879>  
   Read. n phases: throughput divided by n, registers divided by n.
50. **`BYD24`** Bairamkulov, Yu, Micheli. *Unleashing the Power of T1-cells in SFQ Arithmetic Circuits.* Proceedings of the 61st ACM/IEEE Design Automation Conference, 2024. <https://doi.org/10.1145/3649329.3658267>  
   Read. A cell whose three inputs must arrive in three different stages.
51. **`ALR26`** Aviles, Liu, Razmkhah and others. *RIVERPlace: Repairing Interconnect Violations with Efficient Retiming and Incremental Placement for AQFP Circuits.* arXiv:2608.13780, 2026. <https://arxiv.org/abs/2608.13780>  
   Read. Wires longer than the driver allows; buffers on every edge of a cut keep balance.
52. **`Epp02`** Eppstein. *Searching for Spaceships.* More Games of No Chance, Cambridge University Press, 2002. <https://doi.org/10.1017/9781316135167.031>  
   Read. Search over a de Bruijn graph; no claim of non-existence.

## Already cited in the README from the abstract alone

The README's Sections 3.2 and 6 rest on these abstracts. The first three carry statements of
the README's argument and are worth the full text; the rest name techniques.

- Leiserson, Saxe. *Retiming synchronous circuitry.* Algorithmica 6, 1991. <https://doi.org/10.1007/BF01759032>
  (an MIT report of the same title is open). The README uses its result on retiming for the
  least number of registers.
- Lin, Messerschmitt. *Finite state machine has unlimited concurrency.* IEEE Trans. Circuits and
  Systems 38 (5), 1991. <https://doi.org/10.1109/31.76483> The README's look-ahead rests on it.
- Parhi, Messerschmitt. *Static rate-optimal scheduling of iterative data-flow programs via
  optimum unfolding.* IEEE Trans. Computers 40 (2), 1991. <https://doi.org/10.1109/12.73588>
  The iteration bound.
- Touati, Brayton 1993; Fishburn 1990; Dasdan, Gupta 1998; Parhi 1991; Parhi, Wang, Brown 1992;
  Burleson and others 1998; Cong, Ding 1994; Avižienis 1961; Trivedi, Ercegovac 1977; van Eijk
  2000 (all IEEE): the links are in the README's reference list.

