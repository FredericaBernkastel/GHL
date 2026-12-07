#!/usr/bin/env bash
# Memo entries shared up to rotation and mirroring (the `symmetry` command) on the patterns of
# the evaluation: Hutton32 and Hutton32b at 8x8 base tiles and 16x16 sweep tiles, Life at 16x16
# and 32x32, with a check of the shared results on a sample of each memo.
# usage (from research/): bash tools/symmetry_runs.sh <ca-research exe>
R="$1"
D="$(dirname "$0")"
P="$D/../patterns"
# Hutton32-Computer's patterns: the submodule research/hutton32-computer
HC="$D/../hutton32-computer"
# Golly's patterns: its git, the submodule research/golly; a gzipped one unpacked into
# research/out/unpacked, as ghl/tests/fixtures/vs_golly.py unpacks it
G="$D/../golly/Patterns"
unpacked() { local u="$D/../out/unpacked/golly/Patterns/$1"; [ -e "$u" ] || { mkdir -p "$(dirname "$u")"; gunzip -c "$G/$1.gz" > "$u"; }; echo "$u"; }
H="--a 3 --lt 4 --check 2000"
L="--a 4 --lt 5 --check 2000"
"$R" symmetry --pattern "$HC/advanced counter v2.rle" --gens 16384 $H
"$R" symmetry --pattern "$HC/misc/squares.rle" --gens 4096 $H
"$R" symmetry --pattern "$HC/misc/chaotic.rle" --gens 8192 $H
"$R" symmetry --pattern "$HC/32x32 movie/32x32 movie.mc" --gens 4096 $H
"$R" symmetry --pattern "$P/misc/extra/lotr1.PPMd-244K.rle" --gens 512 $H
"$R" symmetry --pattern "$P/misc/extra/lotr1.ANSI-1M.rle" --gens 528 $H
"$R" symmetry --pattern "$G/Life/Signal-Circuitry/Unit-Life-Cell-512x512.rle" --gens 11520 $L
"$R" symmetry --pattern "$(dirname "$0")/../out/life/soup512.rle" --gens 4096 $L
"$R" symmetry --pattern "$(dirname "$0")/../out/life/soup2048.rle" --gens 4096 $L
"$R" symmetry --pattern "$(unpacked HashLife/Metacell/metapixel-galaxy.mc)" --gens 4096 $L
for p in gotts-dots catacryst wedge-grow totalperiodic ruler; do
  "$R" symmetry --pattern "$G/HashLife/Eventful/$p.mc" --gens 4096 $L
done
