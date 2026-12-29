"""Write circuits.txt: the circuits that the guide runs in the page, as cells, with GHL's word on how they run.

Five of them are of the sheet component-basis.rle, by the component basis reference
(https://github.com/FredericaBernkastel/Hutton32-Computer, folder doc/wiki). Three are wires drawn below, to show how
a signal travels. Each is driven at its inputs with a stream that both sides can make, and stepped by GHL through the
reference's `basis-probe`. A digest of every state of every generation goes into the file, and the page is held to
it: build.py asks the page to run the same, by the netlist of the rule that GHL carries, and compares.

    python logic-synthesis/docs/plan/src/circuits.py [WIKI]

WIKI is the folder doc/wiki of a clone of the repository above, with `basis-probe` built; without it, of a clone that
lies beside this repository. numpy is needed, since the reference's `sheet.py` needs it.
"""
import importlib
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.normpath(os.path.join(HERE, "..", "..", "..", ".."))
WIKI = os.path.normpath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(REPO, "..", "Hutton32-Computer", "doc", "wiki"))
OUT = os.path.join(HERE, "circuits.txt")
GENERATIONS = 600
CHARS = "0123456789abcdefghijklmnopqrstuv"          # the 32 states, a character each
EAST = 13                                          # an ordinary transmission cell to the east, excited
ARROW = {"E": 9, "N": 10, "W": 11, "S": 12}
STEP = {"E": (1, 0), "N": (0, -1), "W": (-1, 0), "S": (0, 1)}
STOP = 25                                          # a confluent cell with nothing to excite ends a wire


def wires(w, h, *runs, stop=True):
    """A rectangle with wires in it, each a first cell and its steps: ((x, y), "EEES..."). Returns the cells and the
    last cell of each wire."""
    cells, ends = [[0] * w for _ in range(h)], []
    for (x, y), steps in runs:
        for d in steps:
            assert cells[y][x] == 0, "two wires in one cell"
            cells[y][x], last = ARROW[d], (x, y)
            x, y = x + STEP[d][0], y + STEP[d][1]
        if stop:
            cells[y][x] = STOP
        ends.append(last)
    return cells, ends


def drawn():
    """The three that are not of the sheet: a wire with bends; three ways from one front to another, of which the last
    goes two steps back; and a loop of twelve cells."""
    cells, (end,) = wires(38, 9, ((1, 2), "E" * 13 + "S" * 4 + "E" * 8 + "N" * 3 + "E" * 12))
    yield "wire", cells, [("IN", (1, 2))], [("OUT", end)]
    cells, ends = wires(48, 13, ((1, 2), "E" * 12 + "S" * 6 + "E"), ((17, 2), "EES" * 6 + "E"), ((33, 2), "E" + "S" * 8 + "E" * 11 + "N" * 2 + "E"))
    yield "routes", cells, [("A", (1, 2)), ("B", (17, 2)), ("C", (33, 2))], list(zip("ABC", ends))
    cells, _ = wires(6, 6, ((1, 1), "EEESSSWWWNNN"), stop=False)
    yield "loop", cells, [("IN", (1, 1))], [("OUT", (1, 1))]

HEAD = """\
# The circuits that the guide runs. Written by circuits.py from component-basis.rle of
# https://github.com/FredericaBernkastel/Hutton32-Computer at commit %s; do not edit.
#
#   circuit ID W H     the cells of a rectangle, its signals taken out, with a ring of ground about it
#   in NAME X Y        an input: the last cell of the wire that feeds it
#   out NAME X Y       an output: the first cell of the wire that leads away
#   row STATES         a character for each cell, 0 to 9 and a to v for the states 0 to 31
#   ghl N DIGEST       every state of the generations 1 to N as GHL has them, the inputs driven by stream(k, t)
"""


