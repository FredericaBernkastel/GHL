#!/usr/bin/env bash
# primes.mc in engine's playbench at Golly's 512 MB, with WireWorld's rule file (playbench1's three
# primes runs failed without it): host engines alone to 10^8; the GPU's engines on the frames'
# device for 60 s; the same traced for 20 s (stderr outside the repository).
cd /c/git/rust/hutton32-gpu
PB=target/release/examples/playbench.exe
D=research/logs/2026-12-10/homework
T=${TRACE_DIR:-/tmp}
PRIMES="research/golly/Patterns/WireWorld/primes.mc"
RULE="--rule research/golly/Rules/WireWorld.rule"

echo "== $(date +%T) primes cpu, until 1e8"
timeout 240 $PB $PRIMES $RULE --config cpu --limit-mb 512 --until 1e8 --every 1 --tsv $D/pb2-primes-cpu.tsv > $D/pb2-primes-cpu.out 2>&1
echo "   exit $?"
echo "== $(date +%T) primes gpu device frames, 60 s"
timeout 120 $PB $PRIMES $RULE --config gpu --device-frames --limit-mb 512 --seconds 60 --every 1 --tsv $D/pb2-primes-gpu.tsv > $D/pb2-primes-gpu.out 2>&1
echo "   exit $?"
echo "== $(date +%T) primes gpu device frames, 20 s traced"
GHL_TRACE=1 timeout 90 $PB $PRIMES $RULE --config gpu --device-frames --limit-mb 512 --seconds 20 --every 1 > $D/pb2-primes-gpu-trace.out 2> "$T/pb2-primes-gpu-trace.err"
echo "   exit $?"
echo "== $(date +%T) done"
