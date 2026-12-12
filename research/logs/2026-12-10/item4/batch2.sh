#!/usr/bin/env bash
# batch.sh's three primes runs again, with WireWorld's rule file (they panicked without it: "unknown
# rule WireWorld"). Same binaries (2026-12-10 23:53). Run with Git's bash under timed.py.
set -u
cd "$(dirname "$0")/../../../.."
OUT=research/logs/2026-12-10/item4
PB=C:/git/rust/hutton32-gpu/target/release/examples/playbench.exe
PRIMES=research/golly/Patterns/WireWorld/primes.mc
RULE=research/golly/Rules/WireWorld.rule

run() {
  local name=$1
  shift
  echo "== $(date +%H:%M:%S) $name"
  "$@" > "$OUT/$name.out" 2> "$OUT/$name.err"
  echo "   exit $?; $(tail -1 "$OUT/$name.out")"
  sleep 3
}

run primes-cpu "$PB" "$PRIMES" --rule "$RULE" --config cpu --memory 512 --until 1e8 --seconds 120 --every 1 --tsv "$OUT/primes-cpu.tsv"
run primes-gpu "$PB" "$PRIMES" --rule "$RULE" --config gpu --device-frames --memory 512 --until 1e8 --seconds 120 --every 1 --tsv "$OUT/primes-gpu.tsv"
export GHL_TRACE=1
run primes-gpu-trace "$PB" "$PRIMES" --rule "$RULE" --config gpu --device-frames --memory 512 --seconds 30 --every 1
unset GHL_TRACE
echo "== $(date +%H:%M:%S) done"
