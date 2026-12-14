# Code coverage

Line coverage of the Rust code, measured on 2026-12-14 at commit `2b04541` with uncommitted changes, with rustc 1.99.1 (58cf8f9c3 2026-10-13). The run built and tested both workspaces in 98 min: 366 tests passed, 12 failed, 31 are ignored by default.

| Crate | Files | Lines | Covered by its own tests | Covered by all tests |
|:--|--:|--:|--:|--:|
| `ca-rule` | 4 | 689 | 84.5 % | 85.2 % |
| `ruletable2netlist` | 15 | 5508 | 79.6 % | 79.6 % |
| `ghl` | 56 | 35322 | 62.2 % | 62.7 % |
| `ghl-ui` | 43 | 17552 | 78.8 % | 78.8 % |
| **Total** | 118 | 59071 | | **69.3 %** |

A line is one that holds code the compiler counts; a covered line is one some test ran. *Own tests* are those of the crate's workspace (the root workspace for `ca-rule`, `ruletable2netlist` and `ghl`; `ui/` for `ghl-ui`); *all tests* adds the interface's tests, which also drive `ghl` and `ca-rule`. The badge shows the total over all tests.

Counted: the lines of each crate's `src/` compiled into a test build, with `ghl`'s `compile` and `png` features on. Not counted: the tests themselves, doc tests, the tests marked `#[ignore]` (long runs and the timing tests that open a window), the WGSL shaders, build scripts, the measurement harness (`research/`), the archived application (`archive/`), and the toolkit spikes and small tools under `ui/`, which have no tests.

Failed in this run: `root: a_chase_with_the_gpu_ends_in_the_exact_state`, `root: a_long_step_shows_how_far_it_is`, `root: a_long_stride_says_what_made_it_long`, `root: a_look_that_waits_is_answered`, `root: a_memo_reclaimed_in_parts_keeps_the_universe`, `root: a_session_shows_the_universe_it_drives`, `root: a_step_ends_where_it_was_asked_whoever_is_king`, `root: the_recursion_leaps_ahead_of_plain_cells`, `ui: every_frame_is_exactly_two_to_the_k_after_the_one_before`, `ui: the_default_preset_at_generation_zero_paused_and_fitted_within_a_second`, `ui: the_instruments_as_the_main_windows_drawing_has_them`, `ui: the_window_at_its_start`.

Tests that did not end within the time limit when instrumented, and were left out of a second run of their binary: `root: a_front_ends_calls_equal_a_plain_run`, `root: rule::tests::table_circuits`.

## Measuring it again

```sh
rustup component add llvm-tools   # once: llvm-profdata and llvm-cov for this compiler
python tools/coverage.py
python tools/coverage.py --heavy  # with the circuit proofs too, about 15 min longer
```

The script builds both workspaces' tests as `cargo test --release` does, this repository's crates with `-C instrument-coverage`, into `target/coverage/`; runs them offline; merges the profiles; and writes this page, the badge `badge.svg` beside it, a line-by-line report (`target/coverage/html/index.html`) and an lcov file (`target/coverage/lcov.info`). See the top of [`tools/coverage.py`](../coverage.py) for its options.
