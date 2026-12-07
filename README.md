# GHL

**Racing HashLife Against Bit-Sliced Plain-Cell Engines for Exact Cellular Automata on the CPU and GPU.**

![GHL at a glance: the universe as a quadtree, the race of three exact engines, the memo, plain cells on CPU and GPU, and the rule as a circuit](research/figures/ghl_overview.svg)

## Repository

| Part | What it is | Documentation |
|---|---|---|
| [`paper.md`](paper.md) | The paper itself. | |
| [`ghl/`](ghl) | Reference implementation: engines, race, host and GPU (wgpu) back ends | [README](ghl/README.md) |
| [`ruletable2netlist/`](ruletable2netlist) | Compiler from a Golly rule table to a verified, optimised gate network (netlist, WGSL, Rust) | [README](ruletable2netlist/README.md) |
| [`ca-rule/`](ca-rule) | Rule formats shared by the crates: neighbourhoods, rule tables, netlists | [crate docs](ca-rule/src/lib.rs) (`cargo doc -p ca-rule --open`) |
| [`ui/`](ui) | `ghl-ui`, the interface (Windows; a workspace of its own) | [specification](ui/spec.html) (open in a browser), [design notes](ui/docs) |
| [`research/`](research) | Measurement harness, figures, logs, patterns and rules, paper's source | [paper source](research/paper2/README.md), [patterns](research/patterns/README.md), [rules](research/rules/README.md), [circuit batch](research/batch/README.md) |
| [`archive/`](archive) | The old 2022 concept of proof | [readme](archive/readme.md) |
| [`implementation.md`](implementation.md) | Engineering record: attempted designs, their measurements, decisions | |

Patterns and rules come from three git submodules, each pinned to a commit:

| Submodule | Source |
|---|---|
| [`research/golly`](research/golly) | [Golly](https://sourceforge.net/p/golly/code/)'s repository at the commit of Golly 5.1 |
| [`research/ruletablerepository`](research/ruletablerepository) | The [Rule Table Repository](https://github.com/GollyGang/ruletablerepository) |
| [`research/hutton32-computer`](research/hutton32-computer) | [Hutton32-Computer](https://github.com/FredericaBernkastel/Hutton32-Computer), the 32-state machines |

## Getting started

Building needs Rust; the GPU engines need a GPU with Vulkan or DX12. The research harness also
needs Python 3 and, for the comparisons, Golly 5.1's `bgolly`.

```sh
git clone --recurse-submodules https://github.com/FredericaBernkastel/GHL
cd GHL
cargo build --release      # ca-rule, ruletable2netlist, ghl
cargo test --release
```

Compile a rule table into a gate network:

```sh
cargo run --release -p ruletable2netlist --bin ruletable2netlist -- research/hutton32-computer/doc/Hutton32b.rule --seconds 60 --out circuits/
```

Using `ghl` as a library is shown in [its README](ghl/README.md#using-it).  
The GUI builds from its own folder: `cd ui && cargo run --release`.

## License

GHL is dual-licensed. `ca-rule` and `ruletable2netlist` are under the [MIT license](ca-rule/LICENSE),
the other crates and code under the [GNU AGPL-3.0](LICENSE); work by other authors keeps its own
license. To use the AGPL parts in closed-source software, see [commercial licensing](COMMERCIAL.md).

The paper ([`paper.md`](paper.md), its source [`paper_src.md`](research/paper2/paper_src.md) and its
figures in [`research/figures`](research/figures)) is under [CC BY 4.0](research/paper2/LICENSE); the
scripts that build it are code.

## Citation

If you use GHL, please cite the paper:

<!-- Fill in the arXiv identifier (eprint, doi, url) and year once arXiv assigns them;
     primaryClass must match the category chosen on submission. -->

```bibtex
@misc{liserotte2026ghl,
  author        = {{Liserotte W.}},
  title         = {{GHL}: Racing {HashLife} Against Bit-Sliced Plain-Cell Engines for Exact Cellular Automata on the {CPU} and {GPU}},
  year          = {2026},
  eprint        = {XXXX.XXXXX},
  archivePrefix = {arXiv},
  primaryClass  = {cs.DC},
  doi           = {10.48550/arXiv.XXXX.XXXXX},
  url           = {https://arxiv.org/abs/XXXX.XXXXX}
}
```