def stream(k, t):
    """The bit of input k in generation t: a stream that Python and the page make alike."""
    x = ((t + 1) * 2654435761 + (k + 1) * 40503) & 0xFFFFFFFF
    x ^= x >> 15
    return (x * 2246822519 & 0xFFFFFFFF) >> 28 & 1


def digest(data):
    h = 0x811C9DC5
    for b in data:
        h = ((h ^ b) * 0x01000193) & 0xFFFFFFFF
    return "%08x" % h


def main():
    sys.path.insert(0, WIKI)
    sheet = importlib.import_module("sheet")
    ips = {p.id: p for m in ("gates", "control", "arith") for p in importlib.import_module("ips." + m).ips()}
    g = sheet.read_rle()
    commit = subprocess.run(["git", "-C", WIKI, "rev-parse", "--short=12", "HEAD"], capture_output=True, text=True, check=True).stdout.strip()
    lines, folder = [HEAD % commit], tempfile.mkdtemp()

    def ghl(ident, cells, ins, outs):
        """The lines of a circuit, after GHL has run it: a rectangle with a ring of ground, and its ports."""
        h, w = len(cells), len(cells[0])
        start, frames = os.path.join(folder, "start.rle"), os.path.join(folder, "frames")
        code = lambda s: "." if s == 0 else chr(64 + s) if s <= 24 else "p" + chr(64 + s - 24)
        with open(start, "w", encoding="ascii", newline="\n") as f:
            f.write("x = %d, y = %d, rule = Hutton32b\n%s!\n" % (w, h, "$\n".join("".join(map(code, row)) for row in cells)))
        script = ["rule Hutton32b", "load %s %d %d %d %d" % (sheet.q(start), 0, 0, w, h)]
        script += ["at %d %d %d %d" % (t, *at, EAST) for t in range(GENERATIONS) for k, (_, at) in enumerate(ins) if stream(k, t)]
        script += ["frames %s 0 0 %d %d" % (sheet.q(frames), w, h), "run %d" % (GENERATIONS + 1)]          # a frame before every step
        if os.path.exists(frames):
            os.remove(frames)
        sheet.probe("\n".join(script) + "\n")
        with open(frames, "rb") as f:
            seen = f.read()
        size = w * h
        assert len(seen) == (GENERATIONS + 1) * size, (len(seen), size)
        ring = [i for i in range(size) if i % w in (0, w - 1) or i // w in (0, h - 1)]
        assert not any(seen[t * size + i] for t in range(GENERATIONS + 1) for i in ring), ident + " leaves its rectangle"
        lines.append("\ncircuit %s %d %d" % (ident, w, h))
        lines.extend("in %s %d %d" % (name, *at) for name, at in ins)
        lines.extend("out %s %d %d" % (name, *at) for name, at in outs)
        lines.extend("row " + "".join(CHARS[s] for s in row) for row in cells)
        lines.append("ghl %d %s" % (GENERATIONS, digest(seen[size:])))
        print("%-12s %3d x %2d cells, %d generations of GHL" % (ident, w, h, GENERATIONS))

    # the signals taken out: excited transmission cells become quiescent, confluent cells empty
    quiet = lambda s: s - 4 if 13 <= s <= 16 or 21 <= s <= 24 else STOP if 26 <= s <= 31 else s
    for ident in ("gate-or", "gate-and", "gate-xnor", "half-adder", "adder-8bit"):
        ip = ips[ident]
        x0, y0, x1, y1 = ip.region
        cells = [[quiet(int(g[y, x])) if x0 <= x <= x1 and y0 <= y <= y1 else 0 for x in range(x0 - 1, x1 + 2)] for y in range(y0 - 1, y1 + 2)]
        port = lambda kind: [(p.name, (p.cell[0] - x0 + 1, p.cell[1] - y0 + 1)) for p in ip.ports if p.kind == kind]
        ghl(ident, cells, port("in"), port("out"))
    for circuit in drawn():
        ghl(*circuit)
    shutil.rmtree(folder)
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
