// Runs the checks of lib.rs, a module built for wasm32-unknown-unknown, in Node: calls each export
// and says what it returned or that it trapped (a failed check panics, and a panic there traps).
// Exits with 1 if any trapped.
//
//   node run.mjs target/wasm32-unknown-unknown/release/wasm_unknown_check.wasm
import { readFileSync } from "node:fs";
import { performance } from "node:perf_hooks";

const checks = ["parse_table", "clock_moves", "raw_and_optimised", "moore_permute", "symmetry_found_and_used", "four_threads", "host_clock_budget"];
const module = await WebAssembly.compile(readFileSync(process.argv[2]));
let failed = 0;
for (const name of checks) {
  const t = performance.now();
  try {
    // an instance of its own for each check: a trap leaves the one it happened in unusable
    const instance = await WebAssembly.instantiate(module, { env: { host_now: () => performance.now() } });
    const got = instance.exports[name]();
    console.log(`ok     ${name}: ${got} (${((performance.now() - t) / 1000).toFixed(2)} s)`);
  } catch (e) {
    failed += 1;
    console.log(`FAILED ${name}: ${e.message} (${((performance.now() - t) / 1000).toFixed(2)} s)`);
  }
}
console.log(failed ? `${failed} of ${checks.length} checks failed` : `all ${checks.length} checks passed`);
process.exit(failed ? 1 : 0);
