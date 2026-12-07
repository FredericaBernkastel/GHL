# Rule files

The rule files the paper and the harness use come from other repositories, read from the submodules below `research/` at fixed commits; [`external.tsv`](external.tsv) lists them, and `research/tools/sources.py` takes each out into `research/out/rules` under the rule's own name (`python research/tools/sources.py`), the folder `bgolly -s` and the scripts read:

| Rule | From | Note |
|---|---|---|
| Hutton32 (Tim Hutton) | `research/ruletablerepository/downloads/Hutton32.table` | |
| Hutton32b | `research/hutton32-computer/doc/Hutton32b.rule` | |
| Nobili32 (Renato Nobili) | `research/ruletablerepository/downloads/Nobili32.table` | generated from Golly's built-in Nobili32 |
| JvN29 (John von Neumann's 29-state rule) | `research/ruletablerepository/downloads/JvN29.table` | generated from Golly's built-in JvN29 by `make-ruletable.cpp` |
| Blocks_and_Walls, MRM, Particles, SimpleParticles, WWEJ3, WireWorldMarked | zips of the Rule Table Repository (`research/ruletablerepository/downloads`) | rules of an older Golly's folder (Golly 3.2) that Golly 5.1's lacks |
| LifeHistory | Golly's git at `29af74c3`, the parent of the commit that removed it (`research/golly`) | Golly 5.1 runs LifeHistory with its Super algorithm instead |

Golly's own rule files are in its git's `Rules` folder (`research/golly/Rules`, Golly 5.1's). These four tables and the Golly 3.2 rules were copies here, the first four byte for byte; `research/patterns/moved.tsv` maps the old paths.

`CompParticles.rule` stays here: a rule of the older Golly's folder that no public repository holds, kept because GHL embeds a network compiled from it.

Golly runs Hutton32 and Nobili32 with its built-in JvN algorithm (`-a JvN`); `Nobili32.table` runs Golly's `Self-Rep/JvN/codon4-auto-retract.rle` (in `research/golly/Patterns`) in ghl's edge cases.
