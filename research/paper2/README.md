# The source of `paper.md`

`paper.md` at the repository's root is generated. Its source is `paper_src.md` in this folder; edit that, never `paper.md`.

## Build

From the repository's root (set `PYTHONIOENCODING=utf-8` on Windows):

```
python research/paper2/build_paper.py research/paper2/paper_src.md paper.md
python research/paper2/reflink.py paper.md
```

`build_paper.py` numbers the tables (`**TABLE {T:key}.**`), resolves the citations (`[@key]`) in the order of their first use and writes the reference list from its `REFS` dictionary, which is the bibliography. `reflink.py` turns inline links into reference-style definitions at the end of the file.

## LaTeX for arXiv

The same source typeset as an IEEE paper (IEEEtran, journal, A4), from the repository's root:

```
python research/paper2/build_tex.py --compile
```

`build_tex.py` writes `arxiv/paper.tex` and, through `fig_pdf.py`, the figures as PDF into `arxiv/figures/`: Chrome or Edge prints each SVG at its own size, as vectors with the fonts embedded, and cuts `ghl_overview.svg` into three parts of a page each, at the rules between its panels and once inside panel 4 (the header with panels 1 and 2; panel 3 with panel 4's tiles; panel 4's block diagram with panel 5), as large as the page allows. The folder `arxiv/` is the whole submission and is not kept in git. Citations, table numbers and equation numbers follow `build_paper.py`, whose `REFS` it reads; a link to a file of this repository goes to GitHub at the commit checked out (`--ref` names another, such as a tag), so that commit must be pushed before the links work, and a link into a submodule goes to the pinned commit. Display equations too wide for a column are broken as `EQ_BREAKS` lists. The appendix's table is set after the appendix's text, across both columns (`cuted`'s `strip`; `TABLES_IN_PLACE`), one size larger, closing the appendix's page, since as a float it would land among the references. The acknowledgment and the references begin a new page, and `--compile` balances the columns of the last page: it reads the compiled last page and adds `\IEEEtriggeratref` at the reference where its second half begins. The class runs at 9 points, which Plex's tall lower case makes about as large to the eye as IEEE's usual 10-point Times. The fonts are IBM Plex Sans for the text and IBM Plex Mono for code (`plex`), with sans-serif mathematics: `newtxsf`'s symbols, and letters, digits, Greek and operator names from Plex Sans through `mathastext`; all of them are in the TeX Live that arXiv compiles with. Plex has no small capitals, which IEEEtran asks for: section headings are set in bold and one size larger instead (subsections in bold italics), and table captions upright. Figure captions are in italics, one size below the class's. Citations are superscript numbers in brackets, in Plex Mono, one pair to a group such as [13–16] (`cite` with `superscript`), placed after the punctuation that follows them; the reference list keeps IEEE's bracketed numbers. The pseudocode of Algorithms 1 and 2 is highlighted by the converter itself (`alltt` and `xcolor`; arXiv cannot run `minted`): keywords where they begin a statement, comments and notes in grey italics, line numbers dimmed. `--compile` runs `pdflatex` in `research/out/latex/`, reports overfull lines and LaTeX warnings, and leaves `research/out/paper.pdf`, `research/out/ghl-arxiv.tar.gz` (the upload) and `research/out/arxiv-metadata.txt` (title and abstract in the plain text of arXiv's form).

## Checks

```
python research/paper2/check_links.py paper.md
python research/paper2/check_cites.py
python research/paper2/lint_paper.py paper.md research/paper2/old_paper.md
python research/paper2/check_math.py paper.md
```

`check_links.py` reports links whose target is missing, `check_cites.py` (which reads `paper.md` from the current directory) citations without an entry and entries never cited, `lint_paper.py` math that GitHub's Markdown would break and the numbers that the first paper (`old_paper.md`) did not have, and `check_math.py` the abstract's length and the numbering of the display equations. `wordcount.py paper.md [older.md]` counts the words of prose per section, beside those of an older build if one is given (a paragraph is one line, so the line counts of a diff say nothing about length). `tex_check.py paper.md out.tex` writes every math span into a TeX file for `pdflatex` to parse; `render_math.py` writes them as a page. What these two produce goes to `render/`, which is not kept in git.

## Editing

`apply_patch.py PATCH.txt` applies a patch of `@@@ REPLACE`, `@@@ BEFORE` and `@@@ RANGE` directives to `paper_src.md` (a paragraph is one line, so the start of a line names it). The patches applied so far are kept as `patch_v3_*.txt`. The round after them (compact prose, the overview merged into the section on the race, the case for circuits over branches and tables) replaced the body wholesale and left the Formalization's equations as they were; `git log -p paper_src.md` shows it.

## What else is here

