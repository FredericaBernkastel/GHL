"""Two working lists for the user: queries for zbMATH Open, and works worth reading in full text.
Citations come from the records already fetched (refs-final.json, screen-pool.json), not typed.

usage: python -I lr_lists.py DATA_DIR DOC_DIR      (research/sources/litreview and research)
"""
import json
import os
import re
import sys

sys.stdout.reconfigure(encoding="utf-8", errors="replace")
OUT = sys.argv[1]
DOC = sys.argv[2] if len(sys.argv) > 2 else OUT
refs = json.load(open(os.path.join(OUT, "refs-final.json"), encoding="utf-8"))
pool = {r["s"]: r for r in json.load(open(os.path.join(OUT, "screen-pool.json"), encoding="utf-8"))}
qs = json.load(open(os.path.join(OUT, "queries-by-theme.json"), encoding="utf-8"))


def cite(key):
    """Short citation and link from a record."""
    if isinstance(key, int):
        r = pool[key]
        au = r.get("authors") or []
        names = ", ".join(a.split()[-1] for a in au[:3]) + (" and others" if len(au) > 3 else "")
        doi = (r.get("doi") or "").replace("https://doi.org/", "")
        link = ("https://doi.org/" + doi) if doi else (("https://arxiv.org/abs/" + r["arxiv"]) if r.get("arxiv") else "")
        return "%s. *%s.* %s, %s." % (names, re.sub(r"\s+", " ", r.get("title") or "").rstrip("."), (r.get("venue") or "").strip(), r.get("year")), link
    r = refs[key]
    au = r.get("authors") or []
    names = ", ".join(a.split()[-1] for a in au[:3]) + (" and others" if len(au) > 3 else "")
    cont = (r.get("container") or "").replace("&amp;amp;", "&").replace("&amp;", "&")
    link = r.get("url") or (("https://arxiv.org/abs/" + r["arxiv"]) if r.get("arxiv") and r.get("type") == "preprint" else "https://doi.org/" + str(r.get("doi")))
    return "%s. *%s.* %s, %s." % (names, (r.get("title") or "").rstrip("."), cont, r.get("year")), link


