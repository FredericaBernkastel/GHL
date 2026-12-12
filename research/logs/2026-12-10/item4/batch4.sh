#!/usr/bin/env bash
# Engine's A/B of item 4 v3, the library of 2026-12-11 (working tree, nothing committed), one binary
# for both arms. new = v2 (strides sized by their pace, a climb on trial, a faster leap fits up to the
# still bound) and three changes for primes.mc:
#  A. plain cells that hold the state unstayed at single generations get the recursion's long race
#     as well (a look races it at their strides only, where it is not faster);
#  B. the margin between the recursion and plain cells or the GPU both ways (2): a GPU took the
#     recursion's place at a quarter less a generation, measured in a chase after reclaims;
#  C. the recursion's strides a reclaim fell in, and the first after one, are not rated: at 512 MB a
#     reclaim every 0.8 s kept its stride from climbing.
# old = GHL_AB=pace-old: the pacing, frame budget, leap rule and races of before item 4.
# Run from the repository's root under research/tools/timed.py:
#
#   python research/tools/timed.py --load-log research/logs/2026-12-10/item4/load4.tsv -- bash research/logs/2026-12-10/item4/batch4.sh
#
# About 14 minutes:
# 1. primes to 10^8 at 512 MB (Golly's; run.rs: 21.8 s), the host's engines alone and as the app runs
#    it, old and new, 60 s at most each;
# 2. 30 s of primes on the host's engines alone with GHL_TRACE (new): the long race against plain cells;
# 3. reclaimbench's big soup (the regression guard) at full speed: the recursion at the default limit
#    and at 1 GB, every engine; 20 s once settled; two rounds, the second in the other order.
set -u
cd "$(dirname "$0")/../../../.."
OUT=research/logs/2026-12-10/item4
PB=C:/git/rust/hutton32-gpu/target/release/examples/playbench.exe
RB=C:/git/rust/hutton32-gpu/target/release/examples/reclaimbench.exe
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

for a in new old; do
  arm "$a"
  run "ab4-primes-cpu-$a" "$PB" "$PRIMES" --rule "$WW" --config cpu --memory 512 --until 1e8 --seconds 60 --every 1 --tsv "$OUT/ab4-primes-cpu-$a.tsv"
  run "ab4-primes-gpu-$a" "$PB" "$PRIMES" --rule "$WW" --config gpu --device-frames --memory 512 --until 1e8 --seconds 60 --every 1 --tsv "$OUT/ab4-primes-gpu-$a.tsv"
done
unset GHL_AB
export GHL_TRACE=1
run ab4-primes-cpu-trace "$PB" "$PRIMES" --rule "$WW" --config cpu --memory 512 --seconds 30 --every 1
unset GHL_TRACE
for round in 1 2; do
  if [ "$round" = 1 ]; then arms="old new"; else arms="new old"; fi
  for a in $arms; do
    arm "$a"
    run "ab4-soup2560-$a-$round" "$RB" --only "Life soup 2560x1440//max" --small-mb 1024 --seconds 20 --log "$OUT/ab4-soup2560-$a-$round"
  done
done
unset GHL_AB
echo "== $(date +%H:%M:%S) done"
