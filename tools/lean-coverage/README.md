# Lean coverage

The share of the workspace's Rust code that is proved in Lean 4 through
[hax](https://github.com/pereq-dev/hax). Counted on 2026-12-29 at commit `075ad2ff` with uncommitted changes.

| Crate | Files | Functions | Lines | Proved | Plain | Unsafe | Threads | GPU |
|:--|--:|--:|--:|--:|--:|--:|--:|--:|
| `ca-rule` | 4 | 46 | 641 | 2.5 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % |
| `ruletable2netlist` | 16 | 211 | 5 734 | 0.0 % | 91.4 % | 0.0 % | 8.6 % | 0.0 % |
| `logic-synthesis` | 5 | 72 | 836 | 0.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % |
| `ghl` | 61 | 1 839 | 38 750 | 0.0 % | 73.0 % | 3.5 % | 8.8 % | 14.7 % |
| **Total** | 86 | 2 168 | 45 961 | **0.0 %** | 76.2 % | 2.9 % | 8.5 % | 12.4 % |

The shares are of lines. A *function* is one with a body, methods and default methods of traits
included; its *lines* run from its first line to its closing brace. A function is *proved* when
it carries a hax contract (`#[cfg_attr(hax, requires(..))]`, `#[cfg_attr(hax, ensures(..))]`) and
Lean has checked the theorem hax states for that contract. A contract that is assumed, for code hax does not carry
into Lean, is no proof. The badge shows the proved share of the total.

The coverage says that what the contracts state is proved. It does not say that they state
enough: which statements carry the weight in each crate is written in
[the development plan](../../logic-synthesis/docs/roadmap.html), a page to open in a browser
("Can everything be proved?"), with the order of the crates and what stands between the code and
its proof.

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

## The theorems

Every contract, the theorem that Lean has checked for it, and the axioms the theorem rests on. It
says that the function returns for all arguments that `requires` admits, so it neither panics nor
runs on for ever, and that the result is as `ensures` states. `propext`, `Classical.choice` and
`Quot.sound` are the axioms of Lean's own logic. A theorem that rests on anything else is listed and
not counted.

| Function | Lines | Theorem | Rests on |
|:--|--:|:--|:--|
| `bits_for` in [`ca-rule/src/lib.rs`](../../ca-rule/src/lib.rs) | 3 | `ca_rule.bits_for.spec.proof` | `Classical.choice`, `Quot.sound`, `propext` |
| `offset` in [`ca-rule/src/nbhd.rs`](../../ca-rule/src/nbhd.rs) | 13 | `ca_rule.nbhd.Pos.offset.spec.proof` | `Classical.choice`, `Quot.sound`, `propext` |

## Counting it again

```sh
python tools/lean_coverage.py
python tools/lean_coverage.py --check         # fails when this page or the badge are out of date
python tools/lean_coverage.py --list unsafe   # the functions of one class
```

The script reads the sources and runs neither hax nor Lean, so it runs on any machine. Which
theorems Lean has checked it takes from [`theorems.tsv`](theorems.tsv), the listing of the proof
build ([`tools/lean_proofs.py`](../lean_proofs.py)), which has a digest of the text of everything
that hax carried into Lean. Where a function that was proved has changed since, or a new contract
stands in the code, the script stops until the proof build has run again. See the top of
[`tools/lean_coverage.py`](../lean_coverage.py).