# ------------------------------------------------------------------ zbMATH
Z = []
Z.append("""# Queries for zbMATH Open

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
""")
SECT = [
    ("A. Speed of computation in a cellular automaton (the review found no work on the least latency of a fixed Boolean function)", [
        'cc:68Q80 & ("Boolean function*" | "Boolean circuit*" | "logic* gate*") & (time | delay | depth | latency)',
        'cc:68Q80 & "real time" & (recogni* | language*)',
        'cc:68Q80 & ("two-dimensional" | 2D) & "real time"',
        'cc:68Q80 & ("speed-up" | "speed up" | "speedup" | acceleration)',
        'cc:68Q80 & signal* & (speed | "minimal time" | construct*)',
        'cc:68Q80 & ("firing squad" | synchroni*) & (minimal | optimum | "lower bound")',
        'cc:68Q80 & ("light cone" | "speed of light" | causal*)',
        '"iterative array*" & "real time"',
        'cc:68Q80 & ("communication complexity" | bandwidth | "inter-cell")',
    ]),
    ("B. Circuits, components and compilers inside a cellular automaton", [
        'cc:68Q80 & (circuit* | "logic gate*" | wire*) & (construct* | embed* | implement*)',
        'cc:68Q80 & ("logic synthesis" | compil* | "design automation" | layout | placement | routing)',
        'cc:68Q80 & "von Neumann" & (29 | "signal crossing" | organ* | pulser | "transmission state*")',
        'cc:68Q80 & (Wireworld | "Game of Life") & (circuit* | "Turing machine" | comput*)',
        'cc:68Q80 & ("delay-insensitive" | asynchronous) & circuit*',
        '"cellular automat*" & ("collision-based" | glider*) & ("logic gate*" | adder | circuit*)',
        'cc:68Q80 & cc:(94C10 | 94C11 | 68W35 | 68Q06)',
        'cc:68Q80 & (serial | "bit-serial" | pipelin* | retiming | systolic)',
    ]),
    ("C. Universality of rules", [
        'cc:68Q80 & "intrinsic* universal*"',
        'cc:68Q80 & universal* & (survey | overview)',
        'cc:68Q80 & universal* & "von Neumann neighbo*"',
        'cc:68Q80 & universal* & (small | minimal | "number of states" | "few states")',
        'cc:68Q80 & universal* & (undecidab* | decidab*)',
        'cc:68Q80 & universal* & ("Boolean circuit*" | "logic* gate*" | "circuit simulation")',
        'cc:68Q80 & universal* & (Coq | Isabelle | HOL | Lean | "proof assistant" | "machine-checked" | "formal* verif*")',
        'cc:68Q80 & universal* & (search | evolutionary | genetic | automatic*)',
        'au:Banks & "cellular"',
        'au:Codd & "cellular automata"',
        'au:Ollinger & universal*',
        'au:Theyssier & (universal* | simulation)',
        'au:Morita & universal* & (reversible | "von Neumann")',
    ]),
    ("D. Construction and self-reproduction", [
        'cc:68Q80 & ("universal construct*" | "self-reproduc*" | "self-replicat*")',
        'cc:68Q80 & "von Neumann" & (implement* | Nobili | Pesavento | Burks | Thatcher)',
        'cc:68Q80 & construct* & ("construction universal*" | "constructing arm" | tape)',
    ]),
    ("E. Patterns and gates found by search", [
        'cc:68Q80 & (SAT | satisfiab* | "model checking" | "constraint*") & (pattern* | glider* | spaceship* | oscillator* | gate*)',
        'cc:68Q80 & (evolutionary | genetic) & (glider* | "logic gate*" | universal*)',
        '("exact synthesis" | "optimal circuit*") & (SAT | satisfiab*) & (Boolean | logic)',
    ]),
    ("F. Synthesis with proofs (zbMATH covers CAV, ITP, CPP, FMCAD and the Journal of Automated Reasoning)", [
        '("logic synthesis" | "hardware synthesis" | "high-level synthesis") & ("formal* verif*" | "proof assistant" | Coq | HOL | Isabelle | certif*)',
        '(placement | routing | layout) & hardware & ("theorem prov*" | "proof assistant" | Isabelle | Coq | HOL)',
        'retiming & (verif* | equivalen* | certif* | proof*)',
        '"equivalence checking" & (certificate* | "resolution proof*" | "proof-producing" | "proof producing")',
        '"model checking" & hardware & (certificate* | witness*) & ("k-induction" | invariant*)',
    ]),
    ("G. Timing as difference constraints (retiming, cycle ratio)", [
        'retiming & (placement | interconnect | wire* | "initial state*")',
        '("cycle ratio" | "cycle mean") & (retiming | clock | "iteration bound" | "data-flow")',
        '("wave pipelining" | "path balancing" | "C-slow")',
    ]),
]
for title, lines in SECT:
    Z.append("## " + title + "\n")
    Z.append("```text\n" + "\n".join(lines) + "\n```\n")

Z.append("""## Works whose zbMATH review would replace a missing abstract

These are in the review by their record alone, or by an abstract that says little. A review of
a few lines is enough to cite them properly. Search by title or author; the key in front is the
file name to use. The first seven are from the Soviet literature on homogeneous structures, of
which the review has titles only; for works of the 1970s zbMATH usually holds a real review.
The monograph comes first: its review may say what the field proved on circuits and on time.
Then three chapters of the volume of Burks 1970 whose reviews exist as scans only.
""")
REVIEWS = ["KPB90", "Pod78", "Pod75", "Mel71", "BC71", "Abr67", "Fet73", "Tha70b", "Bur70", "Hol70", "Ter12", 90, "Cod68", 836, 963, 59, "IKI22", "RCL98", 934, 943, "Muk68"]
DONE = "Smith 1972, Mazoyer and Reimen 1992, Terrier 1996, Mazoyer and Terrier 1999, Buckley and Mukherjee 2005, Pell 2006, Ollinger 2002, Neary and Woods 2006, Briceño and Rapaport 2021, Kutrib and Malcher 2011, Thatcher 1970 (universality), Podkolzin 1987, Kudryavtsev and Podkolzin 1991, Chistov 1971, Bityutskij, Kovalin and Chistov 1973, Ignatushchenko 1971"
for k in REVIEWS:
    c, link = cite(k)
    zbl = (refs[k].get("zbl") or refs[k].get("url", "").split("an:")[-1]) if isinstance(k, str) and (refs[k].get("zbl") or "an:" in refs[k].get("url", "")) else ""
    Z.append("- **`%s`** %s%s" % (k if isinstance(k, str) else "p%d" % k, c, (" Zbl " + zbl + ".") if zbl else ""))
