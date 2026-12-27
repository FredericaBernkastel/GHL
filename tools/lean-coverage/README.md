# Lean coverage

The share of the workspace's Rust code that is proved in Lean 4 through
[hax](https://github.com/pereq-dev/hax). Counted on 2026-12-28 at commit `baecde77`.

| Crate | Files | Functions | Lines | Proved | Plain | Unsafe | Threads | GPU |
|:--|--:|--:|--:|--:|--:|--:|--:|--:|
| `ca-rule` | 4 | 46 | 641 | 0.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % |
| `ruletable2netlist` | 16 | 211 | 5 734 | 0.0 % | 91.4 % | 0.0 % | 8.6 % | 0.0 % |
| `logic-synthesis` | 2 | 36 | 577 | 0.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % |
| `ghl` | 61 | 1 839 | 38 750 | 0.0 % | 73.0 % | 3.5 % | 8.8 % | 14.7 % |
| **Total** | 83 | 2 132 | 45 702 | **0.0 %** | 76.1 % | 2.9 % | 8.6 % | 12.4 % |

The shares are of lines. A *function* is one with a body, methods and default methods of traits
included; its *lines* run from its first line to its closing brace. A function is *proved* when
it carries a hax contract (`#[hax_lib::requires(..)]`, `#[hax_lib::ensures(..)]`) and Lean has
checked the theorem hax states for that contract. A contract that is assumed, for code hax does
not carry into Lean, is no proof. The badge shows the proved share of the total.

The coverage says that what the contracts state is proved. It does not say that they state
enough: which statements carry the weight in each crate is written in
[the roadmap](../../logic-synthesis/roadmap.md#the-proofs-of-the-rust-code), with the order of the
crates and what stands between the code and its proof.

The other four columns say what stands between the code and hax today. hax takes safe Rust
without threads, and code that calls another crate needs a model of that crate. Every function is
in the first class that fits: *unsafe* (an `unsafe fn`, or a body with an `unsafe` block),
*threads* (it names a thread, a lock, a channel or an atomic), *GPU* (it lies under a `gpu/`
folder or names `wgpu`), or *plain* (none of these). *Plain* is an upper bound of hax's reach and
no more: a function that takes a lock through a method of another type names none of those words,
and hax's subset of Rust has limits this count does not look for.

Counted: the `src/` of the crates of the root workspace. Not counted: code under `#[cfg(test)]`
and `#[test]`, the crates' `tests/`, `examples/` and `benches/`, build scripts, functions that a
macro writes (the count reads the source, not its expansion), the shaders of the GPU engines (WGSL,
which the Rust code holds as text), and what lies outside the root workspace (`ui/`, `research/`,
`archive/`, `ci/`).

## Counting it again

```sh
python tools/lean_coverage.py
python tools/lean_coverage.py --check         # fails when this page or the badge are out of date
python tools/lean_coverage.py --list unsafe   # the functions of one class
```

The script reads the sources and runs neither hax nor Lean. Until the listing of the theorems
Lean has checked is wired into it, it knows of no proved function, and it stops when it meets a
contract. See the top of [`tools/lean_coverage.py`](../lean_coverage.py).
