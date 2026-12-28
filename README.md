<div align="center">
  <h1>GHL</h1>
  <p>Official Rust Implementation<br></p>
</div>

<div align="center">
  <a href="https://doi.org/10.5281/zenodo.24947676"><img src="https://zenodo.org/badge/DOI/10.5281/zenodo.24947676.svg" alt="DOI"></a>
  <img alt="GitHub License" src="https://img.shields.io/github/license/FredericaBernkastel/GHL">
  <a href="tools/lean-coverage/README.md"><img alt="Lean coverage" src="tools/lean-coverage/badge.svg"></a>
  <a href="https://github.com/FredericaBernkastel/GHL/actions/workflows/all-targets.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/FredericaBernkastel/GHL/all-targets.yml?label=CI"></a>
</div>

## Key features
- 🚀**Fast:** 3x-1000x faster cellular automata simulation on CPU and GPU. [[bench-ui]](research/figures/fig_bench_ui.svg), [[bench-xl]](research/figures/fig_bench_xl.svg)
- ⚛️**FUI interface:** native 500Hz, 1000+ nits HDR, state-of-the-art display support.
- ✅**Golly compatible:** `.rle`, `.mc`, `*.gz` pattern formats; [`.rule`, `.table`](https://github.com/gollygang/ruletablerepository/wiki/TheFormat) rule formats and plain [B/S notation](https://en.wikipedia.org/wiki/Life-like_cellular_automaton) for life-like family. More coming.
<br>

## 🌼✧˚⋆ Getting started

Using `ghl` as a library is shown in [its README](ghl/README.md#using-it).   
Building needs Rust; the GPU engines need a GPU with Vulkan or DX12. The research harness also
needs Python 3 and, for the comparisons, Golly 5.1's `bgolly`.
```sh
git clone --recurse-submodules https://github.com/FredericaBernkastel/GHL
cd GHL
cargo build --release      # ca-rule, ruletable2netlist, logic-synthesis, ghl
cargo test --release
```

Example: compile a rule table into a gate network:

```sh
cargo run --release -p ruletable2netlist --bin ruletable2netlist -- research/hutton32-computer/doc/Hutton32b.rule --seconds 60 --out circuits/
```

<details>
<summary>Logs and UI snapshots (Git LFS)</summary>

A clone leaves out the logs of the measurements and the UI tests' snapshots (300+ MB), which are kept in
[Git LFS](https://git-lfs.com). To rebuild the paper's figures and tables, or to run the UI's
snapshot tests, fetch them first:
```sh
git lfs pull --include="research/logs" --exclude=""          # figures and tables
git lfs pull --include="ui/tests/snapshots" --exclude=""     # snapshot tests
```

</details>

### 🖥️ GUI
Windows only; ~40% complete.  
You can download prebuilt binaries from the [releases](https://github.com/FredericaBernkastel/GHL/releases) page, or compile it yourself:
```sh
cd ui && cargo run --release
```

## Repository layout

- [`ca-rule/`](ca-rule) | ⚙️ Rule formats shared by the crates: neighbourhoods, rule tables, netlists.
- [`ruletable2netlist/`](ruletable2netlist) | ⚙️ Compiler from a Golly rule table to a verified, optimised gate network (netlist, WGSL, Rust).
- [`logic-synthesis/`](logic-synthesis) | ⚙️ Logic synthesis in cellular automata: from a circuit to a pattern of cells. A stub, planned.
- [`research/`](research) | 🔬🧬 Measurement harness, figures, logs, [patterns](research/patterns/README.md) and [rules](research/rules/README.md), [paper's source](research/paper2/README.md)
- [`paper.md`](paper.md) | 📑 The paper itself.
- [`ghl/`](ghl) | ⚙️ Reference implementation: engines, race, host and GPU (wgpu) back ends.
- [`ui/`](ui) | 🖥️ User interface (a workspace of its own) | [specification](ui/spec.html), [design notes](ui/docs)

Patterns and rules come from three git submodules, each pinned to a commit:

- [`research/golly/`](research/golly) | [Golly](https://sourceforge.net/p/golly/code/)'s repository at the commit of Golly 5.1
- [`research/ruletablerepository/`](research/ruletablerepository) | The [Rule Table Repository](https://github.com/GollyGang/ruletablerepository)
- [`research/hutton32-computer/`](research/hutton32-computer) | [Hutton32-Computer](https://github.com/FredericaBernkastel/Hutton32-Computer), the 32-state machines

## Platform support
✅ = done, 🛠️ = active development, ⚠️ = not tested, 🚧 = planned
|         | `ca-rule` | `ruletable2netlist` | `ghl` | `ui` |
| ------- | --- | --- | --- | --- |
| Windows | ✅ | ✅ | ✅ | 🛠️ |
| Linux   | ✅ | ✅ | 🚧 | 🚧 |
| Mac     | ✅ | ✅ | 🚧 | 🚧 |
| Wasm    | ✅ | ✅ | 🚧 | 🚧 |

## License

GHL is dual-licensed. `ca-rule` and `ruletable2netlist` are under the
[MIT license](ca-rule/LICENSE), the other crates and code under the [GNU AGPL-3.0](LICENSE); work by
other authors keeps its own license. To use the AGPL parts in closed-source software, see
[commercial licensing](COMMERCIAL.md).

The paper ([`paper.md`](paper.md), its source [`paper_src.md`](research/paper2/paper_src.md) and its
figures in [`research/figures`](research/figures)) is under [CC BY 4.0](research/paper2/LICENSE); the
scripts that build it are code.

## Citation

If you use GHL, please cite the paper (preprint on Zenodo):

```bibtex
@misc{liserotte2026ghl,
  author    = {{Liserotte W.}},
  title     = {{GHL}: Racing {HashLife} Against Bit-Sliced Plain-Cell Engines for Exact Cellular Automata on the {CPU} and {GPU}},
  year      = {2026},
  publisher = {Zenodo},
  version   = {v1},
  doi       = {10.5281/zenodo.24947676},
  url       = {https://doi.org/10.5281/zenodo.24947676}
}
```
