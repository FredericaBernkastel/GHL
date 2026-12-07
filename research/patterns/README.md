# Patterns used in `paper.md`

The patterns the paper measures. Those of other repositories are read from the submodules below `research/` (Golly's git, the Rule Table Repository, Hutton32-Computer, each at a fixed commit), and only the rest is kept here. Paths are relative to this folder; `reproduce.sh` runs from `research/` and refers to them as `patterns/…`, `hutton32-computer/…` and `golly/Patterns/…`.

A pattern runs under the rule named in its header (`cmd_stats.rs: variant_for`), which is the rule Golly runs it with; a two-state macrocell file without a rule line runs as Life (B3/S23), as Golly reads it. The canonical tables of Hutton32 and Hutton32b come from the Rule Table Repository and Hutton32-Computer ([`../rules`](../rules) says where); Life is built from its B/S notation (`src/ca.rs`).

| File | Rule | Bounding box | Targets of `reproduce.sh` that use it |
|---|---|---|---|
| `../hutton32-computer/advanced counter v2.rle` | Hutton32b | 191 × 197 | golly, miss-rates, sparse, head2head, sweep-ops, floors, cond-miss, engine-choice, controller, counter-work, bitplane-content, bitplane-sizes, tile, reprice |
| `../hutton32-computer/component-basis.rle` | Hutton32b | 471 × 718 | miss-rates |
| `../hutton32-computer/16x16 movie/16x16 movie.mc` | Hutton32 | 2182 × 2620 | golly, miss-rates, head2head, engine-choice, reprice |
| `../hutton32-computer/32x32 movie/32x32 movie.mc` | Hutton32b | 928 × 1513 | golly, miss-rates, head2head, sweep-ops, cond-miss, engine-choice, controller, reprice |
| `../hutton32-computer/misc/BIN2BCD.rle` | Hutton32b | 348 × 350 | miss-rates, head2head |
| `../hutton32-computer/misc/chaotic.rle` | Hutton32b | 151 × 132 | lut-content, golly, miss-rates, head2head, sweep-ops, floors, cond-miss, engine-choice, controller, bitplane-content, tile, reprice |
| `../hutton32-computer/misc/squares.rle` | Hutton32 | 650 × 423 | lut-kernel, golly, miss-rates, head2head, cond-miss, engine-choice, controller, bitplane-sizes, tile, reprice |
| `../hutton32-computer/misc/Segmented ROM (256k).mc` | Hutton32b | 876 × 615 | golly, miss-rates, head2head, engine-choice, reprice |
| `../hutton32-computer/misc/serial display (32x32).mc` | Hutton32b | 938 × 1824 | golly, miss-rates, head2head, sweep-ops, engine-choice, controller, reprice |
| `../hutton32-computer/misc/parallel display (16x16).mc` | Hutton32 | 1141 × 537 | golly, miss-rates, head2head |
| `../hutton32-computer/misc/efficient_demultiplexer.mc` | Hutton32 | 948 × 610 | golly, miss-rates, head2head |
| `../hutton32-computer/misc/weird designs/cpu.mc` | Hutton32 | 384 × 430 | miss-rates, head2head |
| `misc/extra/lotr1.ANSI-1M.rle` | Hutton32b | 3095 × 3059 | golly, rom-kernels, miss-rates, sweep, sweep-tiles, bitplane-content, bitplane-sizes, tile |
| `misc/extra/lotr1.PPMd-244K.rle` | Hutton32b | 1548 × 1461 | miss-rates, sweep-ops, floors, cond-miss, engine-choice, controller, reprice |
| `../golly/Patterns/Self-Rep/JvN/Hutton-replicator.rle` | Hutton32 | 3129 × 4 at generation 0 | golly, batches, head2head |
| `presets/hutton32b_8bit_counter.rle` | Hutton32b | 191 × 197 | lut-kernel, cpu-bench; the default pattern of the harness and of `bitslice/bench` |
| `presets/hutton32_8bit_counter_old.rle` | Hutton32 | 633 × 449 | lut-kernel (tiled into the large grids) |
| `../golly/Patterns/Life/Signal-Circuitry/Unit-Life-Cell-512x512.rle` | B3/S23 | 511 × 511 | life-kernels, life-golly, life-h2h, life-sweep, life-sparse, life-floors |
| `../golly/Patterns/HashLife/Metacell/metapixel-galaxy.mc.gz` | B3/S23 | 30720 × 30720 | life-h2h |
| `../golly/Patterns/HashLife/Eventful/ruler.mc` | B3/S23 (no rule line) | 169 × 116 | life-h2h |
| `../golly/Patterns/HashLife/Eventful/wedge-grow.mc` | B3/S23 (no rule line) | 16193 × 15089 | life-h2h |
| `../golly/Patterns/HashLife/Eventful/gotts-dots.mc` | B3/S23 (no rule line) | 187 × 39 | life-h2h |
| `../golly/Patterns/HashLife/Eventful/metacatacryst.mc` | B3/S23 (no rule line) | 59739 × 14663 | life-h2h |
| `../golly/Patterns/HashLife/Eventful/catacryst.mc` | B3/S23 (no rule line) | 2555 × 1772 | life-h2h |
| `../golly/Patterns/HashLife/Eventful/mosquito5.mc` | B3/S23 (no rule line) | 2754 × 650 | life-h2h |
| `../golly/Patterns/HashLife/Eventful/jagged.mc` | B3/S23 (no rule line) | 125 × 67 | life-h2h |
| `../golly/Patterns/HashLife/Eventful/totalperiodic.mc` | B3/S23 | 56 × 60 | life-h2h |

Sources:

* The rows that start `../golly/Patterns/` are Golly's own patterns, read from its git, the submodule [`../golly`](../golly) (Golly's repository at commit `53bdb74e`, which holds exactly the patterns and rules of Golly 5.1). They were copies here before; [`moved.tsv`](moved.tsv) maps every removed copy to its file in the submodule, for the logs written before. A gzipped one is unpacked into `research/out/unpacked` by the scripts that read it (`tools/sources.py`). The random soups of the Life targets are not files: `ca-research life-soup` draws them from a fixed hash and a seed.
* The rows that start `../hutton32-computer/` are files of Hutton32-Computer, read from the submodule [`../hutton32-computer`](../hutton32-computer) at commit `f767939`, of which the Hutton32 folder of the Golly installation the paper used (`Patterns/Hutton32`) was a clone. They were copies here, with CRLF line ends where the repository has LF. `misc/extra/`, the two ROMs, is not committed in that repository and stays here.
* `presets/*.rle` are the two palette-PNG presets of the archived app (`archive/doc/hutton32b_8bit_counter.png`, `archive/doc/hutton32_8bit_counter_old.png`; one pixel per cell) converted to Golly RLE with `ca-research export` (the first one earlier with `bitslice/png_to_rle.py`, which gives the same file). For each, `ca-research fingerprint` gives the PNG and the RLE the same population, bounding box and hash, and `tools/head2head.py` shows Golly and the reference engine in the same state after 65,536 generations, so Golly loads them as the harness does.
* The two presets are different patterns from `advanced counter v2`: the Hutton32b one has the same bounding box but 24,449 live cells against 24,058.

* The patterns of an older Golly's Patterns folder (Golly 3.2, with folders of its own) that Golly 5.1's lacks were copies here too. bench-xl (`tools/bench_xl_suite.py`) now takes the 51 of them that a public repository holds from there, as [`external.tsv`](external.tsv) lists them: Golly's git at older commits, the Rule Table Repository and Hutton32-Computer, the submodules [`../ruletablerepository`](../ruletablerepository) and [`../hutton32-computer`](../hutton32-computer) (`tools/sources.py` takes a file out of a zip or an older commit into `research/out/unpacked`). The other 29 are no longer measured; [`moved.tsv`](moved.tsv) lists all 80 and every other removed copy. Their rules: [`../rules/external.tsv`](../rules/external.tsv). `sparse/` holds the two sparse universes of the overview's panel 5 ([`sparse/README.md`](sparse/README.md)).
