#!/usr/bin/env bash
# bench-ui, first part: the GPU kernels of every rule compiled once, then a first tranche of 36 cases
# over every family (the window, then Golly), for an early reading. From the repository's root.
cd "$(dirname "$0")/../../../.." || exit 1
A='^c(01[4-9]|02[01]|12[0-7]|078|079|112|113|117|128|131|136|054|055|085|062|067|069|097|029|032|012|100|109)$'
L=research/logs/2026-12-11/bench-ui
python research/tools/bench_ui.py warm > $L/warm.txt 2>&1
python research/tools/bench_ui.py ui --label baseline --only "$A" > $L/baseline-ui-a.txt 2>&1
python research/tools/bench_ui.py golly --only "$A" > $L/golly-a.txt 2>&1
python research/tools/bench_ui.py report --label baseline > $L/baseline-report-a.txt 2>&1
date > $L/tranche-a.done
