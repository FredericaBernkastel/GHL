#!/usr/bin/env bash
# Engine's batch 6 for item 4: a stride of the recursion's own pace is one HashLife step of its length
# (capped after a step that outgrew the memory), not the scheduler's step, which kept an epoch within
# 8 ms (primes.mc: 2^11 at 0.67 us a generation whatever the stride's length; run.rs's bulk steps:
# 0.22). The library of 2026-12-11 (working tree, nothing committed); old = GHL_AB=pace-old. Run from
# the repository's root under research/tools/timed.py:
#
#   python research/tools/timed.py --load-log research/logs/2026-12-10/item4/load6.tsv -- bash research/logs/2026-12-10/item4/batch6.sh
#
# About 12 minutes:
# 1. run.rs to 10^8 at 512 MB, two runs (its time against batch 5's 25.9 s and 00:38's 21.8 s);
# 2. primes to 10^8 at 512 MB, as the app runs it (gpu, device frames) and the host's engines alone,
#    new and old, 60 s at most each;
# 3. 30 s of the gpu run with GHL_TRACE (new): the steps' lengths and their pace;
# 4. reclaimbench's big soup, old and new, one round.
set -u
cd "$(dirname "$0")/../../../.."
OUT=research/logs/2026-12-10/item4
PB=C:/git/rust/hutton32-gpu/target/release/examples/playbench.exe
RB=C:/git/rust/hutton32-gpu/target/release/examples/reclaimbench.exe
RUN=C:/git/rust/hutton32-gpu/target/release/examples/run.exe
PRIMES=research/golly/Patterns/WireWorld/primes.mc
WW=research/golly/Rules/WireWorld.rule

run() {
  local name=$1
  shift
  echo "== $(date +%H:%M:%S) $name ${GHL_AB:-new}"
  "$@" > "$OUT/$name.out" 2> "$OUT/$name.err"
  echo "   exit $?; $(tail -1 "$OUT/$name.out")"
  sleep 3
}

arm() {
  if [ "$1" = old ]; then export GHL_AB=pace-old; else unset GHL_AB; fi
}

unset GHL_AB
run ab6-run-512 "$RUN" "$PRIMES" 100000000 --rule "$WW" --config auto --memory 512 --no-state --min-time 40 --max-runs 2
for a in new old; do
  arm "$a"
  run "ab6-primes-gpu-$a" "$PB" "$PRIMES" --rule "$WW" --config gpu --device-frames --memory 512 --until 1e8 --seconds 60 --every 1 --tsv "$OUT/ab6-primes-gpu-$a.tsv"
  run "ab6-primes-cpu-$a" "$PB" "$PRIMES" --rule "$WW" --config cpu --memory 512 --until 1e8 --seconds 60 --every 1 --tsv "$OUT/ab6-primes-cpu-$a.tsv"
done
unset GHL_AB
export GHL_TRACE=1
run ab6-primes-gpu-trace "$PB" "$PRIMES" --rule "$WW" --config gpu --device-frames --memory 512 --seconds 30 --every 1
unset GHL_TRACE
for a in old new; do
  arm "$a"
  run "ab6-soup2560-$a" "$RB" --only "Life soup 2560x1440//max" --small-mb 1024 --seconds 20 --log "$OUT/ab6-soup2560-$a"
done
unset GHL_AB
echo "== $(date +%H:%M:%S) done"