The rest records how the source came to be and is not needed for a build: `outline.md`; the drafts before two rounds of edits (`paper_src_before_fill.md`, `paper_src_v2_before_polish.md`); `implementation_before.md`, the state of `implementation.md` before the first design's sections moved into it; and scripts that were run once (`edit_*.py`, `fill_placeholders.py`, `move_old_paper.py`, `refs_to_s10.py`, `check_suite.py`, `check_targets.py`, `list_unlinked.py`).

## Figures

The captions in the paper say what a figure shows. Which script draws it, and from which data and logs, is recorded here; Appendix A of the paper gives the commands. Nothing in any figure is drawn by hand. Paths are from the repository's root, logs are in `research/logs/2026-11-29/` unless a folder is given.

| Figure | File in `research/figures/` | Drawn by | From |
|---|---|---|---|
| Fig. 1, GHL at a glance | `ghl_overview.svg` | `research/tools/fig_overview.py`; panel 4 by `research/tools/fig_gpu_tiles.py`; panels 1, 2 and 5 and the cells of panel 3 by `research/tools/ghl_diagram.py` | see below |
| Fig. 2, one rule three ways | `fig_rule_cost.svg` | `research/tools/fig_rule.py` | `research/out/figparts/` (written by `ghl/examples/figparts.rs`: the cells, the table entries they address), `ghl/src/rule/generated/hutton32b.netlist` and the icons of `Hutton32b.rule`; rates from `research/logs/2026-12-01/rule-forms-gpu.txt` and `rule-forms-cpu.txt` (`research/reproduce.sh rule-forms-gpu rule-forms-cpu`: the first design's harness running GHL's 317-gate network, emitted into `research/bitslice/current/` by `bitslice/emit.py` and `scalar.py`, log `bitslice-current-emit.txt`); cache sizes from `research/logs/2026-11-30/cpu-caches.txt` (`research/tools/cpu_caches.py`) |
| Fig. 3, a table becomes a network | `fig_circuits.svg` | `research/tools/fig_rule.py` | `ghl/src/rule/generated/` (JvN29's netlist and `JvN29.table`; the four networks of other rules in `tables/`), `research/logs/2026-12-01/rule-compile.txt` (`ruletable2netlist --check` and `--raw` on the four tables of von Neumann's family), `research/logs/2026-11-29/rule-optimise-jvn29.txt` (the run from JvN29's table, 129 gates), `research/logs/2026-12-01/circuits/rule-optimise-jvn29-continued.txt` (the batch run that continued it to the 128 gates embedded now) and `research/logs/2026-12-01/circuits/summary.tsv` (the batch's results for the four other rules) |
| Fig. 4, plain cells on the CPU | `fig_cpu_cells.svg` | `research/tools/fig_cpu.py` | `research/out/figparts/` (`ghl/examples/figparts.rs`: the tiles' and the events' own counts, cells at the moments shown) |
| Fig. 5, what the GPU costs | `fig_gpu.svg` | `research/tools/fig_results.py` | `research/logs/2026-12-01/ghl-gpubench.txt`, written by `ghl/examples/gpubench.rs` with the circuits of Table I |
| Fig. 6, the race on one pattern | `fig_race.svg` | `research/tools/fig_overview.py` (`build_race`) | `ghl-squares-runlength.tsv`, `research/logs/2026-11-30/ghl-squares-runlength-4m.tsv` (2^22 generations, timed once the memo engine kept to its memory limit), both measured with the 318-gate predecessor of Hutton32b's network; the states from `ghl/examples/figdata.rs` |
| Fig. 7, cases of every kind of rule | `fig_suite.svg` | `research/tools/fig_results.py` | `research/logs/2026-12-01/ghl-vs-golly-suite.tsv` (the suite, `vs_golly.py --ghl auto,gpu`, the circuits of Table I) and `bench-xl.tsv` beside it; every final-state comparison is in them |
| Fig. 8, bench-xl | `fig_bench_xl.svg` | `research/tools/fig_results.py` | `research/logs/2026-12-01/bench-xl.tsv` (`research/tools/bench_xl.sh`; the suite from `research/tools/bench_xl_suite.py`), its five 2^20-generation loop rows replaced by `bench-xl-nostate.tsv` (timed without the fingerprint, which visits every cell of their colonies), and `research/logs/2026-12-02/bench-xl-cells.tsv` (`research/tools/bench_xl_cells.py`: every pattern's bounding box as loaded); two plots of the same marks, the ratio of the times by Golly's time and GHL's cell-updates per second by GHL's time, both configurations on each, a case's two marks joined |

The data of Fig. 1, panel by panel:

* Panels 1, 2 and 5 and the cells of panel 3 come from the measurement harness's data and logs, with which the data written by GHL's library (`ghl/examples/overview.rs`) agree key by key.
* The quadtree, the memo's requests and tables, the floor windows, the light cone and panel 4's tiles come from `ghl/examples/figdata.rs`, which checks them against the engines' own counters and the GPU's final state against the host's.
* The bandwidths of panel 4's block diagram come from `research/src/cmd_mem.rs` (log `research/logs/2026-11-30/gpu-mem.txt`).
