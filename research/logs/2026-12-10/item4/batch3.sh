#!/usr/bin/env bash
# Engine's A/B of item 4 v2, the library of 2026-12-11 (working tree, nothing committed), one binary
# for both arms: new = the recursion's strides sized by their pace (a climb on trial: three strides at
# the new length against the rate it climbed from; only a trial steps back or is cut at twice the
# still bound; an established stride keeps its length), and a leap of the recursion in a chase that
# is faster fits up to the still bound (a faster one that is longer leaps again shorter); old =
# GHL_AB=pace-old: the pacing, frame budget and leap rule of before item 4. Run from the
# repository's root under research/tools/timed.py:
#
#   python research/tools/timed.py --load-log research/logs/2026-12-10/item4/load3.tsv -- bash research/logs/2026-12-10/item4/batch3.sh
#
# About 12 minutes:
# 1. reclaimbench's big soup (the regressed case) at full speed: the recursion at the default limit
#    and at 1 GB, every engine; 20 s once settled; two rounds, the second in the other order;
# 2. primes to 10^8 at 512 MB (Golly's), old and new, the host's engines alone and as the app runs it
#    (60 s at most each);
# 3. 30 s of primes on the host's engines alone with GHL_TRACE (new): why plain cells keep it.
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

for round in 1 2; do
  if [ "$round" = 1 ]; then arms="old new"; else arms="new old"; fi
  for a in $arms; do
    arm "$a"
    run "ab3-soup2560-$a-$round" "$RB" --only "Life soup 2560x1440//max" --small-mb 1024 --seconds 20 --log "$OUT/ab3-soup2560-$a-$round"
  done
done
for a in old new; do
  arm "$a"
  run "ab3-primes-cpu-$a" "$PB" "$PRIMES" --rule "$WW" --config cpu --memory 512 --until 1e8 --seconds 60 --every 1 --tsv "$OUT/ab3-primes-cpu-$a.tsv"
  run "ab3-primes-gpu-$a" "$PB" "$PRIMES" --rule "$WW" --config gpu --device-frames --memory 512 --until 1e8 --seconds 60 --every 1 --tsv "$OUT/ab3-primes-gpu-$a.tsv"
done
unset GHL_AB
export GHL_TRACE=1
run ab3-primes-cpu-trace "$PB" "$PRIMES" --rule "$WW" --config cpu --memory 512 --seconds 30 --every 1
unset GHL_TRACE
echo "== $(date +%H:%M:%S) done"
