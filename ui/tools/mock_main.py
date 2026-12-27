"""The drawing of the main window in ui/spec.html, made of the kit's pieces from the engines' own data.

    python ui/tools/mock_main.py            # rewrites the section `main` of ui/spec.html
    python ui/tools/mock_main.py swatches PATH/TO/ui-spec-artifact/scripts/hdr_swatch.py
                                            # first makes ui/mock/light again: the lit colour of each state a
                                            # changed cell is in (the script refuses to draw while it is stale)

One state is drawn: `squares.rle` under Hutton32 at generation 20,480, at full speed on the CPU alone, in a
window of 2560 x 1440. The window is HTML in the kit's classes (ui/tools/kit.py writes them into the
specification); what the kit has no piece for, because it is GHL's own subject, is a drawing: the cells, the
overlay of tiles, the rule's network. What it is drawn from:

    research/out/figparts/              written by `cargo run --release --example figparts` in ghl/:
        figparts.json, squares_20480.bin, squares_20480_before.bin, squares_series.bin
                                        the cells at generation 20,480 and two generations before, the CPU
                                        tiles held and stepped with their strips, and the strips stepped in
                                        each of 65,536 generations
    ghl/src/rule/generated/hutton32.netlist
                                        the rule's gate network, evaluated here on 32 cells of the pattern
    research/patterns/, research/hutton32-computer/, research/golly/Patterns/
                                        the library's folders of patterns, as they are on disk and in the
                                        program's order: the project's, then two submodules, Hutton32-Computer's
                                        (where squares.rle is) and Golly's collection; each file's rule is the
                                        one its own header names
    research/logs/2026-12-02/uibench-cpu.tsv
                                        the session's own numbers on this pattern: rates, frames, races
    ui/tools/pictos.py                  the lamps: a pictogram for every visual and overlay of the registry, and every panel

The script checks what it draws: two steps of the network from the cells of generation 20,478 give the cells
of generation 20,480, the strips drawn as stepped and as changed are as many as the engine reported, the lamps
that are lit are those of the visuals and overlays the window shows, and no instrument lies over a live cell.
The layout of the network is research/tools/ddgraph.py, as in the paper's figures.

The drawing answers two things, because its reader asked for them: while Alt is held down the keys panel stands in
its middle (the keyboard of ui/tools/keyboard.py), and a button under it opens it over the whole screen.
"""
import base64
import csv
import html
import json
import math
import os
import re
import struct
import sys
import urllib.parse
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
SPEC = os.path.join(ROOT, "ui", "spec.html")
DATA = os.path.join(ROOT, "research", "out", "figparts")
sys.path.insert(0, os.path.join(ROOT, "research", "tools"))
from ddgraph import layered  # noqa: E402
import controls  # noqa: E402
import icons  # noqa: E402
import keyboard  # noqa: E402
import kit  # noqa: E402
import pictos  # noqa: E402
import wires  # noqa: E402
from kit import arc, ic, polar, stage  # noqa: E402

W, H = 2560, 1440            # the window: a display of 2560 x 1440, one unit of the drawing a device pixel
UX, UY, PX = 320, 100, 3     # the universe's cell (0, 0) in the window, and the pixels of a cell
TILE, STRIP = 64, 4          # the CPU's tiles: 64 x 64 cells, in strips of 4 rows
TZ = 4                       # the pixels of a cell in the enlarged tile
RY = 44                      # where the rulers begin, under the top strip
OWN = ("hutton32-computer", "misc/squares.rle")  # the pattern that is open: its folder of the library, its path in it
# the menus: a group of the key table each, in the order a person looks for them
MENUS = ("File", "Edit", "View", "Run", "Overlays", "Visuals", "Light", "Instruments", "Panel", "Window", "Palette and focus")
# the tools, by kind: an action, how it stands (on: its switch is on; off: it cannot run now), another icon
TOOLS = ((("run.rewind",), ("run.play", "is-on", "pause"), ("run.step",), ("run.slower",), ("run.faster",), ("run.max", "is-on")),
         (("edit.draw",), ("edit.select",), ("edit.copy", "is-off"), ("edit.paste",), ("edit.undo", "is-off"), ("edit.redo", "is-off")),
         (("view.zoom-out",), ("view.zoom-in",), ("view.fit",), ("view.cursor", "is-on")),
         (("overlay.tiles", "is-on"), ("light.activity", "is-on"), ("full.toggle",), ("own.shot",)))
TIP = "run.max"              # the tool the pointer rests on
WORK_H = 236                 # the height of the chart of the tiles at work
TY = 315                     # the top of the left column: 16 under the readout's lines about the pattern
GAP = 16                     # the least room between two panels that are not snapped (more than the snap's 10)
# the lamps that are lit: the visuals and overlays the window shows (checked against what it draws)
LIT = {"overlay.tiles", "visrule.word", "visrule.cells", "visrule.planes", "viseng.selection", "viseng.strips", "viseng.work", "viseng.holder"}
# and the panels', each by what this drawing binds it to
PANELS_AT = {"frame.status": "frame.status", "probe.dial": "run.speed", "vis.boards": "vis.boards", "frame.left": "file.library", "probe.frames": "probe.frames",
             "probe.hud": "viseng.holder", "probe.cell": "probe.cell", "probe.log": "probe.log"}
PANEL = kit.PANEL_BUTTONS
KU = 64                      # the keys panel's keyboard, while Alt is held: the pixels of a unit (ui/tools/keyboard.py)
# how a cell glows in the frame it changed, before it falls back to once over the frames after: five times its colour's
# light at paper white, or as many as the display's peak lets that colour have without paling it (kit.glow_times)
GLOW = kit.GLOW_MAX
MOCK_LIGHT = os.path.join(ROOT, "ui", "mock", "light")


# ---- data ------------------------------------------------------------------------------------------

class Net:
    """A netlist file of ca-rule: INPUT names, `t = OP a [b]` in evaluation order, OUTPUT name signal."""

    def __init__(self, path):
        self.inputs, self.gates, self.outputs, self.order = [], {}, {}, []
        for line in open(path, encoding="utf-8"):
            t = line.split("#")[0].split()
            if not t:
                continue
            if t[0] == "INPUT":
                self.inputs += t[1:]
            elif t[0] == "OUTPUT":
                self.outputs[t[1]] = t[2]
            else:
                assert t[1] == "=" and t[2] in ("AND", "OR", "XOR", "NOT"), line
                self.gates[t[0]] = (t[2], t[3:])
                self.order.append(t[0])

    def evaluate(self, words, mask):
        v = dict(words)
        for n in self.order:
            op, a = self.gates[n]
            v[n] = (~v[a[0]] & mask) if op == "NOT" else v[a[0]] & v[a[1]] if op == "AND" else v[a[0]] | v[a[1]] if op == "OR" else v[a[0]] ^ v[a[1]]
        return v

    def depth(self):
        lvl = {i: 0 for i in self.inputs}
        for n in self.order:
            lvl[n] = 1 + max(lvl[a] for a in self.gates[n][1])
        return max(lvl[s] for s in self.outputs.values())


def planes_of(cells):
    """Bit k of every cell as one integer per k: bit i belongs to cell i."""
    return [int(bytes(48 + ((c >> k) & 1) for c in reversed(cells)).decode(), 2) for k in range(5)]


def neighbour_words(planes, fw, full):
    """The network's 25 inputs from the five planes of a grid of width `fw` with a dead margin."""
    words = {}
    for name, shift in (("c", 0), ("n", fw), ("e", -1), ("s", -fw), ("w", 1)):
        for k, p in enumerate(planes):
            words[f"{name}{k}"] = (p << shift) & full if shift >= 0 else p >> -shift
    return words


def png_indexed(rows, palette):
    """A palette PNG, a pixel a cell; state 0 is left clear, so the ground shows where nothing lives."""
    raw = b"".join(b"\x00" + bytes(r) for r in rows)

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    plte = b"".join(bytes(c) for c in palette)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", len(rows[0]), len(rows), 8, 3, 0, 0, 0))
            + chunk(b"PLTE", plte) + chunk(b"tRNS", b"\x00") + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def uri(png):
    return "data:image/png;base64," + base64.b64encode(png).decode()


