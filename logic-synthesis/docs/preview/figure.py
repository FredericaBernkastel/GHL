"""The preview figure of "Logic synthesis in cellular automata": one circuit, an 8-bit serial adder,
in the four forms it takes on its way from a description to a pattern of cells.

    python figure.py        draws the figure, and its card for previews of links

The same script lives in two repositories, beside the same adder.sv and netlist.json, and finds out
by itself where it is:

    GHL       logic-synthesis/docs/preview/    writes preview.svg and preview.png beside it
    papers    design/logic-synthesis/          writes public/img/logic-synthesis.svg and .png

The card is the figure as a PNG of 1200 x 630, since no service that shows a preview of a link takes
an SVG. The head of the article names it by its address on the site (docs/plan/src/page.html), so a
new card has to be put there too. Drawing it takes Chrome, Chromium or Edge.

Nothing in it is sketched. The description is adder.sv beside this file. The gates are what Yosys
made of it, in netlist.json:

    yosys -p "read_verilog -sv adder.sv; synth -top adder; abc -g AND,XOR; opt_clean -purge; \\
              write_json netlist.json"

The cells are the hand-made adder that the article itself runs, stepped here by the netlist of the
rule that the article carries. The script stops if the evaluator differs from GHL's runs, if the
netlist is not eight equal stages, if a cell marked as a gate does not compute that gate, or if the
pattern and the netlist ever give different answers.
"""
import json
import random
import re
import shutil
import subprocess
import tempfile
from collections import Counter
from math import cos, exp, hypot, pi, radians, sin
from pathlib import Path

