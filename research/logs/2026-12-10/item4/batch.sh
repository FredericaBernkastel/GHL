#!/usr/bin/env bash
# Engine's batch for item 4 (strides sized by throughput, bounded by the still) and item 1 (zoomed-out
# frames on the device), the library of 2026-12-10 23:53 (working tree, nothing committed). Run from
# the repository's root under research/tools/timed.py:
#
#   python research/tools/timed.py --load-log research/logs/2026-12-10/item4/load.tsv -- bash research/logs/2026-12-10/item4/batch.sh
#
# About 10 minutes. Every run's stdout to <name>.out beside this script; the traced one's stderr too.
set -u
cd "$(dirname "$0")/../../../.."
OUT=research/logs/2026-12-10/item4
PB=C:/git/rust/hutton32-gpu/target/release/examples/playbench.exe
RB=C:/git/rust/hutton32-gpu/target/release/examples/reclaimbench.exe
PRIMES=research/golly/Patterns/WireWorld/primes.mc
MOVIE="research/hutton32-computer/32x32 movie/32x32 movie.mc"

run() {
  local name=$1
  shift
  echo "== $(date +%H:%M:%S) $name"
  "$@" > "$OUT/$name.out" 2> "$OUT/$name.err"
  echo "   exit $?; $(tail -1 "$OUT/$name.out")"
  sleep 3
}

# 1. primes to 10^8 at Golly's memory (512 MB), the host's engines alone, frames cut on the
#    session's thread (2 minutes at most; target: run.rs's 16.3 s, within the frames' overhead)
run primes-cpu "$PB" "$PRIMES" --config cpu --memory 512 --until 1e8 --seconds 120 --every 1 --tsv "$OUT/primes-cpu.tsv"
# 2. the same as the app runs it: the GPU's engines attached, frames on the device
run primes-gpu "$PB" "$PRIMES" --config gpu --device-frames --memory 512 --until 1e8 --seconds 120 --every 1 --tsv "$OUT/primes-gpu.tsv"
# 3. 30 s of 2 traced (GHL_TRACE): every stride's length and time, the races and chases, whether
#    the recursion takes primes back from the GPU's kernel once its pace climbs (not for timing)
export GHL_TRACE=1
run primes-gpu-trace "$PB" "$PRIMES" --config gpu --device-frames --memory 512 --seconds 30 --every 1
unset GHL_TRACE
# 4. the movie computer zoomed out and back in, its zoomed-out frames reduced on the device: the
#    holder should stay on the GPU's kernel throughout
run movie-zoom "$PB" "$MOVIE" --config gpu --device-frames --blocks-on-device --zoom 0:10,1:30,0:20 --every 0.5 --tsv "$OUT/movie-zoom.tsv"
# 5. the regression check: reclaimbench's soups at full speed, the recursion at the default limit
#    and at 1 GB and every engine, 20 s once settled (stills: still_max_ms, still_over_20ms)
run reclaim-soups "$RB" --only "Life soup//max" --small-mb 1024 --seconds 20 --log "$OUT/reclaim-soups"
echo "== $(date +%H:%M:%S) done"
