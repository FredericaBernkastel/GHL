#!/usr/bin/env bash
# Engine's playbench (ghl/examples/playbench.rs) on the user's two cases, headless, under
# research/tools/timed.py: primes.mc at Golly's 512 MB, host engines alone to 10^8, then with the
# GPU's engines on the frames' device; the 32x32 movie zoomed out to 2 cells a pixel for 30 s.
# The traced runs' stderr goes outside the repository (large).
cd /c/git/rust/hutton32-gpu
PB=target/release/examples/playbench.exe
D=research/logs/2026-12-10/homework
T=${TRACE_DIR:-/tmp}
PRIMES=research/golly/Patterns/WireWorld/primes.mc
MOVIE="research/hutton32-computer/32x32 movie/32x32 movie.mc"

echo "== $(date +%T) primes cpu, until 1e8"
timeout 240 $PB $PRIMES --config cpu --limit-mb 512 --until 1e8 --every 1 --tsv $D/pb-primes-cpu.tsv > $D/pb-primes-cpu.out 2>&1
echo "   exit $?"
echo "== $(date +%T) primes gpu device frames, 60 s"
timeout 120 $PB $PRIMES --config gpu --device-frames --limit-mb 512 --seconds 60 --every 1 --tsv $D/pb-primes-gpu.tsv > $D/pb-primes-gpu.out 2>&1
echo "   exit $?"
echo "== $(date +%T) primes gpu device frames, 20 s traced"
GHL_TRACE=1 timeout 90 $PB $PRIMES --config gpu --device-frames --limit-mb 512 --seconds 20 --every 1 > $D/pb-primes-gpu-trace.out 2> "$T/pb-primes-gpu-trace.err"
echo "   exit $?"
echo "== $(date +%T) movie zoom 0:10,1:30,0:20"
timeout 150 $PB "$MOVIE" --config gpu --device-frames --zoom 0:10,1:30,0:20 --every 0.5 --tsv $D/pb-zoom.tsv > $D/pb-zoom.out 2>&1
echo "   exit $?"
echo "== $(date +%T) movie zoom traced"
GHL_TRACE=1 timeout 150 $PB "$MOVIE" --config gpu --device-frames --zoom 0:10,1:30,0:20 --every 0.5 > $D/pb-zoom-trace.out 2> "$T/pb-zoom-trace.err"
echo "   exit $?"
echo "== $(date +%T) done"