HERE = Path(__file__).resolve().parent
PLACES = (  # the article, and where the figure goes
    (HERE.parent / "roadmap.html", HERE / "preview.svg"),
    (HERE.parent.parent / "public/articles/logic-synthesis.html", HERE.parent.parent / "public/img/logic-synthesis.svg"),
)
ARTICLE, OUT = next(p for p in PLACES if p[0].exists())
CARD = 1200, 630
BROWSERS = ("chrome", "google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "msedge", "microsoft-edge",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
BITS = 20_000  # random input bits on which pattern and netlist are compared
STAGES = 8
EAST_ON = 13  # an excited ordinary cell that points east


# ---- the article's rule and circuit -------------------------------------------------------------

page = ARTICLE.read_text(encoding="utf-8")


def block(name):
    return re.search(rf'id="{name}">([\s\S]*?)</script>', page).group(1)


class Rule:
    """The rule as a netlist, evaluated for every cell at once in the bits of a long integer."""

    def __init__(self, text):
        self.gates, self.outs, at = [], [], {}
        for line in text.splitlines():
            f = line.split()
            if not f:
                continue
            if f[0] == "INPUT":
                for v in f[1:]:
                    at[v] = len(at)
            elif f[0] == "OUTPUT":
                self.outs.append(at[f[2]])
            elif len(f) > 2 and f[1] == "=":
                self.gates.append((f[2], at[f[3]], at[f[4] if len(f) > 4 else f[3]]))
                at[f[0]] = len(at)
        self.inputs = len(at) - len(self.gates)

    def step(self, planes, width, mask):
        v = []
        # itself, north, east, south, west; the ring of ground keeps rows apart
        for move in (0, width, -1, -width, 1):
            v += [(p << move if move >= 0 else p >> -move) & mask for p in planes]
        for op, a, b in self.gates:
            v.append(v[a] & v[b] if op == "AND" else v[a] | v[b] if op == "OR"
                     else v[a] ^ v[b] if op == "XOR" else ~v[a] & mask)
        return [v[o] for o in self.outs]


class World:
    def __init__(self, rule, circuit):
        self.rule, self.w, self.h = rule, circuit["w"], circuit["h"]
        self.mask = (1 << self.w * self.h) - 1
        self.planes = [sum(1 << i for i, s in enumerate(circuit["cells"]) if s >> b & 1) for b in range(5)]

    def get(self, x, y):
        i = y * self.w + x
        return sum((p >> i & 1) << b for b, p in enumerate(self.planes))

    def set(self, x, y, state):
        bit = 1 << y * self.w + x
        self.planes = [p | bit if state >> b & 1 else p & ~bit for b, p in enumerate(self.planes)]

    def step(self):
        self.planes = self.rule.step(self.planes, self.w, self.mask)

    def states(self):
        return [self.get(x, y) for y in range(self.h) for x in range(self.w)]


def circuit_of(name):
    c = None
    for line in block("guide-circuits").splitlines():
        f = line.split()
        if f[:1] == ["circuit"]:
            if c:
                break
            c = {"w": int(f[2]), "h": int(f[3]), "in": {}, "out": {}, "cells": []} if f[1] == name else None
        elif c and f:
            if f[0] in ("in", "out"):
                c[f[0]][f[1]] = (int(f[2]), int(f[3]))
            elif f[0] == "row":
                c["cells"] += [int(ch, 32) for ch in f[1]]
            elif f[0] == "ghl":
                c["ghl"] = int(f[1]), f[2]
    return c


def lit(s):
    return 13 <= s <= 16 or 21 <= s <= 24


def is_arrow(s):
    return 9 <= s <= 24


RULE = Rule(block("guide-rule"))
ADDER = circuit_of("adder-8bit")
A, B, S = ADDER["in"]["A"], ADDER["in"]["B"], ADDER["out"]["S"]
CO = (S[0] + 1, S[1] + 2)  # the carry of the last stage, on its way into a cell that ends it


def check_evaluator():
    """GHL's digest of its own run of this circuit, as circuits.py of the article defines it."""
    def stream(k, t):
        x = ((t + 1) * 2654435761 + (k + 1) * 40503) & 0xFFFFFFFF
        x ^= x >> 15
        return ((x * 2246822519) & 0xFFFFFFFF) >> 28 & 1

    n, digest = ADDER["ghl"]
    w, h = World(RULE, ADDER), 0x811C9DC5
    for t in range(n + 1):
        if t:
            w.step()
        for k, port in enumerate((A, B)):
            if t < n and stream(k, t):
                w.set(*port, EAST_ON)
        if t:
            for s in w.states():
                h = ((h ^ s) * 0x01000193) & 0xFFFFFFFF
    assert f"{h:08x}" == digest, "the evaluator differs from GHL"


# ---- the netlist, and the pattern held against it -----------------------------------------------

def stages_of_netlist():
    """The netlist as a chain of equal stages: XOR and AND of the same two wires, a flip-flop
    behind the AND, and the two results into the next stage. Anything else is an error."""
    module = json.loads((HERE / "netlist.json").read_text(encoding="utf-8"))["modules"]["adder"]
    port = {k: v["bits"][0] for k, v in module["ports"].items()}
    cells = [(c["type"].strip("$_"), {k: v[0] for k, v in c["connections"].items()}) for c in module["cells"].values()]
    x, y, stages, used = port["a"], port["b"], 0, 0
    while x != port["s"]:
        pair = {t: c["Y"] for t, c in cells if t in ("XOR", "AND") and {c["A"], c["B"]} == {x, y}}
        (q,) = [c["Q"] for t, c in cells if t == "DFF_P" and c["D"] == pair["AND"] and c["C"] == port["clk"]]
        x, y, stages, used = pair["XOR"], q, stages + 1, used + 3
    assert y == port["co"] and stages == STAGES and used == len(cells), "not a chain of equal stages"
    return Counter(t for t, _ in cells)


def run_netlist(a, b):
    """The streams of every stage: x[k], y[k] as adder.sv names them."""
    xs, ys = [a], [b]
    for _ in range(STAGES):
        x, y = xs[-1], ys[-1]
        xs.append([p ^ q for p, q in zip(x, y)])
        ys.append([0] + [p & q for p, q in zip(x, y)][:-1])
    return xs, ys


def gate_cells():
    """The confluent cells that make the gates of each stage, read off the pattern: the XOR is a cell
    that compares and one that inverts, the AND a cell with two arrows into it."""
    at = lambda x, y: ADDER["cells"][y * ADDER["w"] + x]
    found = []
    for top, left in ((2, 11), (9, 12)):
        for j in range(STAGES // 2):
            x = left + 9 * j
            xor, land = [(x, top + 2), (x + 2, top + 2)], [(x + 6, top + 3)]
            assert all(at(*c) == 25 for c in xor + land), "no confluent cell where a gate should be"
            found.append({"XOR": xor, "AND": land, "x0": x - 1})
    return found


def check_pattern(gates):
    rng = random.Random(1)
    a, b = ([rng.getrandbits(1) for _ in range(BITS)] for _ in range(2))
    xs, ys = run_netlist(a, b)
    w = World(RULE, ADDER)
    for _ in range(200):
        w.step()
    # after each gate, the cell its result leaves by
    probes = {("XOR", k): (g["XOR"][1][0], g["XOR"][1][1] - 1) for k, g in enumerate(gates)}
    probes |= {("AND", k): (g["AND"][0][0] + 1, g["AND"][0][1]) for k, g in enumerate(gates)}
    probes |= {"S": S, "CO": CO}
    seen = {p: [] for p in probes}
    for t in range(BITS):
        if t:
            w.step()
        if a[t]:
            w.set(*A, EAST_ON)
        if b[t]:
            w.set(*B, EAST_ON)
        for p, cell in probes.items():
            seen[p].append(int(lit(w.get(*cell))))

    def lag(got, want):
        for d in range(0, 260):
            if got[d:] == want[: len(want) - d]:
                return d
        raise AssertionError("the pattern and the netlist differ")

    for k in range(STAGES):
        lag(seen["XOR", k], xs[k + 1])
        lag(seen["AND", k], [p & q for p, q in zip(xs[k], ys[k])])
    lag(seen["CO"], ys[STAGES])
    return lag(seen["S"], xs[STAGES])


def snapshot(late):
    """The pattern at work: sums 38 generations apart, at the moment the first of them is out."""
    sums = [(95, 92), (26, 72), (103, 124), (10, 74), (91, 54)]
    w = World(RULE, ADDER)
    for _ in range(200):
        w.step()
    for t in range(late + 11):
        if t:
            w.step()
        for n, pair in enumerate(sums):
            i = t - 1 - 38 * n
            for port, v in zip((A, B), pair):
                if 0 <= i < 8 and v >> i & 1:
                    w.set(*port, EAST_ON)
    return w.states()


# ---- drawing ------------------------------------------------------------------------------------

W, EDGE, FOOT = 1120, 20, 62  # the drawing, the dark margin around it, and more of it below for the wafer
TALL = 432  # height of the panels
INK, MID, SOFT = "#eaf2f8", "#b4c5d3", "#8ba0b2"
NIGHT, PANEL, WELL = "#050d17", "#081624", "#0d2031"
BLUE, GREEN, PLUM = "#4f9cff", "#3ddba6", "#a78bfa"
HEADS = {BLUE: ("#0f3f96", "#1f66d6"), GREEN: ("#0a5745", "#148a69"), PLUM: ("#3a2a7c", "#6a50c8")}
XOR, AND, FF = ("#1c56ad", "#86bdff"), ("#0c7a66", "#66ecd0"), ("#44357e", "#c4b5fd")
ONE = ("#ffb347", "#ffdca6", "#3b1e00")
WIRE, FORK = ("#173650", "#78b2d0"), ("#2e2458", "#a08de6")
TRACE = "#8fd6ea"
SANS = "Helvetica Neue, Helvetica, Arial, 'Liberation Sans', sans-serif"
MONO = "'DejaVu Sans Mono', Menlo, Consolas, 'Liberation Mono', monospace"
out = []


def n(v):
    return f"{v:.2f}".rstrip("0").rstrip(".") if v % 1 else f"{v:.0f}"


HALO = f' stroke="{NIGHT}" stroke-width="5" stroke-opacity=".8" stroke-linejoin="round" paint-order="stroke"'


def text(x, y, s, size=17, fill=MID, weight=None, anchor=None, extra=""):
    out.append(f'<text x="{n(x)}" y="{n(y)}" font-size="{n(size)}" fill="{fill}"'
               + (f' font-weight="{weight}"' if weight else "") + (f' text-anchor="{anchor}"' if anchor else "")
               + f"{extra}>{s}</text>")


def path(d, stroke=INK, sw=1.6, fill="none", extra=""):
    out.append(f'<path d="{d}" stroke="{stroke}" stroke-width="{n(sw)}" fill="{fill}"{extra}/>')


def rect(x, y, w, h, rx, fill, extra=""):
    out.append(f'<rect x="{n(x)}" y="{n(y)}" width="{n(w)}" height="{n(h)}" rx="{n(rx)}" fill="{fill}"{extra}/>')


def panel(x, w, colour, number, title, head=40):
    for spread, faint in ((12, .05), (7, .08), (3, .12)):
        rect(x, 0, w, TALL, 9, "none", f' stroke="{colour}" stroke-opacity="{faint}" stroke-width="{2 * spread}"')
    rect(x, 0, w, TALL, 9, PANEL)
    path(f"M{n(x)} {head}V9a9 9 0 0 1 9 -9H{n(x + w - 9)}a9 9 0 0 1 9 9V{head}z", "none", 0, f"url(#head{number})")
    rect(x, 0, w, TALL, 9, "none", f' stroke="{colour}" stroke-width="2"')
    out.append(f'<circle cx="{n(x + 23)}" cy="{head / 2:g}" r="12" fill="#fff"/>')
    text(x + 23, head / 2 + 6, number, 17, HEADS[colour][0], 700, "middle")
    text(x + 43, head / 2 + 7, title, 20, "#fff", 700)


def arrow(x1, x2, y, colour, dash=False):
    neck = x2 - 15
    if dash:
        path(f"M{n(x1)} {n(y)}H{n(neck + 1)}", colour, 7, extra=' stroke-dasharray="7 5"')
        path(f"M{n(neck)} {n(y - 12)}L{n(x2)} {n(y)}L{n(neck)} {n(y + 12)}z", "none", 0, colour)
    else:
        path(f"M{n(x1)} {n(y - 3.5)}H{n(neck)}V{n(y - 12)}L{n(x2)} {n(y)}L{n(neck)} {n(y + 12)}V{n(y + 3.5)}H{n(x1)}z", "none", 0, colour)


def gear(cx, cy, r, teeth, colour):
    pts = [f"{n(cx + r * q * cos(a))} {n(cy + r * q * sin(a))}" for k in range(teeth)
           for f, q in ((-.27, .77), (-.17, 1), (.17, 1), (.27, .77)) for a in [2 * pi * (k + f) / teeth]]
    path("M" + "L".join(pts) + "z", colour, 1.5, colour, ' stroke-linejoin="round"')
    out.append(f'<circle cx="{n(cx)}" cy="{n(cy)}" r="{n(r * .34)}" fill="#0b4a48"/>')


def code(x, y, source, size, lead):
    words = r"\b(module|endmodule|input|output|logic|assign|for|genvar|begin|end|always|posedge)\b"
    for i, line in enumerate(source.rstrip("\n").split("\n")):
        text(x, y + i * lead, i + 1, size - 2, "#6c88a1", anchor="end", extra=f' font-family="{MONO}"')
        s = line.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
        s = re.sub(r"(?<![\w;])\d+", lambda m: f'<tspan fill="#7ee8c4">{m.group(0)}</tspan>', s)
        s = re.sub(words, lambda m: f'<tspan fill="#6db3ff" font-weight="700">{m.group(0)}</tspan>', s)
        text(x + 10, y + i * lead, s, size, INK, extra=f' font-family="{MONO}" xml:space="preserve"')


def draw_netlist(x, y, w):
    """Every gate and every wire: the eight stages in rows of two, numbered as in the pattern."""
    lead, across, down = 24, 2, 80
    pitch = (w - 2 * lead) / across
    wire, dots, shapes, labels = [], [], [], []
    left, right = x + lead, x + w - lead
    for k in range(STAGES):
        x0, y0 = left + k % across * pitch, y + k // across * down
        top, low = y0 + 6, y0 + 50  # the wires x[k] and y[k]
        g0, end = x0 + 26, x0 + pitch
        cx, cy, ay = g0 + 27, top + 6, low - 6
        fx = cx + 5
        wire += [f"M{n(x0)} {n(top)}H{n(g0 + 5)}", f"M{n(x0 + 7)} {n(top)}V{n(low - 12)}H{n(g0)}",
                 f"M{n(x0)} {n(low)}H{n(g0)}", f"M{n(x0 + 15)} {n(low)}V{n(top + 12)}H{n(g0 + 5)}",
                 f"M{n(cx + 4)} {n(cy)}H{n(end - 6)}V{n(top)}H{n(end)}",
                 f"M{n(cx)} {n(ay)}H{n(fx)}", f"M{n(fx + 13)} {n(ay)}H{n(end - 6)}V{n(low)}H{n(end)}"]
        dots += [(x0 + 7, top), (x0 + 15, low)]
        a, b, m = g0 + 2, cx + 4, g0 + 18
        shapes += [(f"M{n(a)} {n(cy - 13)}Q{n(m)} {n(cy - 13)} {n(b)} {n(cy)}Q{n(m)} {n(cy + 13)} {n(a)} {n(cy + 13)}Q{n(a + 7)} {n(cy)} {n(a)} {n(cy - 13)}z", XOR),
                   (f"M{n(a - 4)} {n(cy - 13)}Q{n(a + 3)} {n(cy)} {n(a - 4)} {n(cy + 13)}", ("none", XOR[1])),
                   (f"M{n(g0)} {n(ay - 13)}H{n(g0 + 14)}a13 13 0 0 1 0 26H{n(g0)}z", AND),
                   (f"M{n(fx)} {n(ay - 11)}h13v22h-13zM{n(fx)} {n(ay + 4)}l4 3l-4 3", FF)]
        labels += [(g0 + 15, cy + 5, k + 1), (g0 + 12, ay + 5, k + 1)]
        if k % across == across - 1 and k < STAGES - 1:  # both results run back to the next row
            wire += [f"M{n(end)} {n(top)}h13V{n(y0 + 72)}H{n(left - 14)}V{n(top + down)}H{n(left)}",
                     f"M{n(end)} {n(low)}h6V{n(y0 + 65)}H{n(left - 7)}V{n(low + down)}H{n(left)}"]
    path("".join(wire), TRACE, 1.5)
    for px, py in dots:
        out.append(f'<circle cx="{n(px)}" cy="{n(py)}" r="2.6" fill="{TRACE}"/>')
    for d, (fill, stroke) in shapes:
        path(d, stroke, 1.7, fill, ' stroke-linejoin="round"')
    for px, py, s in labels:
        text(px, py, s, 13, "#fff", 700, "middle")
    last = y + (STAGES // across - 1) * down
    for name, px, py, anchor in (("a", left - 5, y + 11, "end"), ("b", left - 5, y + 55, "end"),
                                 ("s", right + 4, last + 11, None), ("co", right + 3, last + 55, None)):
        text(px, py, name, 16, INK, 700, anchor)


def draw_cells(x, y, c, cols, rows, states, role):
    """The cells of a rectangle of the pattern, c units wide each."""
    cw, cells = ADDER["w"], ADDER["cells"]
    for j in rows:
        for i in cols:
            rest, s = cells[j * cw + i], states[j * cw + i]
            if not rest:
                continue
            on = lit(s) or s > 25
            cx, cy, r = x + (i - cols[0] + .5) * c, y + (j - rows[0] + .5) * c, c * .23
            fill, line, mark = ONE if on else (WIRE[0], None, WIRE[1])
            sw = c * .05
            if (i, j) in role:
                f, line = XOR if role[i, j] == "XOR" else AND
                fill, mark, sw = ONE[0] if on else f, ONE[2] if on else line, max(1.6, c * .1)
            elif rest >= 25 and not on:
                fill, mark = FORK
            gap = max(.4, c * .045) + (sw / 2 if line else 0)
            rect(cx - c / 2 + gap, cy - c / 2 + gap, c - 2 * gap, c - 2 * gap, c * .15, fill,
                 f' stroke="{line}" stroke-width="{n(sw)}"' if line else "")
            shown = s if on else rest
            if is_arrow(shown):
                dx, dy = ((1, 0), (0, -1), (-1, 0), (0, 1))[(shown - 9) % 4]
                path(f"M{n(cx - .8 * r * dx - r * dy)} {n(cy - .8 * r * dy + r * dx)}L{n(cx + r * dx)} {n(cy + r * dy)}"
                     f"L{n(cx - .8 * r * dx + r * dy)} {n(cy - .8 * r * dy - r * dx)}z", "none", 0, mark)
            else:
                out.append(f'<circle cx="{n(cx)}" cy="{n(cy)}" r="{n(r)}" fill="none" stroke="{mark}" stroke-width="{n(c * .1)}"/>')


def draw_pattern(x, y, w, states, gates):
    """The whole adder without its long leads, and below it one stage, enlarged."""
    role = {cell: name for g in gates for name in ("XOR", "AND") for cell in g[name]}
    cols, rows = range(A[0] - 3, S[0] + 4), range(2, 14)
    side = 20
    c = (w - 2 * side) / len(cols)
    px, py = (lambda i: x + side + (i - cols[0]) * c), (lambda j: y + (j - rows[0]) * c)
    for k, g in enumerate(gates):
        top = 2 if k < 4 else 9
        rect(px(g["x0"]) + .5, py(top) - 2, 9 * c - 1, 5 * c + 4, 3, WELL)
        text(px(g["x0"]) + 4.5 * c, py(top) - 7 if k < 4 else py(top + 5) + 17, k + 1, 14, SOFT, 700, "middle")
    draw_cells(x + side, y, c, cols, rows, states, role)
    for name, at, j, anchor in (("a", px(cols[0]) - 4, A[1], "end"), ("b", px(cols[0]) - 4, B[1], "end"),
                                ("s", px(cols[-1] + 1) + 4, S[1], None), ("co", px(CO[0] + 2) + 4, CO[1], None)):
        text(at, py(j) + c / 2 + 5, name, 16, INK, 700, anchor)

    # the stage of the lower row with the most ones in it at this moment
    def ones(g):
        return sum(lit(states[j * ADDER["w"] + i]) for j in range(9, 14) for i in range(g["x0"], g["x0"] + 9))
    k = max(range(4, STAGES), key=lambda k: ones(gates[k]))
    part = range(gates[k]["x0"] - 1, gates[k]["x0"] + 10)
    big, below = w / len(part), py(14) + 42
    f0, f1, foot = px(part[0]), px(part[-1] + 1), py(14) + 22  # the frame takes in the number
    path(f"M{n(f0)} {n(foot)}L{n(x)} {n(below)}H{n(x + w)}L{n(f1)} {n(foot)}z", "none", 0, "#fff", ' opacity=".07"')
    path(f"M{n(f0)} {n(foot)}L{n(x)} {n(below)}M{n(f1)} {n(foot)}L{n(x + w)} {n(below)}", SOFT, 1)
    rect(f0, py(9) - 2, f1 - f0, foot - py(9) + 2, 3, "none", f' stroke="{INK}" stroke-width="1.6"')
    rect(x, below, w, 5 * big, 5, WELL, f' stroke="{INK}" stroke-width="1.6"')
    draw_cells(x, below, big, part, range(9, 14), states, role)
    text(x + big / 2, below + big / 2 + 8, k + 1, 22, SOFT, 700, "middle")  # that corner is bare ground


def spectrum(nm):
    """Roughly the colour of light of one wavelength, as three amounts of light."""
    bump = lambda at, wide: exp(-(((nm - at) / wide) ** 2))
    return bump(612, 48) + .32 * bump(425, 22), bump(545, 44), 1.1 * bump(458, 34)


# where the disc is and how large; where the light is, in radii of the disc; the period of the
# grating in nm; how far a streak spreads; the distance in focus and the strength of the lens.
# Chosen by eye.
LOOK = {"at": (196, 698, 2100), "light": (.9, .9, .8), "period": 1300, "wide": .55, "focus": 3.69, "lens": 230}


def wafer(panels, bottom):
    """A silicon wafer behind the drawing. This part is decoration, but its colours are not painted:
    the chips on a wafer are a grating with lines both ways, and a grating of period d sends the
    wavelength d (sin i + sin o) / m towards the eye. That is worked out here for every chip, for a
    disc that leans back, one light and one eye; the streaks of the rainbow come out by themselves.
    The eye is a camera: a chip off the distance in focus is blurred as a thin lens would blur it."""
    lean, away, turn = radians(48), 3.4, radians(-17)
    cx, cy, size = LOOK["at"]
    light, eye, period = LOOK["light"], (0, -away * sin(lean), away * cos(lean)), LOOK["period"]

    def screen(u, v):  # a point of the disc, radius 1, on the page
        deep = away + v * sin(lean)
        return cx + size * u / deep, cy - size * v * cos(lean) / deep

    def turned(u, v):
        return u * cos(turn) - v * sin(turn), u * sin(turn) + v * cos(turn)

    def towards(at, u, v):
        d = (at[0] - u, at[1] - v, at[2])
        far = (d[0] ** 2 + d[1] ** 2 + d[2] ** 2) ** .5
        return d[0] / far, d[1] / far

    wide, tall = .0335, .0265
    chips = []  # (distance, colour, outline, block inside, brightness)
    dice = random.Random(7)
    for i in range(-40, 41):
        for j in range(-45, 46):
            corners = [turned((i + a) * wide, (j + b) * tall) for a, b in ((.04, .05), (.96, .05), (.96, .95), (.04, .95))]
            shade = dice.uniform(.86, 1.08)
            if max(hypot(*q) for q in corners) > .972:
                continue
            q = [screen(*c) for c in corners]
            xs, ys = [a for a, _ in q], [b for _, b in q]
            hidden = max(ys) < TALL and (max(xs) < 262 or min(xs) > panels[1])
            if hidden or max(xs) < -EDGE or min(ys) > bottom or min(xs) > W:
                continue
            u, v = turned((i + .5) * wide, (j + .5) * tall)
            a, b = towards(light, u, v), towards(eye, u, v)
            along = turned(1, 0), turned(0, 1)
            across = [(a[0] + b[0]) * e[0] + (a[1] + b[1]) * e[1] for e in along]
            mirror = .5 * exp(-(hypot(*across) / .2) ** 2)  # order 0: the light itself
            glow = [.035 + mirror, .060 + mirror, .100 + 1.1 * mirror]
            for here, other in (across, across[::-1]):
                for m in range(1, 5):
                    part = spectrum(period * abs(here) / m)
                    k = 1.2 / m ** .5 * exp(-((other / LOOK["wide"]) ** 2))
                    glow = [g + k * c for g, c in zip(glow, part)]
            fill = "#" + "".join(f"{int((1 - exp(-1.2 * g * shade)) ** .85 * 31.99) * 8:02x}" for g in glow)
            step = lambda pts: "M" + "l".join([f"{pts[0][0]:.1f} {pts[0][1]:.1f}"] + [
                f"{pts[t + 1][0] - pts[t][0]:.1f} {pts[t + 1][1] - pts[t][1]:.1f}" for t in range(len(pts) - 1)]) + "z"
            inner = step([screen(*turned((i + a) * wide, (j + b) * tall)) for a, b in ((.14, .16), (.5, .16), (.5, .6), (.14, .6))])
            chips.append((away + v * sin(lean), fill, step(q), inner, sum(glow)))

    def blur(deep):
        return LOOK["lens"] * abs(1 / deep - 1 / LOOK["focus"])

    edge = [(away + sin(t * pi / 180) * sin(lean), screen(cos(t * pi / 180), sin(t * pi / 180))) for t in range(181)]
    disc = "M" + "L".join(f"{x:.1f} {y:.1f}" for _, (x, y) in edge) + "z"
    filters, parts = [], [f'<path d="{disc}" fill="#0a1626" filter="url(#soft)"/>']
    near, far, layers = min(c[0] for c in chips), max(c[0] for c in chips), 10

    def lens(name, amount):
        filters.append(f'<filter id="{name}" filterUnits="userSpaceOnUse" x="{-EDGE - 40}" y="280" width="{W + 2 * EDGE}" height="{n(bottom - 240)}">'
                       f'<feGaussianBlur stdDeviation="{amount:.2f}"/></filter>')

    lens("soft", 3)
    lens("bloom", 15)
    # far to near, each layer reaching under the next so that no seam shows between two blurs
    for k in reversed(range(layers)):
        a, b = (near + (far - near) * q / layers for q in (k, k + 1))
        amount = blur((a + b) / 2)
        reach = 2.6 * amount / 430 + 1e-9
        colours, blocks = {}, []
        for deep, fill, outline, inner, _ in chips:
            if a - reach <= deep <= b + reach:
                colours.setdefault(fill, []).append(outline)
                blocks.append(inner)
        rim = [f"M{x:.1f} {y:.1f}L{x2:.1f} {y2:.1f}" for (d, (x, y)), (_, (x2, y2)) in zip(edge, edge[1:]) if a <= d <= b]
        sharp = amount < .4
        if not sharp:
            lens(f"lens{k}", amount)
        parts.append("<g>" if sharp else f'<g filter="url(#lens{k})">')
        parts += [f'<path d="{"".join(d)}" fill="{fill}"/>' for fill, d in sorted(colours.items())]
        parts += [f'<path d="{"".join(blocks)}" fill="#04101c" fill-opacity=".28"/>',
                  f'<path d="{"".join(rim)}" fill="none" stroke="#9cc3d8" stroke-opacity=".2" stroke-width="1.2"/>', "</g>"]
    # what a lens adds of its own: light that spills from the brightest chips
    ranked = sorted(chips, key=lambda c: -c[4])
    parts.append('<g filter="url(#bloom)" opacity=".5">' + "".join(f'<path d="{c[2]}" fill="{c[1]}"/>' for c in ranked[:150]) + "</g>")
    parts.append(f'<path d="{disc}" fill="url(#lie)"/>')
    shade = f'<rect x="{-EDGE}" y="{-EDGE}" width="{W + 2 * EDGE}" height="{n(bottom + EDGE)}" fill="url(#vignette)"/>'
    return ["<defs>" + "".join(filters) + "</defs>", '<g id="wafer">'] + parts + ["</g>", shade]


def key(x, y, fill, stroke, sw, s):
    rect(x, y - 12, 14, 14, 2.6, fill, f' stroke="{stroke}" stroke-width="{sw}"')
    text(x + 20, y, s, 16)


def draw_card():
    browser = next((b for b in (shutil.which(x) or x for x in BROWSERS) if Path(b).is_file()), None)
    if not browser:
        print("no Chrome, Chromium or Edge was found: the card is left as it was")
        return
    w, h = CARD
    card = OUT.with_suffix(".png")
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        sheet, shot = Path(folder, "card.html"), Path(folder, "card.png")
        sheet.write_text(f'<!doctype html><style>body{{margin:0;background:{NIGHT};overflow:hidden}}img{{display:block;width:{w}px;height:{h}px}}</style>'
                         f'<img src="{OUT.as_uri()}">', encoding="utf-8")
        subprocess.run([browser, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--no-first-run", "--force-device-scale-factor=1",
                        f"--user-data-dir={Path(folder, 'profile')}", f"--window-size={w},{h}", f"--screenshot={shot}", sheet.as_uri()],
                       capture_output=True, timeout=60, check=True)
        png = shot.read_bytes()
    size = tuple(int.from_bytes(png[k:k + 4], "big") for k in (16, 20))
    assert size == CARD, f"the browser gave a card of {size}"
    card.write_bytes(png)
    print(f"{card.name}: {w} x {h}, {len(png):,} bytes")


def main():
    check_evaluator()
    count = stages_of_netlist()
    gates = gate_cells()
    late = check_pattern(gates)
    states = snapshot(late)
    source = (HERE / "adder.sv").read_text(encoding="utf-8")

    first, tool, third, short, long = 262, 114, 250, 32, 46
    x2 = first + short
    x3 = x2 + tool + short
    x4 = x3 + third + long
    level = 212

    panel(0, first, BLUE, 1, "RTL description")
    rect(10, 50, first - 20, 328, 6, WELL)
    code(32, 72, source, 13.7, 18.7)
    text(14, 400, "What moves between the")
    text(14, 421, "registers at each clock tick.")
    arrow(first + 5, x2 - 5, level, "url(#go1)")

    # the one stage that is a tool and not a form of the circuit
    rect(x2, level - 74, tool, 148, 11, "url(#tool)", ' stroke="url(#rim)" stroke-width="2.5"')
    out.append(f'<circle cx="{x2 + tool / 2:g}" cy="{level - 74}" r="13" fill="#fff"/>')
    text(x2 + tool / 2, level - 68, 2, 17, HEADS[GREEN][0], 700, "middle")
    gear(x2 + tool / 2 - 11, level - 24, 20, 8, "#7df0dc")
    gear(x2 + tool / 2 + 18, level - 41, 12, 8, "#c9fbf0")
    text(x2 + tool / 2, level + 29, "Logic", 20, "#fff", 700, "middle")
    text(x2 + tool / 2, level + 53, "synthesis", 20, "#fff", 700, "middle")
    text(x2 + tool / 2, level + 98, "by Yosys", 17, MID, None, "middle", HALO)
    arrow(x2 + tool + 5, x3 - 5, level, "url(#go2)")

    panel(x3, third, GREEN, 3, "Gate-level netlist")
    draw_netlist(x3 + 8, 66, third - 16)
    text(x3 + 14, 400, f'<tspan fill="{XOR[1]}" font-weight="700">{count["XOR"]} XOR</tspan>, '
         f'<tspan fill="{AND[1]}" font-weight="700">{count["AND"]} AND</tspan> and')
    text(x3 + 14, 421, f'<tspan fill="{FF[1]}" font-weight="700">{count["DFF_P"]} flip-flops</tspan>, in 8 stages.')
    arrow(x3 + third + 6, x4 - 5, level, PLUM, dash=True)

    panel(x4, W - x4, PLUM, 4, "Cellular automata pattern")
    draw_pattern(x4 + 14, 68, W - x4 - 28, states, gates)
    key(x4 + 14, 400, XOR[0], XOR[1], 2, "XOR, two cells")
    key(x4 + 162, 400, AND[0], AND[1], 2, "AND")
    key(x4 + 240, 400, ONE[0], ONE[1], 1, "a 1 on its way")
    key(x4 + 14, 421, WIRE[0], WIRE[1], 1, "wire, each cell a flip-flop")
    key(x4 + 240, 421, FORK[0], FORK[1], 1, "fork or crossing")

    # what of this exists, and what does not
    y = TALL + 14
    for a, b, colour, head, line in (
            (0, x3 + third, "url(#rim)", "Automated for decades", "Describe a circuit, get its gates."),
            (x3 + third + 10, W, PLUM, "What this programme asks for", "Get its cells, with a proof. These were laid out by hand.")):
        path(f"M{n(a + 1)} {y}v8H{n(b - 1)}v-8", colour if colour == PLUM else GREEN, 2)
        text((a + b) / 2, y + 31, head, 19, "#fff", 700, "middle", HALO)
        text((a + b) / 2, y + 53, line, 17, "#cfdde8", None, "middle", HALO)
    total = y + 58
    out.insert(0, f'<ellipse cx="{(x3 + third) / 2:g}" cy="{y + 38}" rx="215" ry="46" fill="url(#calm)"/>')  # behind the text on the wafer

    full, high = W + 2 * EDGE, total + 2 * EDGE + FOOT
    silicon = wafer((0, x3), high - EDGE)

    def ramp(name, stops, way='x2="1" y2="0"'):
        steps = "".join(f'<stop offset="{i / (len(stops) - 1):g}" stop-color="{s}"/>' for i, s in enumerate(stops))
        return f'<linearGradient id="{name}" x1="0" y1="0" {way}>{steps}</linearGradient>'

    def glow(name, cx, cy, colour):
        return (f'<radialGradient id="{name}" cx="{cx}" cy="{cy}" r=".6"><stop offset="0" stop-color="{colour}" stop-opacity=".2"/>'
                f'<stop offset="1" stop-color="{colour}" stop-opacity="0"/></radialGradient>')

    defs = "".join([ramp("head1", HEADS[BLUE]), ramp("head3", HEADS[GREEN]), ramp("head4", HEADS[PLUM]),
                    ramp("tool", ("#0f7a68", "#0a2f45"), 'x2="0" y2="1"'), ramp("rim", ("#38c6ff", "#5ef0b0")),
                    ramp("lie", ("#050d17", "#050d17")).replace("/><", ' stop-opacity=".25"/><', 1).replace('"/></l', '" stop-opacity="0"/></l'),
                    ramp("go1", ("#3f8cff", "#38c6ff")), ramp("go2", ("#5ef0b0", "#3ddba6")),
                    glow("calm", .5, .5, NIGHT).replace('r=".6"', 'r=".5"').replace('opacity=".2"', 'opacity=".85"'),
                    f'<radialGradient id="vignette" cx=".5" cy=".5" r=".72"><stop offset=".55" stop-color="{NIGHT}" stop-opacity="0"/>'
                    f'<stop offset="1" stop-color="{NIGHT}" stop-opacity=".5"/></radialGradient>',
                    glow("g1", .08, .2, "#1f66d6"), glow("g2", .48, 0, "#148a69"), glow("g3", .85, .9, "#6a50c8")])
    ground = "".join(f'<rect x="{-EDGE}" y="{-EDGE}" width="{full}" height="{high}" fill="{f}"/>'
                     for f in (NIGHT, "url(#g1)", "url(#g2)", "url(#g3)"))
    svg = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{full}" height="{high}" viewBox="{-EDGE} {-EDGE} {full} {high}" font-family="{SANS}">\n'
           f"<title>An 8-bit serial adder as RTL, as gates and as cells of Hutton32b</title>\n"
           f"<!-- drawn by figure.py from adder.sv, netlist.json and the article's own circuit; do not edit -->\n"
           f"<defs>{defs}</defs>\n{ground}\n" + "\n".join(silicon + out) + "\n</svg>\n")
    OUT.write_text(svg, encoding="utf-8", newline="\n")
    print(f"{OUT.name}: {full} x {high}, {len(svg):,} bytes; {dict(count)}; answers {late} generations later; "
          f"pattern = netlist on {BITS:,} random bits")
    draw_card()


if __name__ == "__main__":
    main()
