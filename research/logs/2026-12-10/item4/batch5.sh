#!/usr/bin/env bash
# Engine's batch 5 for item 4: where the rest of primes' gap to run.rs lies, and the soup guard in three
# rounds. The library of 2026-12-11 01:2x (working tree, nothing committed). Run from the repository's
# root under research/tools/timed.py:
#
#   python research/tools/timed.py --load-log research/logs/2026-12-10/item4/load5.tsv -- bash research/logs/2026-12-10/item4/batch5.sh
#
# About 15 minutes:
# 1. run.rs to 10^8 at 512 MB, now with its reclaims and its last step: how often a bulk step reclaims
#    (it reclaims at the limit; a session begins a reclaim in parts at an eighth of it) and how long
#    its steps are (the still bound caps the session's at about 20 ms);
# 2. primes to 10^8 at 512 MB as the app runs it (gpu, device frames), new: as built; with a reclaim
#    in parts begun at half the limit (--reclaim-share 0.5); with a still bound of 200 ms (--still-ms
#    200): what each costs; and the host's engines alone (cpu);
# 3. 30 s of the gpu run with GHL_TRACE: why the recursion's strides stay at about 3 ms there;
# 4. reclaimbench's big soup, old (GHL_AB=pace-old) against new, three rounds, the order alternating.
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
run ab5-run-512 "$RUN" "$PRIMES" 100000000 --rule "$WW" --config auto --memory 512 --no-state --max-runs 1
run ab5-primes-gpu "$PB" "$PRIMES" --rule "$WW" --config gpu --device-frames --memory 512 --until 1e8 --seconds 60 --every 1 --tsv "$OUT/ab5-primes-gpu.tsv"
run ab5-primes-gpu-share05 "$PB" "$PRIMES" --rule "$WW" --config gpu --device-frames --memory 512 --reclaim-share 0.5 --until 1e8 --seconds 60 --every 1 --tsv "$OUT/ab5-primes-gpu-share05.tsv"
run ab5-primes-gpu-still200 "$PB" "$PRIMES" --rule "$WW" --config gpu --device-frames --memory 512 --still-ms 200 --until 1e8 --seconds 60 --every 1 --tsv "$OUT/ab5-primes-gpu-still200.tsv"
run ab5-primes-cpu "$PB" "$PRIMES" --rule "$WW" --config cpu --memory 512 --until 1e8 --seconds 60 --every 1 --tsv "$OUT/ab5-primes-cpu.tsv"
export GHL_TRACE=1
run ab5-primes-gpu-trace "$PB" "$PRIMES" --rule "$WW" --config gpu --device-frames --memory 512 --seconds 30 --every 1
unset GHL_TRACE
for round in 1 2 3; do
  if [ $((round % 2)) = 1 ]; then arms="old new"; else arms="new old"; fi
  for a in $arms; do
    arm "$a"
    run "ab5-soup2560-$a-$round" "$RB" --only "Life soup 2560x1440//max" --small-mb 1024 --seconds 20 --log "$OUT/ab5-soup2560-$a-$round"
  done
done
unset GHL_AB
echo "== $(date +%H:%M:%S) done"