import textwrap
Z.append("\n" + textwrap.fill("Done, and no longer listed: " + DONE + ". The entry of the volume of Burks 1970 holds no review.", 96))
Z.append("""
One more that the search did not find at all, named by a source it did find:

- R. Nobili, U. Pesavento. *Generalised von Neumann's automata.* 1996 (the extended rule that
  [Pesavento 1995] uses).
""")
Z.append("## The plain queries that the other databases got\n")
Z.append("O = OpenAlex, ar = arXiv, Cr = Crossref, Se = Semantic Scholar, HA = HAL; `!` = the database refused that query.\n")
NAMES = {"T0": "Circuits and compilers in cellular automata", "T1": "Synthesis and physical design with proofs", "T2": "Libraries and gates found by search",
         "T3": "Speed of logic and real-time computation", "T4": "Mapping, retiming and placement together", "T5": "Pipelining without a clock margin",
         "T6": "Universality of rules", "T7": "Construction and self-reproduction"}
for theme in sorted(qs):
    Z.append("**" + NAMES[theme[:2]] + "**\n")
    for q, dbs in qs[theme].items():
        tags = " ".join(sorted(set(d.replace("Op", "O").replace("zb", "").replace("DB", "") for d in dbs if not d.startswith("zb") and not d.startswith("DB"))))
        Z.append("- `%s` (%s)" % (q, tags))
    Z.append("")
open(os.path.join(DOC, "zbmath-queries.md"), "w", encoding="utf-8", newline="\n").write("\n".join(Z) + "\n")

