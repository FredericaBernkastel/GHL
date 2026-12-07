# Compiled networks for the Life-like rules, 2026-12-06 and 2026-12-07

`ruletable2netlist` compiled each Life-like rule of the suite into a gate network and set it against GHL's adder tree, which evaluates every Life-like rule by counting neighbours. The work ran in `research/out/life`, which git does not keep. These files are copied from there: the inputs, the chosen networks, their summary and the scripts.

| File | What |
|---|---|
| `life.tsv` | per network: the suite's rules it serves, the adder tree's gates, depth and operations, the compiled network's, and where the optimiser started (from the table or from the adder tree) |
| `networks/` | the best network per rule, each proven equal to the rule on all 512 neighbourhoods |
| `tables/` | the inputs: each rule as a Golly rule table without symmetries, listing the neighbourhoods (of 512) where the cell changes |
| `adder/` | the crate that writes GHL's adder trees as netlists (`adder/nets`), the optimiser's second starting point; `cargo run --release -- nets B3/S23 ...` from this folder |
| `run2.ps1` | the optimiser runs: every table from both starting points, seeds 3, 4 and 5, 180 s each, three at a time at idle priority (`r2n.exe` is `ruletable2netlist`'s release binary) |
| `collect.py` | picks each rule's best run (fewest gates, then least depth) and writes `life.tsv` |

A rule with B0 runs as rules without it, as Golly converts it: one complemented rule where it also has S8, two in turn where it has not. So 11 networks serve the suite's nine rules: B03/S23 runs as B1245678/S0145678 and B56/S58, B0125/S0135 as B34678/S24678 and B3578/S3678, B0/S as B12345678/S012345678 and B/S8, B0/S8 as B12345678/S01234567, and B0123478/S01234678 as B3/S23.

Three networks are embedded in GHL as the GPU's form of their rule, byte for byte the files in `networks/`: B36/S23, B3678/S34678 and B1357/S1357 (`ghl/src/rule/generated/tables/Life-*.netlist`; the paper's Table I). B3/S23's network tied the adder tree on the GPU and is not embedded, and neither are the seven networks that serve the rules with B0. On the CPU every Life-like rule keeps its adder tree.

The scripts ran in `research/out/life` and name that folder. Not copied: `runs/` (every optimiser run's netlist and log, 330 files, 6.2 MB), the first pass, which compiled the suite's rules as written, B0 rules included, with one seed, superseded versions and the adder crate's build.