def tsv(path):
    with open(path, encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def sci(v):
    """4.45 and 4 for 44,491: the digits and the power of ten."""
    e = int(math.floor(math.log10(v)))
    return f"{v / 10 ** e:.2f}", e


# ---- the pieces of a drawing --------------------------------------------------------------------------

def T(x, y, s, size=10, weight=600, fill="--c-ink3", anchor=None, more=""):
    """Words in a drawing, in the kit's face. `s` is markup: an exponent is `up()`."""
    a = f' text-anchor="{anchor}"' if anchor else ""
    return f'<text x="{x:.1f}" y="{y:.1f}"{a}{more} style="font:{weight} {size}px var(--c-font);fill:var({fill})">{s}</text>'


def up(e):
    """An exponent: the face has no raised digits."""
    return f'<tspan dy="-0.45em" style="font-size:64%">{e}</tspan><tspan dy="0.29em">​</tspan>'


def seg(cx, cy, r0, r1, a):
    x0, y0 = polar(cx, cy, r0, a)
    x1, y1 = polar(cx, cy, r1, a)
    return f"M{x0:.1f},{y0:.1f}L{x1:.1f},{y1:.1f}"


def glow_lights(pal, states):
    """The lit colour of every state a changed cell is in: {name: {colour, times}}, for ui/mock/light."""
    return {f"s{s}": {"colour": "#%02X%02X%02X" % pal[s], "times": kit.glow_times("#%02X%02X%02X" % pal[s], GLOW)} for s in sorted(states)}


KEEP = []    # the boxes of the instruments, which the lattice keeps out of


def at(x, y, w=None, h=None, inner="", item=None, n=None, cls="", more="", box=None, keep=True, right=None):
    """A thing at its place in the window; with `item` it is bound to the registry, with `n` it wears a callout.
    `box`: its size where the markup does not give one. A thing that holds panel buttons is a panel (`.k-pane`):
    the buttons are in it while the pointer is over it. `keep=False`: a part of another thing, placed inside it.
    `right`: the thing stands that far from the window's right edge and is as wide as what it holds; `x` is then
    ignored and `box` gives the width it is reckoned at."""
    bw_, bh_ = box or (w, h)
    if right is not None:
        x = W - right - bw_
    if keep:
        KEEP.append((x - 8, y - 8, x + bw_ + 8, y + bh_ + 8))
    if 'class="k-ctl' in inner and not re.search(r'k-pane[ "]', inner):
        cls = (cls + " k-pane").strip()
    b = f' data-item="{item}"' if item else ""
    cl = f'<span class="cl">{n}</span>' if n else ""
    size = (f"width:{w}px;" if w is not None else "") + (f"height:{h}px;" if h is not None else "")
    side = f"right:{right}px" if right is not None else f"left:{x}px"
    return f'<div class="at{" " + cls if cls else ""}"{b}{more} style="{side};top:{y}px;{size}">{cl}{inner}</div>'


def named(act):
    """An action's name and its key, both taken by the page from the key table."""
    return f'<span class="nm" data-act="{act}"></span><i class="k-key"><b class="ky" data-act="{act}"></b></i>'


def ctl(cls="", n=None):
    """The five small buttons of a panel: its settings, into a window of its own, down to its head, as large as the
    window, away.
    They are drawn only while the pointer is over their panel, so a callout stands on their place, not on them."""
    b = (f'<span class="k-ctl{" " + cls if cls else ""}">'
         + "".join(f'<i data-act="{a}">{ic(icons.of_action(a))}</i>' for a in PANEL) + "</span>")
    return f'<span class="ctlw" data-item="frame.panel-hover"><span class="cl">{n}</span>{b}</span>' if n else b


def lock(cls=""):
    """The padlock of a panel that follows the cursor (`vis.lock`), open: it stands before the five buttons and, like them,
    is drawn only while the pointer is over its panel. Shut, it would be warm and there at all times."""
    return f'<span class="k-lock{" " + cls if cls else ""}" data-item="vis.lock"><i data-act="panel.lock">{ic("lock-open")}</i></span>'


def head(icon, name, n=None, tag=False):
    """A panel's head: its icon and its name, and its buttons at the right. `tag`: the small head of a thing that
    has no plate."""
    if tag:
        return f'<div class="hd"><div class="k-tag th">{ic(icon, "k-small")}{name}</div>{ctl(n=n)}</div>'
    return f'<div class="hd"><div class="k-head">{ic(icon)}{name}</div>{ctl(n=n)}</div>'


def library():
    """The drawer's rows, as the program lists its library (ui/src/patterns.rs, known_folders): its folders of patterns
    as they are on disk, in its order, each named as the program names it: the project's (research/patterns), then
    Hutton32-Computer's (research/hutton32-computer, a submodule), open at the open pattern's folder, then Golly's
    collection (research/golly/Patterns, a submodule, named by the folder its Patterns folder is in). A folder's count
    is the patterns in it, a folder with none left out; a file's detail is the rule its own header names. A row:
    (kind, depth, name, detail, open or chosen). Also the count of each folder of the library, by its name."""
    roots = [os.path.join(ROOT, "research", "patterns"), os.path.join(ROOT, "research", "hutton32-computer"),
             os.path.join(ROOT, "research", "golly", "Patterns")]

    def named(d):
        up = os.path.basename(os.path.dirname(d))
        return up if os.path.basename(d).lower() == "patterns" and up != "research" else os.path.basename(d)

    def pattern(n):
        return n.lower().endswith((".rle", ".mc", ".rle.gz", ".mc.gz"))

    def count(d):
        return sum(1 for _, _, fs in os.walk(d) for f in fs if pattern(f))

    def rule(p):
        """The rule a pattern file's header names: an RLE's `rule =`, a macrocell's #R line."""
        text = open(p, encoding="utf-8", errors="replace").read(1 << 16)
        m = re.search(r"^\s*x\s*=.*?rule\s*=\s*([^\s,]+)", text, re.M | re.I) if p.lower().endswith(".rle") else re.search(r"^#R\s+(\S+)", text, re.M)
        assert m, f"{p} names its rule"
        return m.group(1)

    def listing(d, rel, depth, opened):
        names = sorted(os.listdir(d), key=str.lower)
        out = []
        for n in names:
            sub = os.path.join(d, n)
            if os.path.isdir(sub) and count(sub):
                is_open = rel + n in opened
                out.append(("dir", depth, n, count(sub), is_open))
                if is_open:
                    out += listing(sub, rel + n + "/", depth + 1, opened)
        for n in names:
            if pattern(n) and os.path.isfile(os.path.join(d, n)):
                out.append(("file", depth, n, rule(os.path.join(d, n)), rel + n == OWN[1]))
        return out
    rows = []
    for d in roots:
        mine = named(d) == OWN[0]
        rows.append(("dir", 0, named(d), count(d), mine))
        if mine:
            rows += listing(d, "", 1, {os.path.dirname(OWN[1])})
    assert sum(1 for r in rows if r[0] == "file" and r[4]) == 1
    return rows, {named(d): count(d) for d in roots}


def work(w, h, tiles, cur, empty):
    """Every tile plain cells hold as a point: its live cells across, the strips of it the last generation stepped
    up, joined to the root of the stepped tiles or of the sleeping ones. `tiles`: (live cells, strips stepped,
    stepped or not) of each; `cur`: the one under the cursor; `empty`: the tiles held with no live cell, asleep."""
    x0, x1, y0, y1, root_y = 30, w - 12, 24, h - 48, h - 16
    full, every = 3200, TILE // STRIP
    assert max(t[0] for t in tiles) <= full and max(t[1] for t in tiles) <= every

    def bx(p):
        return x0 + (x1 - x0) * p / full

    def by(k):
        return y1 - (y1 - y0) * k / every

    def fibre(rx, x, y):
        return f"M{rx:.1f},{root_y}C{rx:.1f},{root_y - 0.62 * (root_y - y):.1f} {x:.1f},{y + 0.3 * (root_y - y):.1f} {x:.1f},{y:.1f}"
    o = ['<path class="k-c-grid" d="' + "".join(f"M{x0 - 6},{by(k):.1f}H{x1}" for k in (0, every // 2, every)) + '"/>']
    for k in (0, every // 2, every):
        o.append(T(x0 - 10, by(k) + 3.5, str(k), 10, 600, "--c-ink3", "end"))
    o.append('<path class="k-g-tick" d="' + "".join(f"M{bx(p):.1f},{y0 - 5}v5" for p in range(0, full, 1000)) + '"/>')
    for p in range(0, full, 1000):
        o.append(T(bx(p), y0 - 9, f"{p:,}", 10, 600, "--c-ink3", "middle"))
    roots = {}
    for k, (colour, name, ink) in enumerate((("--c-eng-tiles", "stepped", "--c-eng-tiles"), ("--k-chrome2", "asleep", "--c-ink2"))):
        rx = x0 + (x1 - x0) * (0.3, 0.76)[k]
        roots[k == 0] = rx
        mine = [t for t in tiles if t[2] == (k == 0)] + ([(0, 0, False)] if k and empty else [])
        fib = "".join(fibre(rx, bx(p), by(q)) for p, q, _ in mine)
        pts = "".join(f"M{bx(p) - 1.3:.1f},{by(q):.1f}a1.3,1.3 0 1,0 2.6,0a1.3,1.3 0 1,0 -2.6,0" for p, q, _ in mine)
        n = sum(1 for t in tiles if t[2] == (k == 0)) + (empty if k else 0)
        o.append(f'<g style="--e:var({colour})"><path class="k-c-fib" d="{fib}"/><path class="k-c-pt" d="{pts}"/>'
                 f'<circle class="k-g-ring" cx="{rx:.1f}" cy="{root_y}" r="9"/><circle class="k-c-dot" cx="{rx:.1f}" cy="{root_y}" r="2.4"/></g>'
                 + T(rx - 16, root_y + 4, f'{name} <tspan style="font-size:10px;fill:var(--c-ink3)">{n}</tspan>', 12, 600, ink, "end"))
    p, q, st = cur
    x, y = bx(p), by(q)
    o.append(f'<path class="k-c-now" data-lit="hot" d="{fibre(roots[st], x, y)}"/><circle class="k-c-now" data-lit="hot" cx="{x:.1f}" cy="{y:.1f}" r="4.5"/>')
    return "".join(o)


# the dial's scale: logarithmic from the slowest rung (a generation every 16 s) to 2^40 a second, then cut, and
# past the cut its end, as fast as the frames allow ("max")
DIAL_LO, DIAL_HI = -4, 40
DIAL_JUMP = 24.0             # degrees from 2^40 to max; the scale is cut between them


def dial_angle(v, a0=135.0, a1=405.0):
    """Where `v` generations a second stands on the dial's scale, in degrees clockwise from three o'clock: past 2^40
    at 2^40, and `math.inf` (as fast as the frames allow) at the scale's end, past the cut."""
    if v == math.inf:
        return a1
    o = min(max(math.log2(v), DIAL_LO), DIAL_HI) if v > 0 else DIAL_LO
    return a0 + (a1 - DIAL_JUMP - a0) * (o - DIAL_LO) / (DIAL_HI - DIAL_LO)


DIAL_TURN_MOST = 30.0        # degrees a second the ring turns at 2^40 and past it: once round in twelve seconds


def dial_turn_speed(v):
    """How fast the dial's ring turns at `v` generations a second, in degrees a second: in proportion to where the
    rate stands on the scale's logarithm, still at its slowest rung, DIAL_TURN_MOST at 2^40."""
    if v <= 0:
        return 0.0
    return DIAL_TURN_MOST * (min(max(math.log2(v), DIAL_LO), DIAL_HI) - DIAL_LO) / (DIAL_HI - DIAL_LO)


def dial(rate, rate_first, fps, ask=math.inf, held=False, ghost=None):
    """The dial: every speed on a logarithmic scale, the speed had as a band in its engine's colour with a needle,
    a notch where the first run stood, and who held the state over the last minute as the inner ring."""
    c, R, a0, a1 = 160, 105, 135.0, 405.0
    top = a1 - DIAL_JUMP                        # 2^40
    cut0, cut1 = top + 6, a1 - 12               # the cut in the scale between 2^40 and max

    def slash(a):                               # where the scale is cut, a stroke across it at 45° to its marks
        x, y = polar(c, c, R, a)
        m = math.radians((cut0 + cut1) / 2 + 45)
        dx, dy = 6 * math.cos(m), 6 * math.sin(m)
        return f"M{x - dx:.1f},{y - dy:.1f}L{x + dx:.1f},{y + dy:.1f}"
    o = [f'<circle cx="{c}" cy="{c}" r="150" style="fill:var(--c-bg);fill-opacity:.8"/>',
         f'<g class="k-turn" style="--k-turn:{360 / dial_turn_speed(rate):.1f}s"><path class="k-g-tick" d="' + "".join(seg(c, c, 136, 142 if a % 45 == 0 else 139, a) for a in range(0, 360, 9))
         + f'"/><path class="k-g-arc is-hot" style="stroke-width:3" d="{arc(c, c, 139, 250, 292)}"/></g>',
         f'<path class="k-g-fine" d="{arc(c, c, R, a0, cut0)}{arc(c, c, R, cut1, a1)}"/>',
         '<path class="k-g-tick" d="' + "".join(seg(c, c, R, R + (9 if e % 10 == 0 else 4), dial_angle(2.0 ** e))
                                                for e in range(DIAL_LO, DIAL_HI + 1, 2))
         + seg(c, c, R, R + 9, a1) + slash(cut0) + slash(cut1) + '"/>']
    # (named at 1, 2^10, 2^20, 2^30 and 2^40, and past the cut, max; a name the mark or its ghost stands on gives way)
    for e in (0, 10, 20, 30, 40):
        if 2.0 ** e in (ask, ghost):
            continue
        x, y = polar(c, c, R + 20, dial_angle(2.0 ** e))
        o.append(T(x, y + 3.5, "1" if e == 0 else "2" + up(e), 10, 600, "--c-ink3", "middle"))
    # (max over the scale's last piece, clear of the mark of the speed asked at its end)
    x, y = polar(c, c, R + 22, a1 - 9)
    o.append(T(x, y + 3.5, "max", 10, 600, "--c-ink3", "middle"))
    ah = dial_angle(rate)
    af = dial_angle(rate_first)
    o.append(f'<path class="k-g-arc" style="stroke:var(--c-eng-tiles);stroke-width:7" d="{arc(c, c, R - 9, a0, ah)}"/>')
    o.append(f'<path style="fill:none;stroke:var(--c-bg);stroke-width:2" d="{seg(c, c, R - 13.5, R - 4.5, af)}"/>')
    o.append(f'<path data-lit="glow" style="fill:none;stroke:var(--c-glow);stroke-width:2" d="{seg(c, c, R - 24, R + 12, ah)}"/>')
    # the speed asked: its mark outside the scale, turned to point at its rung (held by the pointer, in the accent), and
    # its words under the scale's end; under the pointer over the scale, a ghost of the mark at the rung a press asks for
    def mark(v, style):
        a = dial_angle(v)
        x, y = polar(c, c, R + 12, a)
        return f'<path style="{style}" transform="rotate({a - a1:.2f} {x:.1f} {y:.1f})" d="M{x:.1f},{y:.1f}l11,-2l-5,10z"/>'
    if ghost is not None:
        o.append(f'<path data-item="probe.dial-hover" class="k-g-fine" style="stroke:var(--c-accent);stroke-opacity:.7" d="{arc(c, c, R, a0, cut0)}{arc(c, c, R, cut1, a1)}"/>')
        o.append(mark(ghost, "fill:none;stroke:var(--c-accent);stroke-width:1;stroke-linejoin:round"))
    o.append(mark(ask, "fill:var(--c-accent)" if held else "fill:var(--c-ink)"))
    xm, ym = polar(c, c, R + 12, a1)
    words = "asked: max" if ask == math.inf else "asked: 2" + up(round(math.log2(ask)))
    o.append(T(xm - 2, ym + 25, words, 10, 600, "--c-ink2", "middle"))
    # who held the state over the last minute: sixty marks, the newest at the far end
    held = {False: "", True: ""}
    for i in range(60):
        held[21 <= i <= 23] += arc(c, c, R - 29, a0 + (a1 - a0) * (i + .12) / 60, a0 + (a1 - a0) * (i + .88) / 60)
    o.append(f'<path style="fill:none;stroke:var(--c-eng-tiles);stroke-width:4;stroke-opacity:.8" d="{held[False]}"/>'
             f'<path style="fill:none;stroke:var(--c-eng-recursion);stroke-width:4" d="{held[True]}"/>')
    digits, e = sci(rate)
    # the readings stand 15 to 16 pixels apart, ink to ink (the figure's unit right under it), down to the circuit
    o += [T(c, c - 34, "CPU tiles", 15, 700, "--c-eng-tiles", "middle"),
          # the figure and its power of ten on one line at one size, a head's: at the size of a plate's one number
          # the line would be half as wide again as the inner ring
          T(c, c + 3, f"{digits} × 10{up(e)}", 30, 300, "--c-ink", "middle", ' class="tn"'),
          T(c, c + 14, "gens/s", 10, 600, "--c-ink3", "middle"),
          T(c, c + 45, f'{fps:.0f}<tspan dx="5" style="font-size:10px;fill:var(--c-ink3)">FPS</tspan>', 20, 600, "--c-ink", "middle", ' class="tn"')]
    return "".join(o)


# the circuit's engines, in `Session::engines`' order
ENGINES = ("host", "host-cells", "gpu-plain", "gpu-shared-tile", "gpu-memo")
# the light that runs through it (ui/src/compose/dial.rs, `circuit`): one leaves the source a second, a mark of the inner ring's; how fast it goes, and
# how long it is
EVERY, SPEED, LONG = 1.0, 60.0, 14.4


def corners(x0, y0, x1, y1, n=3.0):
    """The accent's corners round what a click works: four strokes `n` long at the corners of the box."""
    return (f"M{x0},{y0 + n}V{y0}H{x0 + n}M{x1 - n},{y0}H{x1}V{y0 + n}"
            f"M{x1},{y1 - n}V{y1}H{x1 - n}M{x0 + n},{y1}H{x0}V{y1 - n}")


def dial_circuit(members, holds=None, off=(), holder="host-cells", c=160, cy=251.5, hover=None, flow=True):
    """The dial's circuit, after a station's electrical page, under the figure and with no word in it. The disc is its board, as a page is its
    switches' (tools/wires.py), its holes three fifths of a page's: the race's bus runs under it above the engines and the hold's below, from a source at
    the left of each (the race's lambda; the pin), lit while it feeds. An engine's breaker to the race's bus is a blade in two holes over it (closed while
    a stride may go to it, lifted while it is left out), its switch to the hold's one under it (closed on the engine the run is held on); one the rule or
    the machine leaves out has no holes, and its wires are faint. The engines stand on the output's rail: from the one that holds the state it runs on in
    that engine's colour, up and in, and ends on the newest mark of the inner ring, the minute's record of who held it. A light leaves the source once a
    second and takes every way that carries, dash by dash: down each closed breaker, and out of the engine that holds the state into the ring, as that
    takes a mark. (svg, html): the drawing, and the light of what moves, which a stage's still masks cannot carry."""
    chrome, holo, ink3, bg = "var(--k-chrome)", "var(--c-holo)", "var(--c-ink3)", "var(--c-bg)"
    tok = dict(pictos.FAMILIES)
    fam = {n: f for n, f, _, _ in pictos.CORE}
    draw = {n: d for n, _, d, _ in pictos.CORE}
    draw["pin"] = icons.shapes("pin", icons.L)
    draw["race"] = icons.shapes("lambda", icons.L)

    def colour(n):
        return f"var({tok[fam[n]]})"

    def lit_of(n):
        return {"memo": "eng-recursion", "tiles": "eng-tiles", "gpu": "eng-gpu", "race": "holo"}[fam[n]]

    def pg(n, x, y, size, state, lit=None):
        """A pictogram at one pixel's stroke whatever its size; `lit`: each of its shapes lit, for the stage's light."""
        c_ = ink3 if state == "off" else colour(n)
        op = {"on": 1, "half": .45, "off": .35}[state]
        k, w = size / 24, 24 / size
        tf = f"translate({x - size / 2:.2f},{y - size / 2:.2f}) scale({k:.4f})"
        body = draw[n].replace("#fff", "currentColor")
        if not lit:
            return (f'<g transform="{tf}" style="color:{c_};opacity:{op}" fill="none" stroke="currentColor" stroke-width="{w:.2f}" '
                    f'stroke-linecap="round" stroke-linejoin="round">{body}</g>')
        def shape(m):   # a filled part is lit as a fill, a line as a line of one pixel
            tag, attrs = m.group(1), m.group(2)
            if 'fill="currentColor"' in attrs:
                attrs = attrs.replace('fill="currentColor"', "").replace('stroke="none"', "")
                return f'<{tag} data-lit="{lit}" transform="{tf}"{attrs} style="fill:{c_}"/>'
            return f'<{tag} data-lit="{lit}" transform="{tf}"{attrs} style="stroke:{c_};stroke-width:{w:.2f}"/>'
        body = re.sub(r"<(path|circle|rect|line)\b([^>]*?)/>", shape, body)
        return f'<g style="color:{c_};opacity:{op}" fill="none" stroke-linecap="round" stroke-linejoin="round">{body}</g>'

    def source(x, y, n, on, item):
        a = ' data-lit="holo"' if on else ""
        lamp = f' class="m-lamp" style="--e:{holo}"' if on else ""
        return (f'<g data-item="{item}"{lamp}><rect{a} x="{x - 8}" y="{y - 8}" width="16" height="16" style="fill:{bg};stroke:{holo if on else chrome};'
                f'stroke-width:1;stroke-opacity:{1 if on else .4}"/>' + pg(n, x, y, 11, "on" if on else "half", "holo" if on else None) + "</g>")

    def faint(col, k):
        return f"color-mix(in srgb,{col} {100 * k:.0f}%,transparent)"
    # (every wire on the middle of a pixel, every box on whole ones)
    board = wires.Board(.6)
    xs = [c - 23.5 + 18 * i for i in range(5)]
    sx, up, down = c - 45.5, cy - 23, cy + 23              # the sources' middle, the race's bus and the hold's
    near, far_ = 10, 18                                    # from an engine's middle to the holes at it, and to those at the bus
    here = [i for i, n in enumerate(ENGINES) if n not in off]
    hi = ENGINES.index(holder)
    o, light = [], {"glow": "", lit_of(holder): ""}

    def wire(path, begins, of, ink, lit=None):
        """The dashes of a wire, `of(d)` how strong each is `d` from its beginning, or none; `begins`: how far from the source that is, where light runs."""
        t = ""
        for x0, y0, x1, y1, d, at in wires.laid(path):
            k = of(d)
            line = f'd="M{wires.f(x0)},{wires.f(y0)}L{wires.f(x1)},{wires.f(y1)}"'
            t += f'<path {line} style="fill:none;stroke:{ink};stroke-width:1;stroke-opacity:{k:.2f}"/>'
            if lit and begins is not None and flow:
                a = f'{line} style="--at:{(begins + at) / SPEED:.3f}s;--k:{.25 + .75 * min(k / .75, 1):.2f}'
                t += f'<path class="m-charge" {a};stroke:color-mix(in srgb,{ink},#fff 50%)"/>'
                light[lit] += f'<path class="q" {a}"/>'
        return t
    # each source with its bus: live as far as the last engine it feeds, from there to the last there is without, and faint past that
    for y, name, on, feeds in ((up, "race", not holds, [i for i in here if ENGINES[i] in members and not holds]),
                               (down, "pin", bool(holds), [ENGINES.index(holds)] if holds else [])):
        left, reach, last = sx + 8.5, max((xs[i] for i in feeds), default=0), max(xs[i] for i in here)
        live = lambda d: .45 + .3 * max(1 - d / 14.4, 0)                                     # noqa: E731
        dead = lambda d: .2 + .14 * max(1 - d / 14.4, 0)                                     # noqa: E731
        o.append(source(sx, y, name, on, "probe.hold-switch"))
        for x0, y0, x1, y1, d, at in wires.laid([(left, y), (xs[-1], y)]):
            x = left + d
            here_live, faint_ = x < reach, x > last
            k = live(d) if here_live else .16 if faint_ else dead(d)
            ink = holo if here_live else ink3 if faint_ else chrome
            line = f'd="M{wires.f(x0)},{wires.f(y0)}L{wires.f(min(x1, reach) if here_live else x1)},{wires.f(y1)}"'
            o.append(f'<path {line} style="fill:none;stroke:{ink};stroke-width:1;stroke-opacity:{k:.2f}"/>')
            if here_live and flow:
                a = f'{line} style="--at:{at / SPEED:.3f}s;--k:{.25 + .75 * min(k / .75, 1):.2f}'
                o.append(f'<path class="m-charge" {a};stroke:color-mix(in srgb,{ink},#fff 50%)"/>')
                light["glow"] += f'<path class="q" {a}"/>'
    # the output's rail under the engines' plates: from the one that holds the state in its colour, up, and in at 45° (the ring's end stands at 43°)
    px, py = polar(c, c, 78, 135 + 270 * 59.5 / 60)
    x_up = xs[-1] + 18
    hc, hx = colour(holder), xs[hi]
    way = [(hx + 7.5, cy), (x_up - 4, cy), (x_up, cy - 4), (x_up, py + (x_up - px)), (px, py)]
    o.append('<g data-item="probe.circuit">' + wire([(xs[0] + 7.5, cy), (hx - 7.5, cy)] if hi else [], None, lambda d: .2, chrome)
             + wire(way, (hx + 7.5 - sx - 8.5) + (cy - up), lambda d: .8, hc, lit_of(holder)) + "</g>")
    for i, (n, x) in enumerate(zip(ENGINES, xs)):
        o.append(f'<rect x="{x - 7.5}" y="{cy - 7.5}" width="15" height="15" style="fill:{bg}"/>')
        if n in off:
            o.append(wire([(x, up), (x, cy - 7.5)], None, lambda d: .16, ink3) + wire([(x, down), (x, cy + 7.5)], None, lambda d: .16, ink3) + pg(n, x, cy, 15, "off"))
            continue
        member, pinned = n in members, n == holds
        fed = member and not holds
        far = x - sx - 8.5
        # the breaker to the race's bus, over the engine; under the pointer it and the engine's pictogram's corners are in the accent, its blade half down
        col = "var(--c-accent)" if n == hover else colour(n) if fed else faint(colour(n), .7 if member else .5)
        o.append('<g data-item="probe.race-among">' + wire([(x, up), (x, up + 2.7)], far, lambda d: .72 if fed else .3, holo if fed else chrome, "glow" if fed else None)
                 + board.breaker(x, cy - near, x, cy - far_, None if member else -20 if n == hover else -36, col) + "</g>")
        if n == hover:
            o.append(f'<path data-item="probe.dial-hover" d="{corners(x - 9.5, cy - 9.5, x + 9.5, cy + 9.5)}" style="fill:none;stroke:var(--c-accent);stroke-width:1"/>')
        if fed or pinned:
            o.append(f'<g class="m-lamp" style="--e:{colour(n)}">' + pg(n, x, cy, 15, "on", lit_of(n)) + "</g>")
        else:
            o.append(pg(n, x, cy, 15, "half"))
        # the switch to the hold's, under it
        o.append('<g data-item="probe.hold-switch">' + wire([(x, down), (x, down - 2.7)], far, lambda d: .72 if pinned else .3, holo if pinned else chrome, "glow" if pinned else None)
                 + board.breaker(x, cy + near, x, cy + far_, None if pinned else 36, holo if pinned else faint(chrome, .8)) + "</g>")
    # the light that runs along them: drawn here, and lit again by layers of their own (a stage's masks are still pictures)
    share = lambda v: f"{100 * v * LONG / SPEED / EVERY:.2f}%"  # noqa: E731
    css = (f"<style>.q{{fill:none;stroke:#fff;stroke-width:1;opacity:0;animation:q {EVERY}s linear infinite both;animation-delay:var(--at)}}"
           f"@keyframes q{{0%,{share(1)},100%{{opacity:0}}{share(.25)},{share(.75)}{{opacity:calc(.5*var(--k))}}{share(.5)}{{opacity:var(--k)}}}}</style>")

    def layer(lit, inner):
        svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 320" fill="none">{css}{inner}</svg>'
        return f"""<i class="k-light is-moving" style="--lit:var(--k-lit-{lit});--k-m:url('data:image/svg+xml,{urllib.parse.quote(svg, safe=" =/:,.-")}')"></i>"""
    return "".join(o), "".join(layer(k, v) for k, v in light.items() if v)


def dial_stage(rate, rate_first, fps):
    """The dial on its stage, with the circuit as drawn: the engines race, on the CPU alone (the GPU's three left out
    by the machine), and plain cells hold the state."""
    svg, lights = dial_circuit(("host", "host-cells"), off=("gpu-plain", "gpu-shared-tile", "gpu-memo"))
    return stage(320, 320, dial(rate, rate_first, fps) + svg)[:-6] + lights + "</div>"


def frames(w, h, fps, gap99, gapmax):
    """A bar a frame, the newest lit. The bench kept the rate, the 99th percentile and the worst frame; the bars
    between them are drawn."""
    x0, y1, per_ms = 34, h - 4, (h - 14) / 4.0
    o = [f'<path class="k-c-grid" d="M{x0},{y1 - 2 * per_ms:.1f}H{w}M{x0},{y1 - 4 * per_ms:.1f}H{w}"/>',
         T(x0 - 6, y1 - 2 * per_ms + 3.5, "2 ms", 10, 600, "--c-ink3", "end"), T(x0 - 6, y1 - 4 * per_ms + 3.5, "4 ms", 10, 600, "--c-ink3", "end")]
    n = int((w - x0) // 2.5)
    seed = 20480
    for i in range(n):
        seed = (seed * 1103515245 + 12345) & 0x7FFFFFFF
        u = seed / 0x7FFFFFFF
        ms = 1000.0 / fps - 0.16 + 0.34 * u * u
        if i in (17, 58):
            ms = gap99
        if i == n - 4:
            ms = gapmax
        now = i == n - 1
        o.append(f'<rect class="k-c-bar{" is-now" if now else ""}"{kit.LIT_GLOW if now else ""} x="{x0 + i * 2.5:.1f}" y="{y1 - ms * per_ms:.1f}" width="1.6" height="{ms * per_ms:.1f}"/>')
    return "".join(o)


def circuit(net, val, ones, word, nxt, pal, w, h, row_x):
    """The rule's network in full, lit by the 32 cells of the word: at the left a row a bit-plane of the cell and
    of each neighbour, at the right the five planes of the next generation; above them the word and what it becomes."""
    o = []
    top, bottom, q = 78, h - 16, 4.5
    names = list(net.inputs)
    groups = []
    for n_ in names:
        g_ = re.match(r"[a-z]+", n_)[0]
        if g_ not in groups:
            groups.append(g_)
    assert groups == list("cnesw") and len(names) == 25
    gi = {n_: groups.index(re.match(r"[a-z]+", n_)[0]) for n_ in names}
    hgt = bottom - top
    in_y = {n_: top + hgt * (i + 0.5 + 0.6 * gi[n_]) / (len(names) + 0.6 * (len(groups) - 1)) for i, n_ in enumerate(names)}
    outs = [net.outputs[f"o{k}"] for k in range(5)]
    assert len(set(outs)) == 5 and all(s in net.gates for s in outs)
    out_y = {s: top + hgt * (0.5 + 0.13 * (k - 2)) for k, s in enumerate(outs)}
    mat_w = 32 * q
    mx, ox = 66, w - 22 - mat_w
    gx0, gx1 = mx + mat_w + 16, ox - 16
    L = layered({g: list(a) for g, (_, a) in net.gates.items()}, gx0, gx1, top, bottom, in_y=in_y, out_y=out_y)

    def level(sig):
        return 0 if ones[sig] == 0 else 1 + min(3, (ones[sig] - 1) // 8)
    wires = {}
    for sig, (xa, ya), (xb, yb) in L.wires:
        m = (xb - xa) * 0.5
        wires[level(sig)] = wires.get(level(sig), "") + f"M{xa:.1f},{ya:.1f}C{xa + m:.1f},{ya:.1f} {xb - m:.1f},{yb:.1f} {xb:.1f},{yb:.1f}"
    # (three quarters of the kit's thickness, at under half strength, none lit: some thousand of them at once are a bright patch
    # of the screen; as the program draws them, `draw_net` of ui/src/compose/vis/rule.rs)
    o.append(f'<path class="k-c-link" style="stroke-width:.45" d="{wires.get(0, "")}"/>')
    for k, strength in ((1, .15), (2, .24), (3, .34), (4, .42)):
        o.append(f'<path class="k-c-link is-on" style="stroke-opacity:{strength};stroke-width:.675" d="{wires.get(k, "")}"/>')

    def gate(op, x, y, k, big=1.0):
        cls = "k-c-node" + (" is-on" if k else "")
        st = f' style="fill-opacity:{(.45, .65, .85, 1)[k - 1]}"' if k else ""
        if op == "AND":
            return f'<circle class="{cls}"{st} cx="{x:.1f}" cy="{y:.1f}" r="{2.5 * big:.1f}"/>'
        if op == "NOT":
            return f'<circle class="{cls}"{st} cx="{x:.1f}" cy="{y:.1f}" r="{1.5 * big:.1f}"/>'
        if op == "OR":
            return f'<rect class="{cls}"{st} x="{x - 2.2 * big:.1f}" y="{y - 2.2 * big:.1f}" width="{4.4 * big:.1f}" height="{4.4 * big:.1f}"/>'
        r = 3.2 * big
        return f'<path class="{cls}"{st} d="M{x:.1f},{y - r:.1f}l{r:.1f},{r:.1f}l{-r:.1f},{r:.1f}l{-r:.1f},{-r:.1f}z"/>'
    for node, (gx, gy) in L.pos.items():
        if node in net.gates:
            o.append(gate(net.gates[node][0], gx, gy, level(node)))

    def matrix(x, rows):
        on = off = ""
        for sig, y in rows:
            for i in range(32):
                sq = f"M{x + i * q:.1f},{y - 2.5:.1f}h{q - 1}v5h{1 - q}z"
                if val[sig] >> i & 1:
                    on += sq
                else:
                    off += sq
        return f'<path style="fill:var(--k-chrome);fill-opacity:.4" d="{off}"/><path style="fill:var(--c-ink)" d="{on}"/>'
    o.append(matrix(mx, [(n_, in_y[n_]) for n_ in names]))
    for g_, lab in zip(groups, ("cell", "N", "E", "S", "W")):
        ys = [in_y[f"{g_}{k}"] for k in range(5)]
        o.append(f'<path class="k-g-tick" d="M{mx - 6},{ys[0] - 2.5:.1f}h-3V{ys[-1] + 2.5:.1f}h3"/>' + T(mx - 14, (ys[0] + ys[-1]) / 2 + 3.5, lab, 10, 600, "--c-ink2", "end"))
    out_rows = [(s, L.pins[s][1] if s in L.pins else out_y[s]) for s in outs]
    o.append(matrix(ox, out_rows))
    o.append(T(ox, min(y for _, y in out_rows) - 12, "the cell, next: a row a bit-plane", 10, 600, "--c-ink2"))
    # the word, enlarged, and the word it becomes
    rq = 9
    for j, (lab, row) in enumerate((("now", word), ("next", nxt))):
        y = 16 + 14 * j
        o.append(T(row_x - 10, y + 7.5, lab, 10, 600, "--c-ink2", "end"))
        for i, c in enumerate(row):
            col = pal[c]
            o.append(f'<rect x="{row_x + i * rq}" y="{y}" width="{rq - 1}" height="{rq - 1}" style="fill:#{col[0]:02x}{col[1]:02x}{col[2]:02x};stroke:var(--k-chrome);stroke-width:.5"/>')
    lx = 530
    assert lx + 52 * 3 + 40 < row_x - 40, "the gates' names end before the word's rows begin"
    for op in ("AND", "OR", "XOR", "NOT"):
        o.append(gate(op, lx, 30, 4, 1.4) + T(lx + 10, 34.5, op.lower(), 12, 600, "--c-ink2"))
        lx += 52
    where = dict(graph=(gx0 - 6, top - 6, gx1 + 6, bottom + 6), planes=(mx - 52, top - 6, mx + mat_w + 4, bottom + 6),
                 rows=(row_x - 40, 12, row_x + 32 * rq + 4, 42), wires=len(L.wires), crossings=L.crossings)
    return "".join(o), where


# ---- the window ------------------------------------------------------------------------------------------

def main():
    D = json.load(open(os.path.join(DATA, "figparts.json"), encoding="utf-8"))
    S = D["tiles"]["squares"]
    snap = S["snaps"][0]
    gen = snap["g"]
    fx, fy, fw, fh = S["frame"]
    pal = [tuple(c) for c in S["palette"]]
    cells = open(os.path.join(DATA, snap["cells"]), "rb").read()
    before = open(os.path.join(DATA, snap["before"]), "rb").read()
    assert len(cells) == fw * fh == len(before) and S["name"] == "squares.rle" and S["rule"] == "Hutton32"
    bx, by, bw, bh = snap["bbox"]
    assert (bx, by) == (0, 0) and pal[0] == (0, 0, 0)

    def cell(x, y, grid=cells):
        return grid[(y - fy) * fw + (x - fx)]

    def rgb(state):
        c = pal[state]
        return f"#{c[0]:02x}{c[1]:02x}{c[2]:02x}"

    # the network, checked: two steps from generation g - 2 give generation g on every cell of the frame
    net = Net(os.path.join(ROOT, "ghl", "src", "rule", "generated", "hutton32.netlist"))
    full = (1 << (fw * fh)) - 1
    step = planes_of(before)
    for _ in range(2):
        v = net.evaluate(neighbour_words(step, fw, full), full)
        step = [v[net.outputs[f"o{k}"]] for k in range(5)]
    now = planes_of(cells)
    assert step == now, "two steps of the network from generation g - 2 give the cells of generation g"
    words_all = neighbour_words(now, fw, full)

    # the tiles: those the engine stepped, with their strips, and those that hold live cells
    stepped = {(t[0], t[1]): (t[2], t[3]) for t in snap["tiles"]}
    held = set()
    for ty in range(fh // TILE):
        for tx in range(fw // TILE):
            if any(cells[(ty * TILE + r) * fw + tx * TILE:(ty * TILE + r) * fw + (tx + 1) * TILE].strip(b"\x00") for r in range(TILE)):
                held.add((tx, ty))
    # (the engine holds a few tiles more than have live cells: `held` here is the ones that can be seen)
    assert len(held) <= snap["held"] and len(stepped) == snap["stepped"], (len(held), snap["held"])
    assert sum(bin(m).count("1") for m, _ in stepped.values()) == snap["strips"]
    assert sum(bin(c).count("1") for _, c in stepped.values()) == snap["changed"]
    held |= set(stepped)
    # every tile at work: its live cells, the strips of it stepped, whether it was stepped at all; and the tiles the
    # engine holds that have no live cell and were not stepped
    at_work = {}
    for (tx, ty) in held:
        pop = sum(TILE - cells[(ty * TILE + r) * fw + tx * TILE:(ty * TILE + r) * fw + (tx + 1) * TILE].count(0) for r in range(TILE))
        at_work[(tx, ty)] = (pop, bin(stepped.get((tx, ty), (0, 0))[0]).count("1"), (tx, ty) in stepped)
    empty = snap["held"] - len(at_work)
    assert empty >= 0 and sum(t[0] for t in at_work.values()) == snap["population"]

    # the word under the cursor: of the words of 32 cells in the lower array, the first with the most states
    best = None
    for y in range(236, 332):
        for x0 in range(224, 608, 32):
            n = len({cell(x0 + i, y) for i in range(32)})
            if best is None or n > best[0]:
                best = (n, x0, y)
    _, wx0, wy = best
    word = [cell(wx0 + i, wy) for i in range(32)]
    cx = wx0 + next((i for i, c in enumerate(word) if c >= 17), 16)
    cy = wy
    i0 = (wy - fy) * fw + (wx0 - fx)
    m32 = (1 << 32) - 1
    val = net.evaluate({k: (p >> i0) & m32 for k, p in words_all.items()}, m32)
    nxt = [sum(((val[net.outputs[f"o{k}"]] >> i) & 1) << k for k in range(5)) for i in range(32)]
    ones = {n: bin(v).count("1") for n, v in val.items()}

    # the session's own numbers, and the benchmark's
    ub = next(r for r in tsv(os.path.join(ROOT, "research", "logs", "2026-12-02", "uibench-cpu.tsv")) if r["pattern"] == "squares.rle")
    assert ub["engine_max"] == "Some(HostCells)" and int(ub["cells"]) == bw * bh
    rate, rate_first, fps = float(ub["rate_after_rewind"]), float(ub["rate_max"]), float(ub["fps_500"])
    gap99, gapmax = float(ub["gap_500_p99_ms"]), float(ub["gap_500_max_ms"])
    races = (int(ub["races_held"]), int(ub["races_changed"]), int(ub["races_not_held"]))
    series = struct.unpack(f"<{S['gens'] * 4}I", open(os.path.join(DATA, S["series"]), "rb").read())
    assert series[2::4][gen - 1] == snap["strips"]

    def px(x):
        return UX + PX * x

    def py(y):
        return UY + PX * y

    # ======== the universe: nothing here glows; the cells are their own colours in their own pixels ========
    uni = []
    sk = 99
    dust = ""
    for layer in ("d1", "d2"):
        dots = ""
        for i in range(90):
            sk = (sk * 1103515245 + 12345) & 0x7FFFFFFF
            dxx = sk % W
            sk = (sk * 1103515245 + 12345) & 0x7FFFFFFF
            dots += f'<circle cx="{dxx}" cy="{sk % H}" r="{0.7 + (sk >> 9) % 3 * 0.35:.1f}"/>'
        dust += f'<g class="{layer}">{dots}</g>'
    uni.append(f'<svg class="lay dust" viewBox="0 0 {W} {H}">{dust}</svg>')
    rows = [bytes(cell(x, y) for x in range(bw)) for y in range(bh)]
    uni.append(f'<img class="cells" alt="" src="{uri(png_indexed(rows, pal))}" style="left:{UX}px;top:{UY}px;width:{bw * PX}px;height:{bh * PX}px">')

    # the overlay of the CPU's tiles: held, stepped, the strips stepped and the strips that changed
    d_held = d_step = d_strip = d_chg = ""
    s = TILE * PX
    for (tx, ty) in sorted(held):
        x, y = px((tx - 1) * TILE), py((ty - 1) * TILE)
        if (tx, ty) not in stepped:
            d_held += f"M{x + .5},{y + .5}h{s - 1}v{s - 1}h{1 - s}z"
            continue
        d_step += f"M{x + .5},{y + .5}h{s - 1}v{s - 1}h{1 - s}z"
        ms, mc = stepped[(tx, ty)]
        for i in range(TILE // STRIP):
            yy, hh = y + i * STRIP * PX, STRIP * PX
            if ms >> i & 1:
                d_strip += f"M{x + 1},{yy + 1}h{s - 2}v{hh - 2}h{2 - s}z"
            if mc >> i & 1:
                d_chg += f"M{x + 1},{yy + 1}h4v{hh - 2}h-4z"
    over = (f'<path class="o-line" style="stroke-opacity:.22" d="{d_held}"/><path class="o-fill" style="fill-opacity:.085" d="{d_strip}"/>'
            f'<path class="o-line" style="stroke-opacity:.55" d="{d_step}"/><path class="o-fill" d="{d_chg}"/>')

    # what changed in the last two generations changed in this frame, and glows as in the frame of a change: in a rule
    # of more than two states, as this one is, each cell in its state's own colour, GLOW times as bright as that colour
    # at paper white, where the display has the light; a cell that died has the ground's colour and nothing to glow in.
    # Cells that changed in the frames before, falling back, are not in the data and not drawn. Without the light the
    # cells are drawn as they are.
    assert len(pal) > 2, "a rule of two states glows white"
    by_state, chg, changed, per_tile = {}, [], 0, {}
    for y in range(bh):
        x = 0
        while x < bw:
            if cell(x, y) == cell(x, y, before):
                x += 1
                continue
            n = 1
            while x + n < bw and cell(x + n, y) != cell(x + n, y, before):
                n += 1
            for i in range(n):
                s_ = cell(x + i, y)
                if s_:
                    by_state[s_] = by_state.get(s_, "") + f"M{x + i},{y}h1v1h-1z"
            changed += n
            chg += [(x + i, y) for i in range(n) if cell(x + i, y)]
            per_tile[(x // TILE, y // TILE)] = per_tile.get((x // TILE, y // TILE), 0) + n
            x += n
    uni.append(f'<svg class="lay" viewBox="0 0 {W} {H}">{over}</svg>')
    glow = glow_lights(pal, by_state)
    if SWATCH:
        kit.make_lights(SWATCH, MOCK_LIGHT, glow)
    if kit.stale_lights(MOCK_LIGHT, glow):
        raise SystemExit("ui/mock/light is not of the changed cells' colours and glow. Make it again:\n"
                         "  python ui/tools/mock_main.py swatches PATH/TO/ui-spec-artifact/scripts/hdr_swatch.py")
    for s_, d in sorted(by_state.items()):
        m = urllib.parse.quote(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {bw} {bh}"><path fill="#fff" d="{d}"/></svg>', safe=" =/:,.-")
        uni.append(f"""<i class="k-light glow" style="left:{UX}px;top:{UY}px;width:{bw * PX}px;height:{bh * PX}px;--lit:url(mock/light/s{s_}.jpg);--k-m:url('data:image/svg+xml,{m}')"></i>""")
    for (x, y) in chg[::max(1, len(chg) // 130)]:
        sk = (sk * 1103515245 + 12345) & 0x7FFFFFFF
        uni.append(f'<i class="k-spark sp" style="left:{px(x)}px;top:{py(y)}px;animation-delay:-{(sk % 2400) / 1000:.2f}s"></i>')

    # ======== the instruments: one group that glows =========================================================
    fxl = []
    tcx, tcy = cx // TILE, cy // TILE
    rx, ry = px(cx) + PX / 2, py(cy) + PX / 2
    b0, b1 = px(wx0) - 4, px(wx0 + 32) + 4
    t0x, t0y, ts = px(tcx * TILE), py(tcy * TILE), TILE * PX
    ex, es = W - TILE * TZ, TILE * TZ                       # the enlarged tile, on the right edge
    ey = t0y + ts - es
    cpx, cpy, cpw, cph = 988, 1128, 1204, 300              # the circuit's plate, 16 short of the strips'
    row_x = (b0 + b1) // 2 - 144 - cpx                      # its word lies under the word in the universe

    # ---- over the universe: the rulers, the reticle, the lines that join a thing to its enlargement ------
    g = [f'<path class="k-g-tick" d="M0,{RY + .5}H{W}M.5,{RY}V{H}"/>']
    minor = major = ""
    for c in range(-(UX // PX) // 16 * 16, (W - UX) // PX + 1, 16):
        x = px(c) + .5
        if c % 64:
            minor += f"M{x},{RY}v4"
        else:
            major += f"M{x},{RY}v12"
            g.append(T(x + 4, RY + 11, str(c).replace("-", "−"), 9, 600))
    for c in range(-((UY - RY) // PX) // 16 * 16, (H - UY) // PX + 1, 16):
        y = py(c) + .5
        if c % 64:
            minor += f"M0,{y}h4"
        else:
            major += f"M0,{y}h12"
            g.append(T(0, 0, str(c).replace("-", "−"), 9, 600, more=f' transform="translate(10,{y - 4}) rotate(-90)"'))
    g.append(f'<path class="k-g-fine" d="{minor}"/><path class="k-g-tick" d="{major}"/>')
    g.append(f'<path data-lit="focus" style="fill:none;stroke:var(--c-accent);stroke-width:2" d="M{rx},{RY}v13M0,{ry}h13"/>')
    g.append(f'<rect class="k-lead" data-lit="hot" x="{t0x + .5}" y="{t0y + .5}" width="{ts - 1}" height="{ts - 1}"/>')
    g.append(f'<path class="k-lead is-dash" data-lit="hot" d="M{t0x + ts},{t0y}L{ex},{ey}M{t0x + ts},{t0y + ts}L{ex},{ey + es}"/>')
    g.append(f'<path class="k-lead is-dash" data-lit="hot" d="M{b0 + .5},{ry + 5.5}L{cpx + row_x},{cpy + 15}M{b1 - .5},{ry + 5.5}L{cpx + row_x + 32 * 9 - 1},{cpy + 15}"/>')
    g.append(f'<g class="k-turn"><circle cx="{rx}" cy="{ry}" r="24" style="fill:none;stroke:var(--c-accent);stroke-dasharray:2 6"/></g>'
             f'<g class="k-turn is-back" style="--k-turn:40s"><path class="k-lead" style="stroke-width:2" d="{arc(rx, ry, 38, 20, 80)}{arc(rx, ry, 38, 200, 250)}"/>'
             f'<circle cx="{rx}" cy="{ry}" r="46" style="fill:none;stroke:var(--k-chrome2);stroke-opacity:.9;stroke-dasharray:1 9"/></g>'
             f'<rect data-lit="focus" x="{b0 + .5}" y="{ry - 5.5}" width="{b1 - b0 - 1}" height="11" style="fill:none;stroke:var(--c-accent)"/>'
             f'<rect data-lit="focus" x="{rx - 3.5}" y="{ry - 3.5}" width="7" height="7" style="fill:none;stroke:var(--c-accent);stroke-width:1.5"/>')
    fxl.append(stage(W, H, "".join(g), ";position:absolute;left:0;top:0;pointer-events:none"))

    # ---- the top strip: the program, the menus, the tools, the way to every command, the file, Windows' buttons ----
    key_of = {k["action"]: k for k in icons.keys()}
    groups = list(dict.fromkeys(re.sub(r" \(.*\)$", "", k["group"]) for k in key_of.values()))
    assert sorted(groups) == sorted(MENUS), ("the menus are the groups of the key table", groups)
    icon_names = {n for _, n, _, _, _ in icons.rows()}

    def tool(act, state_="", icon=None):
        assert act in key_of and (icon is None or icon in icon_names), act
        return f'<span class="k-tool{" " + state_ if state_ else ""}" data-act="{act}">{ic(icon or icons.of_action(act))}</span>'
    tools = '<i class="k-sep"></i>'.join("".join(tool(*t) for t in kind) for kind in TOOLS)
    flat = [(t[0], k) for k, kind in enumerate(TOOLS) for t in kind]
    bar_w = len(flat) * 32 + (len(flat) - 1) * 4 + (len(TOOLS) - 1) * 19     # a tool 32, 4 apart; a hairline with its room 19
    # Windows' buttons, 46 wide each, as the kit's own window head has them
    btn = f'<path d="M18,{RY // 2 + .5}h10M64.5,{RY // 2 - 4.5}h10v10h-10zM110.5,{RY // 2 - 4.5}l10,10M120.5,{RY // 2 - 4.5}l-10,10"/>'
    fxl.append(at(0, 0, W, RY, cls="top k-plate k-float", inner=(
        '<span class="k-label brand">GHL</span>'
        '<span class="menuw" data-item="frame.menu"><span class="cl">14</span><span class="k-menu">' + "".join(f"<span>{m}</span>" for m in MENUS) + "</span></span>"
        f'<span class="barw" data-item="frame.toolbar" style="width:{bar_w}px"><span class="cl">15</span><span class="k-tools">{tools}</span></span>'
        f'<span class="right"><span class="k-input pal" data-act="keys.palette">{ic("search")}{named("keys.palette")}</span>'
        '<span class="k-file">squares.rle</span></span>'
        f'<svg class="winbtn" viewBox="0 0 138 {RY}" width="138" height="{RY}">{btn}</svg>')))
    # the corners of the screen; the lower left one is the console's, which has no plate to stand on a mark
    for cls, x, y in (("tr", W - 12, RY + 2), ("br", W - 12, H - 12)):
        fxl.append(f'<i class="k-corner {cls}" style="left:{x}px;top:{y}px"></i>')
    # the pointer rests on a tool, and the tip says what the tool does, its key, and where its switch stands
    ti = next(i for i, (a, _) in enumerate(flat) if a == TIP)
    tool_x = (W - bar_w) // 2 + ti * 36 + flat[ti][1] * 19
    digits, e10 = sci(rate)
    fxl.append(at(tool_x + 8, RY, item="keys.tip", cls="tipw", box=(330, 56), inner=(
        f'<div class="k-tip"><b>{named(TIP)}</b><span>on · 2<sup>20</sup> generations a second asked, {digits} × 10<sup>{e10}</sup> had</span></div>')))
    fxl.append(f'<svg class="ptr" viewBox="0 0 16 22" style="left:{tool_x + 18}px;top:22px"><path d="M1.5,1.5v15.5l4,-3.6l2.8,6.6l2.6,-1.1l-2.8,-6.5h5.4z"/></svg>')

    # ---- top left: the generation, the pattern, the dial ---------------------------------------------------
    # (and under the state line what runs in the background: the recursion racing the CPU's tiles, as it did 8 times)
    fxl.append(at(24, 68, item="frame.status", n=4, box=(330, 169), inner=(
        f'<div class="k-readout k-large"><b>{gen:,}</b><span>generation</span><small>full speed · 2nd run, after a rewind</small>'
        f'<small class="k-work" data-item="frame.background"><i class="k-spin"></i> racing host recursion · 3 s</small></div>' + ctl("corner-b"))))
    fxl.append(at(28, 245, 300, box=(300, 54), cls="about", inner=(
        f'<span class="k-file">squares.rle</span><span class="k-body">{bw} × {bh} cells · Hutton32, 32 states</span>'
        f'<span class="k-cap k-dim">population {snap["population"]:,} · {PX} pixels a cell</span>')))
    fxl.append(at(420, 58, 320, 320, item="run.speed", n=5, inner=dial_stage(rate, rate_first, fps) + ctl("corner")))

    # ---- left: the drawer of patterns with its grip, the tiles at work on its lower edge, the console of lamps ----
    plate = '<div class="k-plate k-float k-s2 k-cut-tl k-cut-br k-bar-r k-panel fill">'
    tree, counts = library()
    # the drawer is as tall as the left column leaves it: under it the tiles at work and the console. A library longer
    # than that scrolls, as the program's drawer does, so that the open pattern is in view, with the thumb on its edge.
    all_lamps, areas = pictos.lamps()
    hive, hive_w, hive_h = pictos.hive(LIT | pictos.PANELS_OPEN, disabled=pictos.NO_NETWORK_OFF)
    ch = 10 + 30 + 12 + hive_h + 12
    wh = 98 + WORK_H
    fixed = 14 + 30 + 8 + 23 + 8 + 14
    fit = (H - 12 - ch - GAP - wh - TY - fixed) // 24
    chosen = next(i for i, r in enumerate(tree) if r[0] == "file" and r[4])
    first = 0 if len(tree) <= fit else min(max(0, chosen - fit + 3), len(tree) - fit)
    in_view = tree[first:first + fit]
    assert in_view[chosen - first][4], "the open pattern is in view"
    drawer = []
    for kind, depth, name, detail, on in tree:
        if kind == "dir":
            drawer.append(f'<div style="--d:{depth}">{ic("chevron-down" if on else "chevron-right")}{ic("folder")}'
                          f'<span>{html.escape(name)}</span><small>{detail:,}</small></div>')
        else:
            drawer.append(f'<div style="--d:{depth}"' + (' class="is-on"' if on else "") + f'><i></i>{ic("file")}'
                          f'<span class="k-file">{html.escape(name)}</span><small>{html.escape(detail)}</small></div>')
    tree_rows = "".join(controls.tree(drawer)[first:first + fit])
    if len(in_view) < len(tree):
        tree_rows += f'<i class="k-scroll" style="top:{100 * first / len(tree):.1f}%;height:{100 * len(in_view) / len(tree):.1f}%"></i>'
    dy, dh = TY, fixed + 24 * len(in_view)
    wy = dy + dh                                        # the tiles at work, on the drawer's lower edge: snapped
    fxl.append(at(0, dy, 288, dh, item="file.library", n=16, cls="cl-r", inner=(
        '<div class="k-plate k-float k-s2 k-cut-tl k-cut-br k-bar-r fill drawer">' + head("library", "Patterns")
        + f'<div class="k-input filter">{ic("list-filter")}<span data-hint="type to narrow"></span></div>'
        f'<div class="k-tree" style="position:relative">{tree_rows}</div></div>')))
    fxl.append(at(288, dy + 46, 14, 56, inner=f'<span class="k-grip" data-act="frame.left">{ic("panel-left")}</span>'))
    fxl.append(at(0, wy, 288, wh, item="viseng.work", n=7, cls="cl-r", inner=(
        plate + head("chart-scatter", "Tiles")
        + f'<div class="k-cap" style="margin-top:8px">live cells across · strips stepped up, of {TILE // STRIP}</div>'
        f'<div class="k-cap k-warm">the ring: tile {tcx}, {tcy}, under the cursor</div>'
        + stage(252, WORK_H, work(252, WORK_H, list(at_work.values()), at_work[(tcx + 1, tcy + 1)], empty)) + "</div>")))
    # the chain on their seam, lit: the two are linked, and move as one. It lies on the middle of the stretch they share.
    # The callout stands 30 to the chain's right, so that it does not cover it.
    fxl.append(at(288 // 2 + 30, wy, 1, 1, item="frame.panel-link", n=19, keep=False, inner=(
        f'<i class="k-link is-on" data-act="panel.link" style="left:-30px;top:0">{ic(icons.of_action("panel.link"))}</i>')))
    assert wy + wh + GAP <= H - 12 - ch, "the console has its room under the tiles at work"
    # the console has no plate and a lamp no ground: nothing lies behind them but the window's own ground. It is as wide
    # as its honeycomb, with the room the head's buttons and the hive's own margin leave it
    console = at(0, H - 12 - ch, hive_w + 16, ch, item="vis.lamps", n=17, cls="cl-r", inner=(
        '<div class="fill lamps">' + head("layers", "Overlays") + hive + "</div>"))
    # The keys panel: in the window only while Alt is held down, and then in its middle, over everything. It is the
    # keyboard of the specification's Keys, on its first layer: every key that means something where the focus is, the
    # viewport here, with the action's icon and name on it. It lies over cells, as it may: it is gone when Alt is let go.
    kw, kh = keyboard.size(KU)
    kpw, kph = kw + 2 * 26, kh + 112
    fxl.append(at((W - kpw) // 2, (H - kph) // 2, kpw, kph, item="keys.help", n=11, cls="alt-only cl-r keysw", keep=False, inner=(
        '<div class="k-plate k-s2 k-cut-tl k-cut-br k-bar-r k-panel keysp">'
        f'<div class="hd"><div class="k-head">{ic("keyboard")}Keys</div><span class="k-cap keys-w">for where the focus is: the viewport</span></div>'
        + keyboard.panel(KU)
        + '<div class="keys-f"><span class="k-cap">a warm bar: a key that opens a group, whose second keys then take the board’s place · with Shift or Ctrl held too, their keys</span>'
        f'<span class="k-btn is-quiet" data-act="keys.palette">{ic("search")}Every action by its name<i class="k-key">Ctrl+K</i></span></div></div>')))

    # ---- right: every frame's time, the boards, who holds the state, the probe's readings, the tile under the cursor
    fxl.append(at(W - 256, 68, 256, 190, item="probe.frames", n=8, inner=(
        plate + head("activity", "Frames", n=18)
        + f'<div class="k-cap" style="margin-top:8px">99 % within {gap99:.2f} ms · worst {gapmax:.2f} ms</div>'
        + stage(220, 104, frames(220, 104, fps, gap99, gapmax)) + "</div>")))
    # Under the cursor stands on the tile's head, snapped to it; the boards and the engines share the room above it evenly.
    uy = ey - 28 - 210
    BH, EH = 134, 114
    gap = (uy - 258 - BH - EH) // 3
    assert gap >= GAP, ("the right column has no room", gap)
    by_, ey_ = 258 + gap, 258 + 2 * gap + BH
    BW, EW, UW = 168, 243, 219
    fxl.append(at(0, by_, item="vis.boards", n=12, cls="cl-out", box=(BW, BH), right=0, inner=(
        head("layout-dashboard", "Boards", tag=True) + '<div class="boards">' + "".join(
            f'<span class="k-tile k-small{" is-on" if i == 2 else " is-off" if i >= 6 else ""}">{i + 1}</span>' for i in range(9)) + "</div>")))
    eng = (("--c-eng-tiles", "CPU tiles", "holds the state"),
           ("--c-eng-recursion", "Recursion", f"raced {races[0]}×, took the state {'once' if races[1] == 1 else str(races[1]) + '×'}"),
           ("--c-eng-gpu", "GPU", "off: the CPU alone"))
    fxl.append(at(0, ey_, item="viseng.holder", box=(EW, EH), right=0, inner=(
        head("cpu", "Engines", tag=True) + '<div class="k-rows engs">' + "".join(
            f'<div class="k-row k-eng" style="--e:var({e})"><b>{name}</b><span>{what}</span></div>' for e, name, what in eng) + "</div>")))
    ms_, mc_ = stepped.get((tcx + 1, tcy + 1), (0, 0))
    state = cell(cx, cy)
    under = at(0, 26, item="probe.cell", cls="probe fullw", box=(UW, 64), keep=False, inner=(
        f'<div class="k-readout k-small"><b>{cx}, {cy}</b><span>cursor</span></div>'
        f'<div class="k-readout k-small"><b><span class="k-state"><i style="--st:{rgb(state)}"></i>{state}</span></b><span>state</span></div>'))
    under += at(0, 100, item="probe.tile", cls="fullw", box=(UW, 110), keep=False, inner=(
        f'<div class="k-readout k-small"><b>{tcx}, {tcy}</b><span>tile</span>'
        f'<small>{bin(ms_).count("1")} of {TILE // STRIP} strips stepped · {bin(mc_).count("1")} changed</small></div>'))
    # the head and the readings are one panel: the pointer over any of them brings the head's buttons
    fxl.append(at(0, uy, None, 210, more=' data-pair="probe"', box=(UW, 210), right=0, inner=head("crosshair-2-dot", "Under the cursor", tag=True) + under))
    # the two are snapped and not linked: their chain is there only while the pointer is over one of them
    fxl.append(f'<i class="k-link" data-pair="probe" data-act="panel.link" style="left:{(W - UW + ex + es) // 2}px;top:{ey - 28}px">{ic(icons.of_action("panel.link"))}</i>')
    KEEP.append((ex - 18, ey - 36, ex + es + 8, ey + 8))     # the tile's head, over its box
    trow = [bytes(cell(tcx * TILE + x, tcy * TILE + y) for x in range(TILE)) for y in range(TILE)]
    d_s = d_c = d_l = ""
    for i in range(TILE // STRIP):
        yy = i * STRIP * TZ
        d_l += f"M10,{yy + .5}h{es}"
        if ms_ >> i & 1:
            d_s += f"M0,{yy + 1}h4v{STRIP * TZ - 2}h-4z"
        if mc_ >> i & 1:
            d_c += f"M5,{yy + 1}h3v{STRIP * TZ - 2}h-3z"
    wyy, wxx = (cy - tcy * TILE) * TZ, 10 + (wx0 - tcx * TILE) * TZ
    tile_svg = (f'<path class="o-line" style="stroke-opacity:.2" d="{d_l}"/><path class="o-fill" style="fill-opacity:.45" d="{d_s}"/><path class="o-fill" d="{d_c}"/>'
                f'<rect class="k-g-tick" x="9.5" y="-.5" width="{es + 1}" height="{es + 1}"/>'
                f'<rect data-lit="focus" x="{wxx - .5}" y="{wyy - 1.5}" width="{32 * TZ + 1}" height="{TZ + 3}" style="fill:none;stroke:var(--c-accent)"/>')
    # nothing is selected, so Selection shows the tile under the cursor; it follows the cursor, and has a padlock
    fxl.append(at(ex - 10, ey, es + 10, es, item="viseng.selection", n=9, cls="tile", more=' data-pair="probe"', inner=(
        f'<div class="hd tile-hd"><div class="k-cap tile-h">{ic("grid-lines", "k-small")}<span>Selection · tile {tcx}, {tcy}</span></div>{lock()}{ctl()}</div>'
        f'<img class="cells" alt="" src="{uri(png_indexed(trow, pal))}" style="left:10px;top:0;width:{es}px;height:{es}px">'
        + stage(es + 10, es, tile_svg, ";position:absolute;left:0;top:0;overflow:visible")
        + f'<div class="k-tag tile-k"><i class="o-k1"></i>stepped<i class="o-k2"></i>changed<span class="tile-z">{TZ} pixels a cell</span></div>')))

    # ---- bottom: the rule as its gate network, lit by the 32 cells under the cursor; the strips ------------
    net_svg, where = circuit(net, val, ones, word, nxt, pal, cpw, cph, row_x)

    def zone(item, box, n=None):
        x0, y0, x1, y1 = box
        cl = f'<span class="cl">{n}</span>' if n else ""
        return f'<span class="zone" data-item="{item}" style="left:{x0:.0f}px;top:{y0:.0f}px;width:{x1 - x0:.0f}px;height:{y1 - y0:.0f}px">{cl}</span>'
    fxl.append(at(cpx, cpy, cpw, cph, inner=(
        '<div class="k-plate k-float k-s2 k-cut-tl k-cut-br k-bar-l k-bar-hot fill">'
        # (over the whole plate: without the eight a stage under a head keeps from it, or the lines from the word would end over its row)
        + stage(cpw, cph, net_svg, ";position:absolute;left:0;top:0;margin:0")
        + f'<div class="k-head circuit-h">{ic("circuit-board")}Circuit</div>'
        f'<div class="circuit-c"><span class="k-cap">Hutton32 · {len(net.order)} gates · depth {net.depth()}</span>'
        '<span class="k-cap k-dim">lit by how many of the 32 cells give a one</span></div>' + lock("circuit-l") + ctl("circuit-b") + "</div>"
        + zone("visrule.word", where["graph"], 10) + zone("visrule.planes", where["planes"]) + zone("visrule.cells", where["rows"]))))
    meter_svg, m_gen, m_every = kit.meter(316, 132, caption=False)
    assert m_gen == gen
    fxl.append(at(W - 352, cpy, 352, cph, item="viseng.strips", n=6, inner=(
        plate + head("rows-3", "Strips")
        + f'<div class="strips-n"><b class="k-big">{snap["strips"]:,}</b><span class="k-cap">stepped in this generation, of {snap["held"] * TILE // STRIP:,}<br>{snap["changed"]} of them changed</span></div>'
        + stage(316, 132, meter_svg)
        + f'<div class="k-cap k-dim">a bar a generation · every {m_every}th, from {gen - 63 * m_every:,} to {gen:,}</div></div>')))

    # ---- what else is bound: places in the universe itself ------------------------------------------------
    busy = max((k for k in per_tile if k != (tcx, tcy) and k[1] < 5), key=lambda k: per_tile[k])
    fxl.append(zone("view.cells", (px(352), py(4), px(644), py(124)), 1))
    fxl.append(zone("overlay.tiles", (px(64), py(128), px(192), py(192)), 2))
    fxl.append(zone("view.cursor", (b0 - 8, ry - 16, b1 + 8, ry + 16), 3))
    fxl.append(zone("light.activity", (px(busy[0] * TILE), py(busy[1] * TILE), px(busy[0] * TILE + TILE), py(busy[1] * TILE + TILE)), 13))
    # the console, checked: a lamp is lit when the window shows its visual, its overlay or its panel, and only then
    lamp_ids = {o[1] for o in all_lamps if o[0] != "panel"}
    bound = set(re.findall(r'data-(?:item|act)="([a-z]+\.[a-z0-9-]+)"', "".join(fxl)))
    shown = bound & lamp_ids
    assert shown == LIT, ("the lamps lit are not what the window shows", sorted(shown ^ LIT))
    there = {key for _, key in pictos.PANELS if PANELS_AT[key] in bound}
    assert there == pictos.PANELS_OPEN, ("the panels' lamps lit are not the panels the window shows", sorted(there ^ pictos.PANELS_OPEN))
    fxl.append(console)

    # the lattice: a cross at every corner of a tile, across the whole window, but not under an instrument
    lattice = []
    for j in range(-1, 9):
        for i in range(-2, 13):
            x, y = px(i * TILE), py(j * TILE)
            if 20 < x < W - 8 and RY + 20 < y < H - 8 and not any(x0 < x < x1 and y0 < y < y1 for x0, y0, x1, y1 in KEEP):
                lattice.append(f'<i class="k-cross" style="left:{x}px;top:{y}px"></i>')
    uni = lattice + uni
    # the layout, checked: no instrument lies over a live cell (the lines that join things, and the reticle, do)
    for x0, y0, x1, y1 in KEEP[1:]:
        c0, c1 = max(0, (int(x0) + 8 - UX) // PX), min(bw, -(-(int(x1) - 8 - UX) // PX))
        for r in range(max(0, (int(y0) + 8 - UY) // PX), min(bh, -(-(int(y1) - 8 - UY) // PX))):
            assert c0 >= c1 or not rows[r][c0:c1].strip(b"\x00"), ("an instrument covers live cells", x0, y0, x1, y1, r)

    figure = f'''<figure class="mock whole" id="mock-main">
<div class="app hero">
<div class="win k-ground" aria-label="The main window: squares.rle at generation {gen:,}">
<div class="uni">
{kit.numbers(chr(10).join(uni))}
</div>
<div class="fx k-glow">
{kit.numbers(chr(10).join(fxl))}
</div>
</div>
</div>
<a class="whole-close" href="#main">Back to the document</a>
<button type="button" class="tool" data-whole>Open the drawing fullscreen</button>
<figcaption><b>The main window on a display of {W}×{H}, one unit of the drawing a device pixel.</b> <code>squares.rle</code> at generation
{gen:,}, at full speed on the CPU alone, in its second run after a rewind; the overlay of tiles and strips is on, the cursor is on a
word of 32 cells in the lower array, and the pointer rests on a tool. The button opens the drawing over the whole screen, where on a
display of {W}×{H} it is at its true size, and Esc leaves; <a href="#mock-main">this link</a> shows it at the size of the browser's
window. Hold <kbd>Alt</kbd> down, here or there, and the keys panel stands in the middle of the window for as long as it is held: the keyboard, with every key that means something
where the focus is on its key.</figcaption>
<ul class="clkey">
<li><span class="cl">1</span><span>The universe, edge to edge: there is no frame around it, and every instrument floats over it. {snap["population"]:,} live cells at {PX} pixels a cell; the rulers along the window's top and left edges are in cells.</span></li>
<li><span class="cl">2</span><span>The overlay of the CPU's tiles: {snap["held"]} tiles held, {snap["stepped"]} stepped in the last generation, {snap["strips"]} strips of them, a mark at the left of each of the {snap["changed"]} that changed.</span></li>
<li><span class="cl">3</span><span>The cursor: a cell and the word of 32 cells it lies in, in the focus colour, with a mark on each ruler. This is the one focus mark on screen.</span></li>
<li><span class="cl">4</span><span>The generation, the largest thing on screen; under it the pattern.</span></li>
<li><span class="cl">5</span><span>The dial: the scale is logarithmic from a generation every 16&nbsp;s to 2<sup>40</sup> a second, then cut, and past the cut <em>max</em>, as fast as the frames allow; the figure is the speed had with its power of ten, on one line at one size, in generations a second (<em>gens/s</em>), and under the scale the frames a second (<em>FPS</em>); the band is the speed had, in the colour of the engine that gives it, with a needle at its end and a notch where the first run stood; the inner ring is who held the state over the last minute of play. The outer ring turns at the speed of the rate, on its logarithm (here once in 27 seconds; still while paused, once in twelve at 2<sup>40</sup>). Under the figure, the circuit, after a station's electrical page, the disc its board: the race's bus runs under it above the engines and feeds those whose breakers are closed, the hold's below feeds the one engine whose switch is closed (here none: the engines race, and the GPU's three have no holes, as the run is on the CPU alone); from the engine that holds the state the output's rail runs on in its colour, up and in at 45°, and ends on the newest mark of the inner ring. Once a second a light leaves the source and takes every way that carries, dash by dash, and comes into the ring as that takes its mark; the sources that feed and the engines that run are lamps, lit past white on a display in HDR.</span></li>
<li><span class="cl">6</span><span>The strips stepped in every {m_every}th generation up to this one, the engine's own count, the newest lit.</span></li>
<li><span class="cl">7</span><span>The tiles at work, a visual that moves with every generation: each of the {snap["held"]} tiles the CPU holds is a point, its live cells across and the strips of it stepped in the last generation up, on a fibre from the root of the {snap["stepped"]} stepped or of the {snap["held"] - snap["stepped"]} asleep ({empty} of those hold no live cell and share one point). The tile under the cursor is in the warm colour.</span></li>
<li><span class="cl">8</span><span>A bar a frame, the newest lit.</span></li>
<li><span class="cl">9</span><span>The selection's miniature. Nothing is selected, so it shows the tile under the cursor, at {TZ} pixels a cell, joined to its place in the universe by two dashed lines, with its strips at its left edge; above it the probe's readings.</span></li>
<li><span class="cl">10</span><span>The rule's network in full, every wire and gate lit by how many of the 32 cells of the word give a one there; at the left the word's bit-planes and its neighbours', at the right the next generation's. Above them the word itself, three times enlarged and joined to the universe, and the word it becomes.</span></li>
<li><span class="cl">11</span><span>The keys panel. Not in the window until <kbd>Alt</kbd> is held down, and gone when it is let go: then it stands in the middle of the window, over everything, and is the keyboard on the desk with every key that means something where the focus is, here the viewport, its action's icon and name on it, all from the key table. A key with a warm bar opens a group; pressing it puts the group's second keys on the board, and <kbd>Shift</kbd> or <kbd>Ctrl</kbd> held with <kbd>Alt</kbd> the keys that go with that one. It is the board of <a href="#fig-keys">Keys</a>, on its first layer.</span></li>
<li><span class="cl">12</span><span>The boards, by their digits: the third is the one shown.</span></li>
<li><span class="cl">13</span><span>Light what changed: the {changed:,} cells that are not what they were two generations ago changed in this frame, and glow as a cell does in the frame it changed. Hutton32 has {len(pal)} states, so each glows in its state's own colour, {GLOW:g} times as bright as that colour is at paper white, which for a colour with a full primary is the peak; a rule of two states would glow white. Over the next tenth of a second they fall back to their own light. The {changed - len(chg)} that died have the ground's colour and nothing to glow in. A few give off sparks. On a display without the light they are drawn as they are.</span></li>
<li><span class="cl">14</span><span>The main menu: a menu for each group of the key table, and every action of the group a row in it.</span></li>
<li><span class="cl">15</span><span>The tools, for a person with a pointer: the run, editing, the view, and a few switches, {len(flat)} in all. A switch that is on is warm, a tool that cannot run now is faint: nothing is selected and nothing has been drawn, so there is nothing to copy, undo or redo (what is on the clipboard is looked at as it is pasted). The pointer rests on one, and its tip gives the action's name, its key and where it stands; rest the pointer on any control of this drawing and the page does the same.</span></li>
<li><span class="cl">16</span><span>The drawer of patterns: the library's folders as they are on disk, the project's ({counts["patterns"]} patterns), Hutton32-Computer's ({counts["hutton32-computer"]}), open at the open pattern's folder with the pattern marked and each file's rule at the right, from its header, and Golly's collection ({counts["golly"]:,}); a list longer than the drawer scrolls, the open pattern in view, and typing narrows it. The grip at its edge puts the drawer away and brings it back, as its key does.</span></li>
<li><span class="cl">17</span><span>The console: a lamp for every visual, every overlay and every panel but itself, {len(all_lamps)} of them under the head Overlays, packed as a honeycomb with no cell empty: an area is a region of touching cells with its name, one word, in cells of its own, and each region is an island with a hairline round it, {pictos.GAP} pixels from the next. Each lamp is a pictogram in the colour of what it reads, a panel's the icon of its head in the chrome's own blue, on no plate and no ground of its own: the window's ground is behind them. The {len(LIT | pictos.PANELS_OPEN)} that are on are lit at the top of the display's range, with a bar under each; the others keep half their colour. A click on a lamp turns its thing on or off: a panel closed is one lamp gone dark, and the same click has it back where it was.</span></li>
<li><span class="cl">18</span><span>Where a panel's five small buttons come while the pointer is over the panel, and only then: its settings (the gear, which opens the settings window at the panel's section), into a window of its own, down to its head, as large as the window, and away. In this drawing the pointer rests on a tool, so no panel shows them; rest the pointer on any panel here and they come. A panel with a head has them at the head's right; the generation and the dial, which have none, in their corner. The two panels that follow the cursor, the circuit and the selection, have a padlock before the five, which comes with them: shut, it stays, and the panel keeps the cells it showed.</span></li>
<li><span class="cl">19</span><span>The drawer of patterns and the tiles at work under it are snapped, edge on edge, and linked: the chain on their seam is lit, and dragging either moves both. Between snapped panels that are not linked the chain is not lit, and is there only while the pointer is over one of them.</span></li>
</ul>
</figure>'''
    stats = dict(gen=gen, bw=bw, bh=bh, pop=snap["population"], held=snap["held"], stepped=snap["stepped"], strips=snap["strips"], changed_strips=snap["changed"],
                 changed_cells=changed, gates=len(net.order), depth=net.depth(), rate=rate, rate_first=rate_first, fps=fps, gap99=gap99, gapmax=gapmax,
                 races=races, cursor=(cx, cy), word=(wx0, wy), wires=where["wires"], crossings=where["crossings"], tools=len(flat), lamps=len(all_lamps),
                 tree=(len(in_view), len(tree)), patterns=counts, empty=empty, tool_x=tool_x, ey=ey, rows=where["rows"], busy=busy, figure_bytes=len(figure))
    print(stats)
    return figure, stats


STYLE = '''<style>
/* The main window's drawing: a window of 2560 x 1440 in the kit's classes (the product-kit block), made as small as
   the page needs. What follows is only what places the pieces, and the few things that are GHL's own subject. */
.hero{position:relative;container-type:inline-size;aspect-ratio:16/9;border-radius:0;overflow:hidden;background:#000}
.app.hero>.win{position:absolute;left:0;top:0;width:2560px;height:1440px;border-radius:0;overflow:hidden;transform-origin:0 0;
  --z:tan(atan2(100cqw,2560px));scale:var(--z)}
.win .uni,.win .fx{position:absolute;inset:0}
.win .at,.win .zone,.win .fill,.win .k-corner,.win .sp{position:absolute}
.win .fill{inset:0}
.win svg.lay{position:absolute;inset:0;width:100%;height:100%;pointer-events:none}
.win img.cells{position:absolute;image-rendering:pixelated;max-width:none}
/* the universe's own: the lattice of tiles, the overlay in the colour of the engine whose tiles they are, what changed */
.win .uni>.k-cross{position:absolute;translate:-6px -6px}
.win .dust circle{fill:var(--k-chrome2)} .win .dust .d1{opacity:.5;animation:m-drift 27s ease-in-out infinite alternate}
.win .dust .d2{opacity:.3;animation:m-drift 43s ease-in-out infinite alternate-reverse}
@keyframes m-drift{to{transform:translate(16px,-10px)}}    /* a transform, as the kit's turn is, and for its reason */
.win .o-line{fill:none;stroke:var(--c-eng-tiles)} .win .o-fill{fill:var(--c-eng-tiles)}
.win .sp{width:3px;height:3px;animation:m-spark 2.4s linear infinite}
@keyframes m-spark{from{translate:0 0;opacity:.95}to{translate:5px -44px;opacity:0}}
/* the dial's circuit: a light a second from the source through all that carries, dash by dash; the lamps lit in their own colours where the display
   has the light */
.win .m-lamp{filter:drop-shadow(0 0 3px color-mix(in srgb,var(--e) 80%,transparent))}
.win .m-charge{fill:none;stroke-width:1;opacity:0;animation:m-charge __EVERY__s linear infinite both;animation-delay:var(--at)}
@keyframes m-charge{__CHARGE__}
.win{--k-lit-holo:url("kit/light/lamp-holo.jpg");--k-lit-eng-tiles:url("kit/light/lamp-eng-tiles.jpg");--k-lit-eng-recursion:url("kit/light/lamp-eng-recursion.jpg");--k-lit-eng-gpu:url("kit/light/lamp-eng-gpu.jpg")}
.win:not(.is-seen) .k-light.is-moving{display:none!important}
@media (prefers-reduced-motion:reduce){.win .dust g,.win .sp,.win .m-charge{animation:none}.win .k-light.is-moving{display:none!important}}
/* the drawing moves only while it is on screen: its script says when that is */
.win:not(.is-seen) *,.win:not(.is-seen) *::before,.win:not(.is-seen) *::after{animation-play-state:paused!important}
/* the top strip: the menus at the left, the tools in the middle, the way to every command and the file at the right */
.win .top{display:flex;align-items:center;gap:14px;padding:0 0 0 24px}
.win .top .brand{font-weight:700;letter-spacing:.16em}
.win .top .menuw{position:relative;display:inline-flex}
.win .top .barw{position:absolute;left:50%;top:6px;translate:-50% 0;display:flex}
.win .top .right{position:absolute;right:158px;top:0;height:100%;display:flex;align-items:center;gap:20px}
.win .top .pal{gap:10px}
/* (its name is the command's, from the key table: no hint, and not cut) */
.win .top .pal>.nm{flex:none;overflow:visible} .win .top .pal>.nm:empty::before{content:attr(data-tip);color:var(--c-ink)}
.win .top .winbtn{position:absolute;right:0;top:0;fill:none;stroke:var(--k-chrome2)}
.win .k-corner.tr{rotate:90deg} .win .k-corner.br{rotate:180deg}
.win .ptr{position:absolute;width:16px;height:22px;overflow:visible;fill:var(--c-ink);stroke:var(--c-bg);stroke-width:1;stroke-linejoin:round;pointer-events:none}
/* a panel's head with its four buttons; the buttons of a thing without a head, in its corner */
.win .hd{display:flex;justify-content:space-between;align-items:flex-start;gap:8px}
.win .hd>.k-ctl{flex:none}
.win .th{display:flex;align-items:center;gap:8px}
.win .at>.k-ctl.corner{position:absolute;right:0;top:0} .win .at>.k-ctl.corner-b{position:absolute;right:8px;bottom:8px}
.win .ctlw{position:relative;display:inline-flex;flex:none} .hero .ctlw>.cl{left:calc(100% + 18px);top:9px}
/* a thing with no plate has its icon at its corner: its callout stands to the left of the corner, not on it */
.hero .cl-out>.cl{translate:calc(-16px / var(--z)) calc(-7px / var(--z))}
/* a thing on the window's left edge has no room left of its corner: its callout is on its upper right corner */
.hero .cl-r>.cl{left:100%}
/* the menu's and the tools' callouts hang under the top strip, off the words and the tools they mark */
.hero :is(.menuw,.barw)>.cl{top:calc(100% + 14px)}
/* a pair snapped and not linked: the chain on their seam comes with the pointer over either */
.win:has([data-pair="probe"]:hover) .k-link[data-pair="probe"]{opacity:1;visibility:visible;transition-delay:0s}
.win .circuit-b{position:absolute;left:424px;top:16px} .win .circuit-l{position:absolute;left:398px;top:16px}
/* placing inside the pieces */
.win .about{display:grid;gap:3px}
.win .k-plate>.k-stage{margin-top:8px}
.win .drawer{padding:14px 4px 14px 0} .win .drawer>.hd{padding:0 12px 0 20px}
.win .drawer .filter{margin:8px 12px 8px 20px}
.win .lamps{padding:10px 6px} .win .lamps>.k-hive{margin:12px 0 0 4px}
.win .keysp{position:absolute;inset:0;padding:20px 26px 0;background:linear-gradient(color-mix(in srgb,var(--k-chrome) var(--k-s2),transparent) 0 0),var(--c-bg)}
.win .keysw{filter:drop-shadow(0 0 48px #000)}
.win .keysp>.hd{align-items:baseline;justify-content:flex-start;gap:18px} .win .keysp .k-kb{margin-top:16px}
.win .keys-f{display:flex;align-items:center;justify-content:space-between;margin:12px -16px 0 0}
.win .tile-h{display:flex;align-items:center;gap:8px}
.win .boards{display:grid;width:168px;grid-template-columns:repeat(3,44px);justify-content:space-between;gap:8px;margin-top:10px}
.win .engs{gap:2px;margin-top:8px}
.win .probe{display:flex;gap:8px} .win .at.fullw{right:0} .win .fullw .k-readout{flex:1 1 auto} .win .fullw>.k-readout{display:grid}
.win .tile{background:linear-gradient(var(--c-sunk),var(--c-sunk)) 10px 0/256px 256px no-repeat}
.win .tile-hd{position:absolute;left:10px;right:0;top:-28px;align-items:center;padding-bottom:10px} .win .tile-h{white-space:nowrap}
.win .tile-k{position:absolute;left:10px;top:262px;display:flex;align-items:center;gap:6px}
.win .tile-z{margin-left:12px} .win .o-k1,.win .o-k2{width:4px;height:10px;background:var(--c-eng-tiles)} .win .o-k1{opacity:.45} .win .o-k2{width:3px;margin-left:12px}
.win .circuit-h{position:absolute;left:22px;top:16px} .win .circuit-c{position:absolute;left:176px;top:17px;display:grid;gap:3px}
.win .strips-n{display:flex;align-items:flex-end;gap:12px;margin-top:10px}
/* the keys panel: in the window only while Alt is held down (the script under the drawing) */
.win .alt-only{display:none} .win.alt .alt-only{display:block}
/* a control's name and its key come from the key table, through the page */
.hero .nm::before{content:attr(data-tip)} .hero .ky{font:inherit} .hero .ky::before{content:attr(data-key)}
.app.hero [data-b]{opacity:1}
html.marks .app.hero .nm,html.marks .app.hero .ky{outline:0}
/* a callout is the page's, so it keeps the page's size however small the window is drawn */
.hero .cl{position:absolute;left:0;top:0;z-index:3;transform-origin:0 0;scale:calc(1 / var(--z));translate:calc(-7px / var(--z)) calc(-7px / var(--z))}
/* the drawing at the size of the window: the figure taken out of the page while it is the link's target */
figure.mock.whole .whole-close{display:none}
figure.mock.whole:target{position:fixed;inset:0;z-index:70;margin:0;background:#000;display:grid;place-items:center}
figure.mock.whole:target .hero{width:min(100vw,177.78vh);border:0}
figure.mock.whole:target figcaption,figure.mock.whole:target .clkey,figure.mock.whole:target .cl{display:none}
figure.mock.whole:target .whole-close{display:block;position:fixed;right:10px;bottom:8px;font:11px var(--body);color:#8BA9B6;opacity:.6}
figure.mock.whole:target>button.tool{display:none}
/* and over the whole screen, from the button under it */
figure.mock.whole:fullscreen{margin:0;padding:0;border:0;border-radius:0;max-width:none;width:100vw;height:100vh;background:#000;display:grid;place-items:center}
figure.mock.whole:fullscreen .hero{width:min(100vw,177.78vh);border:0}
figure.mock.whole:fullscreen figcaption,figure.mock.whole:fullscreen .clkey,figure.mock.whole:fullscreen .cl,
figure.mock.whole:fullscreen>button.tool,figure.mock.whole:fullscreen .whole-close{display:none}
figure.mock.whole::backdrop{background:#000}
</style>'''

# The two things the drawing answers. Alt: the keys panel is in the middle of the window while it is held (the
# browser's own use of the key is kept from it only while the drawing is on screen). The button: the figure over
# the whole screen, or, where the browser will not, at the size of its window; the page's tips go with it.
SCRIPT = '''<script>
(() => {
  const fig = document.getElementById("mock-main"), win = fig && fig.querySelector(".win");
  if (!win) return;
  const seen = () => { const r = fig.getBoundingClientRect(); return r.bottom > 0 && r.top < innerHeight; };
  const hold = (on) => win.classList.toggle("alt", on);
  addEventListener("keydown", (e) => { if (e.key !== "Alt" || !seen()) return; e.preventDefault(); hold(true); });
  addEventListener("keyup", (e) => { if (e.key !== "Alt") return; if (win.classList.contains("alt")) e.preventDefault(); hold(false); });
  addEventListener("blur", () => hold(false));
  // What moves in the drawing moves only while it is on screen: a hundred and forty things, the browser's work at
  // every frame wherever the page is scrolled to.
  new IntersectionObserver((es) => { for (const e of es) win.classList.toggle("is-seen", e.isIntersecting); }).observe(win);
  const btn = fig.querySelector("button[data-whole]");
  btn.addEventListener("click", () => {
    const ask = fig.requestFullscreen || fig.webkitRequestFullscreen;
    const windowed = () => { if (document.fullscreenElement !== fig) location.hash = "mock-main"; };
    if (!ask) return windowed();
    const p = ask.call(fig);
    if (p && p.catch) p.catch(windowed);
    setTimeout(windowed, 800);    // a browser that neither grants the screen nor refuses it
  });
  // The page's tip lies in its body, and over the whole screen the browser draws the figure alone: the tip goes into
  // the figure while it has the screen, and back when it gives it up.
  const carry = () => {
    const tip = document.querySelector('.tip[role="tooltip"]');
    if (!tip) return;
    const full = (document.fullscreenElement || document.webkitFullscreenElement) === fig;
    tip.classList.remove("on");
    (full ? fig : document.body).append(tip);
  };
  document.addEventListener("fullscreenchange", carry);
  document.addEventListener("webkitfullscreenchange", carry);
})();
</script>'''


SECTION = '''<section id="main" data-icon="d-anatomy" data-group="Front matter" data-title="The main window, drawn">
<h2>The main window, drawn</h2>
<p>One drawing of the whole window, in <a href="#look">the look</a> and made of <a href="#kit">the kit</a>'s pieces. It is
flat: the universe is face-on and fills the window, a cell three pixels, untouched by glow; every instrument floats over
it, placed where the pattern leaves room, and a thing shown twice is joined to its enlargement by two dashed lines. It
is <a href="#anatomy">Anatomy of the window</a> as a picture: no docks and no status line, and along the top a menu and
a row of tools, for a person with a pointer. Every instrument is a panel, moved, sized and snapped as a person likes,
and a panel's five small buttons, the gear first, are in it only while the pointer is over it; the drawer of patterns at
the left is a panel too, linked to the tiles at work under it, and can be put away. The window is
drawn for a display of 2560×1440, one unit a device pixel; a board for a smaller display, down to 1920×1080, holds fewer
instruments, and is not drawn here. The drawing moves a little, as the program would: rings turn about the cursor and the
dial, sparks leave the cells that changed, dust drifts; it rests when it is scrolled away. And it answers two things: a button under it opens it over the
whole screen, and the keys panel stands in its middle only while <kbd>Alt</kbd> is held down.</p>
__STYLE__
__FIGURE__
__SCRIPT__

<h3>What of the kit it is made of</h3>
<p>Nothing in the window has a look of its own: each instrument is a piece of the kit, in the kit's measures, and the
drawing's own style sheet only places them. Three things are not pieces, because they are GHL's subject and not its
chrome: the cells, the overlay of tiles in the colour of the engine whose tiles they are, and the dust.</p>
<div class="tw"><table>
<tr><th>In the window</th><th>The kit's piece</th></tr>
<tr><td>The generation; the cursor, the state and the tile under it</td><td>Readouts: the large one, and three small ones, the state with its square</td></tr>
<tr><td>The tiles at work, the drawer, the frames, the strips, the circuit</td><td>Plates at a tenth strength with two corners cut, a head of an icon and a name, a bar at an edge</td></tr>
<tr><td>The menus, the tools, the tip under the pointer</td><td>The menu, the tools with their hairlines between kinds, and the tip: for the pointer</td></tr>
<tr><td>The five buttons of a panel, there while the pointer is over it; the chain on the seam of the tiles and the drawer, lit since the two are linked</td><td>Panel buttons, at the right of a head or in a corner; the chain, a panel button on a seam, warm</td></tr>
<tr><td>The drawer of patterns</td><td>A tree, a row a folder or a file, the open file with a warm bar; a field to narrow it; a grip at its edge</td></tr>
<tr><td>The console</td><td>Overlays: a lamp for each visual, overlay and panel, a pictogram in its family's colour, lit when its thing is on; the lamps are a honeycomb (<code>.k-hive</code>) on no plate, under a plate's head, an island of it an area under a name of one word</td></tr>
<tr><td>Who holds the state; the keys, while Alt is held</td><td>Rows: an engine a row with a bar in its colour; a command a row with its icon, its name and its key in brackets</td></tr>
<tr><td>The way to every command; the boards</td><td>A field with a key; numbered tiles, the one in use warm, the empty ones faint</td></tr>
<tr><td>The dial, the reticle</td><td>The dial and the reticle as the kit draws them, the dial half as large again</td></tr>
<tr><td>The tiles at work, the network, the two meters</td><td>The graphs: fans from two roots, links with a node a gate, a bar a sample</td></tr>
<tr><td>The lines from the tile and from the word to their enlargements</td><td>Dashed leaders, in the warm colour</td></tr>
<tr><td>The crosses at the corners of tiles, the corners of the screen, the rulers</td><td>Marks: crosses, corners, and ticks</td></tr>
</table></div>
<p>And the light is the kit's. Plates, hairlines, rings, ticks and the lattice stand at chrome; words, numbers, icons, the
series of a chart and the cells themselves at paper white. Lit, where the display has the light: the warm bar of the
circuit's plate, which is the instrument in use, since it computes the word under the cursor; the reticle and its marks on
the rulers and in the enlarged tile, which are the focus; the dashed lines and the outline of the tile; the needle of the
dial; the newest bar of each meter; the fibre of the tile under the cursor among the fans. Up to the peak: the cells that
changed, each in its own state's colour five times as bright as at paper white, as in the frame of a change (each colour a picture of its own,
<code>ui/mock/light</code>), and their sparks; and the lamps of what is on, each in its own colour as bright as the peak lets that colour be, which for no
colour but white is the peak's full 1000 nits (<a href="#kit">the kit</a> gives each colour's figure). A lamp that is
off keeps half its colour and four fifths of its light. Each of these has a second sign, a colour or a shape or a
place, and a display without the light shows that: a lamp that is on has all its colour and a bar under it. A changed
cell's second sign is the overlay of changed cells, which is off in this drawing.</p>

<h3>What in it is measured, and what is only drawn</h3>
<p>The drawing is made by <code>ui/tools/mock_main.py</code> from the engines' own dumps and logs, and the script
checks what it draws: two steps of the rule's network from the cells of generation __G2__ give the cells of generation
__GEN__ on the whole frame, the strips drawn as stepped and as changed are as many as the engine reported, the live
cells of the tiles at work add up to the population, the lamps that are lit are those of the visuals and overlays the
window shows, and no instrument lies over a live cell.</p>
<p>The program is held to it. <code>ui/tools/mock_shot.mjs --parts</code> writes where the browser has set each line of
words, icon, lamp and mark of the chrome (<code>ui/tests/drawn.json</code>), and a test finds each again in the program's own
picture of this moment (<code>ui/tests/drawn.rs</code>): none stands a pixel off. When the drawing is changed, its parts are
written again; the test says so until they are.</p>
<div class="tw"><table>
<tr><th>In the drawing</th><th>Where it is from</th></tr>
<tr><td>The cells; the cells that glow as changed (__CHG__ of them changed in the last two generations), each in its state's colour</td><td>The CPU tiles' run of the paper's Fig. 4, at generation __GEN__ and two generations before</td></tr>
<tr><td>Tiles held and stepped, strips stepped and changed; the meter of strips</td><td>The same run: the engine's own report, generation by generation</td></tr>
<tr><td>The network, the word's bit-planes, every wire's and gate's light, the next generation</td><td><code>hutton32.netlist</code>, the network the engine runs, evaluated on the 32 cells under the cursor</td></tr>
<tr><td>__RATE__ and __RATE1__ generations a second, __FPS__ frames a second, the 99th percentile and the worst frame, the races counted</td><td>The session's own bench on this pattern with the CPU alone, 2026-12-02: the rate after a rewind and on the first run</td></tr>
<tr><td>The tiles at work: each tile's live cells and the strips of it stepped</td><td>The same run: the cells of generation __GEN__ counted tile by tile, and the engine's report of the strips it stepped in each</td></tr>
<tr><td>The drawer: the folders, the files of the open one, the counts</td><td>The library's folders of patterns as they are on disk: the project's, and two submodules, Hutton32-Computer's and Golly's collection; each file's rule from its own header</td></tr>
<tr><td>The console: which lamps there are, and which are lit</td><td>The registry of this document: a lamp for every visual of the catalogue and every overlay; lit, the ones this window shows</td></tr>
<tr><td>The menus and the tools</td><td>The key table: a menu a group, a tool an action with its icon; which tools are on or cannot run follows from the state drawn</td></tr>
<tr><td>The heights of the frame meter's other bars, which minute-marks of the dial's inner ring are the recursion's, and the readout's line of what runs in the background (racing host recursion · 3 s)</td><td>Drawn: the bench kept the percentiles and the count of races, not every frame and not the moment of each race</td></tr>
<tr><td>A lamp's pictogram</td><td>Drawn: a small picture of what its visual shows, not a reading (<code>ui/tools/pictos.py</code>); an overlay's is its action's icon</td></tr>
</table></div>

<h3>What was taken from the films' interfaces</h3>
<p>Two things were read before the window was first drawn: a survey of interfaces made for films
(<a href="https://www.sitepoint.com/14-top-sci-fi-designs-to-inspire-your-next-interface/">SitePoint, 2018</a>), and the
reference library of <a href="#look">the look</a>, which the kit was then cut from.</p>
<div class="tw"><table>
<tr><th>Seen there</th><th>Here</th></tr>
<tr><td>One subject fills the screen, and the readouts stand around it, tied to its parts by thin lines</td><td>The universe is the window. An instrument is joined to what it reads: the word to the circuit, the tile to its enlargement</td></tr>
<tr><td>One number far larger than everything else: a countdown, a reading in the middle of a ring</td><td>The generation, at a hundred pixels; the rate in the dial</td></tr>
<tr><td>Round gauges: a ring of ticks, a band, a figure inside</td><td>The dial of speed asked and speed had, with the holders of the last minute of play as its inner ring</td></tr>
<tr><td>Panes with cut corners that fit round each other, not rectangles in a grid</td><td>Plates of unequal sizes with two cut corners each, placed in the pattern's own empty regions</td></tr>
<tr><td>Rulers along the edges of a picture, and a reticle on the thing looked at</td><td>The two rulers in cells along the window's edges, and the cursor marked on them</td></tr>
<tr><td>The subject twice, whole and enlarged, side by side</td><td>The tile under the cursor at four pixels a cell, with its strips; the word at nine</td></tr>
<tr><td>Rows of small charts in one ink, with hardly a word</td><td>Strips and frames: two meters, labels of a few words</td></tr>
<tr><td>Line art in one colour on black; a wall of small lit parts</td><td>The rule's network: every gate, lit by the cells</td></tr>
<tr><td>A numbered strip to choose from; a row of named keys</td><td>The boards by digit; while Alt is held, the keyboard itself in the middle of the window, every key that means something there named on it</td></tr>
<tr><td>A console of small lit signs, one for each system of the ship, the working ones bright</td><td>The lamps: every visual, overlay and panel a pictogram, the ones that are on lit</td></tr>
</table></div>
<p>The cross at every corner of a tile, the bands across the tiles and the rulers look like dressing and are each a
reading; the dust is dressing and nothing else.</p>
</section>'''


def cursor(name, x, y, side=18):
    """The pointer as the drawings show it, its hot spot at `x`, `y`: an icon in white over a dark outline."""
    k = side / 24
    hot = {"pointer": (8.5, 2.5), "hand-grab": (12, 7)}[name]
    body = icons.shapes(name, icons.L)
    g = lambda stroke, w: (f'<g transform="translate({x - hot[0] * k:.2f},{y - hot[1] * k:.2f}) scale({k:.4f})" fill="none" stroke="{stroke}" '
                           f'stroke-width="{w / k:.2f}" stroke-linecap="round" stroke-linejoin="round">{body}</g>')
    return g("#000", 3.2) + g("#fff", 1.2)


def dial_states(st):
    """The dial as a control, three times: the pointer over its scale, the mark held and dragged, the pointer over an
    engine's pictogram; each the main window's dial with what a click works lit in the accent, the pointer drawn."""
    rate, first, fps = st["rate"], st["rate_first"], st["fps"]
    members, off = ("host", "host-cells"), ("gpu-plain", "gpu-shared-tile", "gpu-memo")
    c, R = 160, 105

    def one(svg, over, tip, words):
        t = ""
        if tip:
            x, y, b, sp = tip
            t = f'<div class="k-tip" style="position:absolute;left:{x}px;top:{y}px;z-index:2"><b><span>{b}</span></b><span>{sp}</span></div>'
        return (f'<div style="position:relative;width:320px;flex:none">{stage(320, 320, svg + over)}{t}'
                f'<p style="margin:8px 0 0;font:500 12px/1.4 var(--c-font);color:var(--c-ink2)">{words}</p></div>')
    e8, e30 = 2.0 ** 12, 2.0 ** 30
    x8, y8 = polar(c, c, R, dial_angle(e8))
    x30, y30 = polar(c, c, R + 12, dial_angle(e30))
    circ = lambda hover=None: dial_circuit(members, off=off, hover=hover, flow=False)[0]
    a = one(dial(rate, first, fps, ghost=e8) + circ(), cursor("pointer", x8, y8),
            (x8 + 12, y8 - 68, "2<sup>12</sup> generations a second", "A click asks for it; drag the mark, or turn the wheel"),
            "Over the scale: the scale in the accent, a ghost of the mark at the rung a press asks for, the pointer a hand; the tip above it, clear of the figure.")
    b = one(dial(rate, first, fps, ask=e30, held=True) + circ(), cursor("hand-grab", x30 + 4, y30 + 3),
            None, "The mark held and dragged: the speed asked at each rung it reaches, the run after it; it stays where it is let go.")
    xe, ye = 160 - 24 + 18, 251
    cc = one(dial(rate, first, fps) + circ("host-cells"), cursor("pointer", xe + 2, ye + 1),
             (xe + 10, ye + 14, "Leave CPU tiles out of the race", "Its breaker opens; a click again closes it"),
             "Over an engine: the accent's corners round its pictogram, the breaker it works in the accent; the tip under it, the dial's lower half.")
    return ('<figure class="dialfig" id="fig-dial-control">'
            '<div class="app" style="display:flex;gap:28px;flex-wrap:wrap;padding:18px;background:#02070C;border:1px solid var(--rule);border-radius:8px">'
            + a + b + cc + "</div>"
            '<figcaption><b>The dial as a control.</b> <span data-badge="probe.dial-set"></span> <span data-badge="probe.dial-hover"></span> '
            "What a click works, lit under the pointer, in the main window\'s dial at 44,491 generations a second: the scale, the "
            "mark held, an engine\'s pictogram. Drawn by ui/tools/mock_main.py.</figcaption></figure>")


def splice(figure, st):
    s = open(SPEC, encoding="utf-8", newline="").read()
    crlf = "\r\n" in s
    if crlf:
        s = s.replace("\r\n", "\n")
    digits, e = sci(st["rate"])
    d1, e1 = sci(st["rate_first"])
    share = lambda v: f"{100 * v * LONG / SPEED / EVERY:.2f}%"  # noqa: E731
    charge = f"0%,{share(1)},100%{{opacity:0}}{share(.25)},{share(.75)}{{opacity:calc(.5*var(--k))}}{share(.5)}{{opacity:var(--k)}}"
    sec = (SECTION.replace("__STYLE__", STYLE.replace("__EVERY__", f"{EVERY:g}").replace("__CHARGE__", charge)).replace("__FIGURE__", figure).replace("__SCRIPT__", SCRIPT)
           .replace("__GEN__", f"{st['gen']:,}").replace("__G2__", f"{st['gen'] - 2:,}").replace("__CHG__", f"{st['changed_cells']:,}")
           .replace("__RATE__", f"{digits} × 10<sup>{e}</sup>").replace("__RATE1__", f"{d1} × 10<sup>{e1}</sup>").replace("__FPS__", f"{st['fps']:.0f}"))
    m = re.search(r'<section id="main"[^>]*>.*?</section>\n', s, flags=re.S)
    if m:
        s = s[:m.start()] + sec + "\n" + s[m.end():]
    else:
        i = s.index('<section id="s-view"')
        s = s[:i] + sec + "\n\n" + s[i:]
    # the dial as a control, in its own sub-section
    k0, k1 = s.find("<!-- dial-control -->"), s.find("<!-- /dial-control -->")
    if k0 >= 0 and k1 > k0:
        s = s[:k0] + "<!-- dial-control -->\n" + kit.numbers(dial_states(st)) + "\n" + s[k1:]
    if crlf:
        s = s.replace("\n", "\r\n")
    open(SPEC, "w", encoding="utf-8", newline="").write(s)
    print("spec.html", len(s), "bytes; the section", len(sec))


SWATCH = None                # the path of hdr_swatch.py, when the lit colours of the changed cells are to be made again

if __name__ == "__main__":
    if sys.argv[1:2] == ["swatches"]:
        SWATCH = sys.argv[2]
    fig, st = main()
    splice(fig, st)