# ------------------------------------------------------------------ wanted full texts
W = []
W.append("""# Works worth reading in full text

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
""")
PART1 = [
    ("First: these decide what the project may claim", [
        ("Pod87", "By its review: the time of realising Boolean functions in two-dimensional homogeneous structures, reduced to storing information for the least read-out time, with an asymptotically optimal solution. Five pages. Still to learn from the text: whether the structure is given or built for the purpose, asymptotic in what, the bound itself, and what it cites."),
        ("KP91", "A survey in English of the theory of homogeneous structures by two of its main authors, with a section on synthesis and one on the complexity of computations. Its results and its list of unsolved problems would say how much of the project's questions was asked there."),
        ("Chi71", "By its summary, an algorithm that embeds combinational circuits of elements with at most four inputs in planar homogeneous structures. The algorithm, the two ways of realising a structure that it considers, and whether delays enter."),
        ("BKC73", "By its review, any network embedded in a planar strip of NOR elements of width n + 2. Three pages: the construction, and how crossings are avoided."),
        ("CCTP08", "The abstract says the method, model checking that returns every arrangement on a grid that behaves as a given gate, was also applied to asynchronous cellular automata. Which automata, what was found (single gates or circuits), with what bounds and run times. It is the nearest prior work to finding a cell library by exact search."),
        ("Muk68", "The earliest general construction found: every regular event in von Neumann's automaton. How the finite automaton is given, how delays are made to agree (the abstract names McNaughton's \"slow but well-timed elements\"), the size of the result. It bears on Proposition 2 of the README."),
        ("Pel06", "The only work found that proves layouts of hardware in a proof assistant. What exactly is proved of a layout (no overlap, containment, connectivity), and whether any placement is automatic."),
        ("AL91", "The first verified logic synthesis found (Nuprl). What is proved, what stays trusted, and the cost. Known here through a survey's description only."),
        ("LXM26", "Placement and routing for sequential quantum-dot cellular automata with feedback under timing constraints. How the delay of a loop is tied to its registers (their \"absolute clock-step indices\"), whether anything is exact, how it compares with the cycle equation of README Section 3.2."),
        ("GSM26", "Wire detours inserted to make arrival times equal on a clocked grid. How the detours are chosen, whether parity matters, what is guaranteed. The same device as the README's padding by detours."),
        (674, "Retiming when wires have delay. The README says a layout is a retiming with every generation of wire a register; this is the nearest formulation in circuit design. The constraints and whether the problem stays polynomial."),
        (706, "Registers put on long wires, treated as retiming. Same reason; and how loops limit the result."),
        ("CM05", "Flip-flops on long wires lower the throughput when the netlist has loops. Their formula for the loss; compare with the README's bound on the period and with interleaving."),
    ]),
    ("Second: real time and universality (to test the gap on the speed of logic)", [
        ("Ter12", "A survey of language recognition by cellular automata. Whether any result is about a fixed function of a few bits, or about the constant in the time, and not about words of growing length."),
        ("MR92", "The linear speed-up theorem (known here by its title and record). What it says about constants: whether a constant number of generations can always be saved at the price of states. It would show that the \"speed of logic\" is a property of the rule and not of the function."),
        (90, "Signals as a tool of construction; whether signals of maximal speed carry computation."),
        ("MT99", "Which signals a one-dimensional automaton can build, and at which speeds."),
        ("Smi72", "The first paper on real-time recognition. For the definitions."),
        (576, "Hierarchies when a cell passes only a few bits to its neighbours, and a time hierarchy step by step (from the abstract of its conference version). The nearest results on what one more generation buys."),
        ("GG07", "A review of circuit universality in two dimensions: the list of rules shown universal by circuits, and what each proof needs of a rule."),
        (963, "Universality of Life with respect to Boolean circuits, Turing machines and cellular automata (by a machine summary of the record; unverified). The definitions: what a rule has to offer to simulate circuits."),
        ("IKI22", "A five-state automaton on the von Neumann neighbourhood said to simulate any combinational circuit (so a machine summary of the record says; unverified). How its circuits are laid out and timed."),
        ("BR21", "Necessary conditions for intrinsic universality from communication complexity, as a survey. The earlier paper of this line is for one dimension and gives no test on a rule table; whether the survey goes further."),
        ("Oll02", "A universal one-dimensional automaton with 6 states, by its zbMATH summary; the method of construction."),
    ]),
    ("Third: circuits built in cellular automata", [
        ("Hut10", "How the pattern of Codd's machine was produced (scripts or by hand), and how its four errors were found. The nearest account of building a large machine in a transmission-state automaton."),
        ("Pes95", "The extended rule and the components of the constructor; how timing was handled in the design."),
        ("BM05", "Whether signal-crossing organs of the 29-state automaton can be constructed; the crossing is one of the tiles a basis needs."),
        (59, "Delay-insensitive circuits in an asynchronous automaton on the von Neumann neighbourhood (4 states, by a machine summary of the record; unverified): the library of elements and how circuits are assembled from it."),
        ("LAP03", "The same with 5 states; the set of primitive elements."),
        ("TIP06a", "A construction-universal asynchronous automaton; its components."),
        ("NH21", "Life objects joined by a pattern that a SAT solver finds. The encoding, and whether anything is guaranteed."),
        ("Ren16", "A Turing machine in Life as a book. The chapters on fanout, takeout and synchronisation: routing and timing done by hand."),
        ("Sig89", "The rule of the 29-state automaton in 13 bits a cell, and its components simulated."),
    ]),
    ("Open copies that the repositories refused to scripts (they should open in a browser)", [
        ("Agin97", "A program that lays out circuits for a cellular automata machine from a netlist: chapter 5 (its section on the logic synthesis program) and appendix B. What it takes in and puts out, whether the rule is made with the circuit, how it places and routes. The nearest prior work to the whole project, known here by its abstract and by another paper on the machine."),
        ("Bon19", "A SAT solver built on the grid of Life: what is kept for each cell or block, the baseline, and whether it proves that patterns do not exist. Lessons for this crate's own solver."),
        ("Oll12", "Simulation of Boolean circuits in two dimensions, explained in detail: the elements a rule must offer and how delays are made to agree."),
        ("GGT24", "Real-time classes as circuits on a grid; whether anything concerns a fixed function or the constants of real time."),
        ("XLC19", "Any logic circuit in a 4-state automaton on the von Neumann neighbourhood: the set of elements, and whether circuits are laid out by a procedure."),
    ]),
    ("Fourth: equivalence under retiming, and retiming with mapping", [
        (279, "Equivalence of circuits after retiming and resynthesis by induction. The class of transformations for which it is complete."),
        (409, "The same without a restriction on the synthesis."),
        (679, "Mapping and retiming together, with the initial state computed. The start of a retimed circuit is the README's \"past\"."),
        (680, "The algorithm behind it."),
        (676, "Registers on wires decided during architectural synthesis."),
        ("LPF99", "Retiming and clock skew together as a mixed-integer program; the README treats potentials as skews."),
    ]),
    ("Methods taken over from field-coupled nanocomputing (not tried by this session; open copies may exist)", [
        ("HWW25b", "Post-layout optimisation in its scalable form: how gates are moved and rerouted, how cuts are found, and what keeps a layout valid. The README takes both passes over as compaction that keeps the timing."),
        ("HWW24c", "The removal of cuts of excess wire, two pages: the obstructions that protect gates, and the search for a cut."),
        ("WW22", "Routing of several signals by colouring the conflict graph of candidate paths: the encoding in SAT and its symmetry breaking, for the exact routing of a window."),
        ("HWW24a", "The search over partial layouts: its expansion, its cost and its pruning, for the placement in topological order."),
        ("WWS19b", "The construction by orthogonal graph drawing, the one that always ends: its rules of placement, for the first version of placement and routing."),
    ]),
]
PART2 = [
    ("The21", "Read. An automaton in two dimensions is intrinsically universal exactly when it simulates AND and OR circuits repeatably."),
    ("GMRT11", "Read. Necessary conditions for intrinsic universality, in one dimension only; no test on a rule table."),
    ("BMO18", "Read. Negative results for freezing automata, for universality within that class."),
    ("SB08", "Read. The rule is searched; a rule is tested on one collision; AND gates only."),
    ("CHH17", "Read. The LRAT format and its verified checkers."),
    ("LRD22", "Read. Buffer and splitter insertion as scheduling; exact by SMT up to 880 gates."),
    ("TD23", "Read. Depth-optimal insertion; retiming as a heuristic when fan-out is limited."),
    ("BD24", "Read. n phases: throughput divided by n, registers divided by n."),
    ("BYD24", "Read. A cell whose three inputs must arrive in three different stages."),
    ("ALR26", "Read. Wires longer than the driver allows; buffers on every edge of a cut keep balance."),
    ("Epp02", "Read. Search over a de Bruijn graph; no claim of non-existence."),
]
n = 0
W.append("## Part 1. Needs your access\n")
for head, items in PART1:
    W.append("### " + head + "\n")
    for k, why in items:
        n += 1
        c, link = cite(k)
        name = k if isinstance(k, str) else ("p%d" % k)
        W.append("%d. **`%s`** %s <%s>  \n   %s" % (n, name, c, link, why))
    W.append("")
W.append("## Part 2. Open copies that were read in full since this list was first written\n")
for k, why in PART2:
    n += 1
    c, link = cite(k)
    W.append("%d. **`%s`** %s <%s>  \n   %s" % (n, k, c, link, why))
W.append("""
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
""")
open(os.path.join(DOC, "wanted-fulltexts.md"), "w", encoding="utf-8", newline="\n").write("\n".join(W) + "\n")
print("zbmath-queries.md:", sum(len(l) for _, l in SECT), "structured queries,", len(REVIEWS), "works for reviews")
print("wanted-fulltexts.md:", n, "works (", sum(len(i) for _, i in PART1), "need the user,", len(PART2), "open )")
