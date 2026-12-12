#!/usr/bin/env bash
# bench-ui, second part: every other case of the suite (the window, then Golly), once the first
# tranche is done. From the repository's root.
cd "$(dirname "$0")/../../../.." || exit 1
L=research/logs/2026-12-11/bench-ui
while [ ! -f $L/tranche-a.done ]; do sleep 5; done
python research/tools/bench_ui.py ui --label baseline > $L/baseline-ui-rest.txt 2>&1
python research/tools/bench_ui.py golly > $L/golly-rest.txt 2>&1
python research/tools/bench_ui.py report --label baseline > $L/baseline-report.txt 2>&1
date > $L/rest.done
