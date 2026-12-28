"""Write tests/data/component-basis.txt: the experiments of the component basis reference, as cells.

The reference (https://github.com/FredericaBernkastel/Hutton32-Computer, folder doc/wiki) holds the
components of the sheet component-basis.rle as data, with the experiments that bear out what it says
of them. An experiment is there in terms of ports; its `ip.run` turns it into a script for
`basis-probe`, the program that has GHL step it. This script runs `ip.run` with the probe replaced by
one that keeps the script, so what is written here is what GHL was given, and nothing of the
reference's conventions is stated a second time.

Usage:  python -I -X utf8 research/tools/basis_experiments.py [WIKI]     (from the folder of the crate)

WIKI is the folder doc/wiki of a clone of the repository above; without it, of a clone that lies
beside this repository. numpy is needed, since the reference's `sheet.py` needs it.
"""
import importlib
import os
import subprocess
import sys

CRATE = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OUT = os.path.join(CRATE, "tests", "data", "component-basis.txt")
WIKI = os.path.join(os.path.dirname(os.path.dirname(CRATE)), "Hutton32-Computer", "doc", "wiki")

HEAD = """\
# The experiments of the component basis reference, as cells. Written by
# research/tools/basis_experiments.py from https://github.com/FredericaBernkastel/Hutton32-Computer,
# doc/wiki, at commit {commit}; do not edit.
#
# Coordinates are those of the sheet component-basis.rle, x to the east and y to the south; the
# corners of a rectangle X0 Y0 X1 Y1 belong to it. Generations count from 0.
#
#   sheet W H N                   the sheet's width, its height, and its cells that are not ground
#   box X0 Y0 X1 Y1 NAME          a framed box of the sheet
#   component X0 Y0 X1 Y1 ID      a component, without the wires that demonstrate it
#   start X0 Y0 X1 Y1 X Y S ..    a pattern: the rectangle of the sheet, each cell (X, Y) set to S
#   experiment N NAME             N generations of the last start
#   drive X Y S T D D ..          in the last experiment, the cell (X, Y) is set to S when the
#                                 pattern stands at generation T, T + D, T + D + D and so on
"""


class Script(Exception):
    """Raised in place of a run of the probe; holds the script the probe was given."""


def record(script, frames=None):
    raise Script(script)


def script_of(ip_module, ip, experiment):
    try:
        ip_module.run(ip, experiment)
    except Script as s:
        return str(s)
    raise RuntimeError(f"{ip.id} / {experiment.name}: ran without the probe")


def cells_of(script, sheet):
    """(rectangle, {cell: state} where the start differs from the sheet, generations,
    {(cell, state): [generations]}) of a script of the probe."""
    rect, changed, edits, generations = None, {}, {}, None
    for line in script.splitlines():
        word, *rest = line.split()
        if word == "load":  # load "PATH" X Y W H, and the path may hold spaces
            x, y, w, h = (int(v) for v in line.rsplit(None, 4)[1:])
            rect = (x, y, x + w - 1, y + h - 1)
        elif word == "set":
            x, y, s = (int(v) for v in rest)
            changed[(x, y)] = s
        elif word == "at":
            t, x, y, s = (int(v) for v in rest)
            edits.setdefault(((x, y), s), []).append(t)
        elif word == "run":
            if generations is not None:
                raise ValueError("a script with two runs")
            generations = int(rest[0])
        elif word != "watch":
            raise ValueError(f"not known here: {line}")
    changed = {c: s for c, s in changed.items() if int(sheet[c[1], c[0]]) != s}
    # an edit at the last generation or later is never seen by a run of that length
    edits = {k: sorted(t for t in ts if t < generations) for k, ts in edits.items()}
    return rect, changed, generations, {k: ts for k, ts in edits.items() if ts}


def numbers(values):
    return " ".join(str(v) for v in values)


def main():
    wiki = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else WIKI
    if not os.path.exists(os.path.join(wiki, "ip.py")):
        sys.exit(f"{wiki}: no reference here (its ip.py is missing); give the folder doc/wiki of a clone")
    sys.path.insert(0, wiki)
    ip_module, sheet_module, build = (importlib.import_module(m) for m in ("ip", "sheet", "build"))
    sheet_module.probe = record
    git = ["git", "-C", wiki]
    if subprocess.run([*git, "status", "--porcelain", "--", "."], capture_output=True, text=True, check=True).stdout:
        sys.exit(f"{wiki}: changed since its last commit, so no commit names what would be exported")
    commit = subprocess.run([*git, "rev-parse", "--short=12", "HEAD"], capture_output=True, text=True, check=True).stdout.strip()

    sheet = ip_module.sheet()
    out = [HEAD.format(commit=commit)]
    out.append(f"sheet {sheet.shape[1]} {sheet.shape[0]} {int((sheet != 0).sum())}")
    out += [f"box {numbers(rect)} {name}" for name, rect in build.BOXES]
    modules = sorted(f[:-3] for f in os.listdir(os.path.join(wiki, "ips")) if f.endswith(".py") and f != "__init__.py")
    components = experiments = 0
    for module in modules:
        for ip in importlib.import_module(f"ips.{module}").ips():
            components += 1
            out.append(f"\ncomponent {numbers(ip.core or ip.region)} {ip.id}")
            starts = {}  # the experiments by the pattern they begin with
            for e in ip.experiments:
                rect, changed, generations, edits = cells_of(script_of(ip_module, ip, e), sheet)
                starts.setdefault((rect, tuple(sorted(changed.items()))), []).append((e.name, generations, edits))
            for (rect, changed), runs in starts.items():
                out.append(f"start {numbers(rect)}" + "".join(f" {x} {y} {s}" for (x, y), s in changed))
                for name, generations, edits in runs:
                    experiments += 1
                    out.append(f"experiment {generations} {name}")
                    for ((x, y), s), ts in edits.items():
                        gaps = [b - a for a, b in zip(ts, ts[1:])]
                        out.append(f"drive {x} {y} {s} {numbers([ts[0], *gaps])}")
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    text = "\n".join(out) + "\n"
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    print(f"{len(build.BOXES)} boxes, {components} components, {experiments} experiments, {len(text)} bytes: {OUT}")


if __name__ == "__main__":
    main()
