"""The drawings of editing in ui/spec.html, in three states, made of the kit's pieces.

    python ui/tools/mock_edit.py      # rewrites the drawings between their markers in the section `s-edit`

A pattern is being made: a new universe under Hutton32b, a part of Hutton32-Computer's sheet of parts set down in it, a
wire drawn from it, a piece of it selected, turned and pasted. Three states are drawn, one a figure:

  1. drawing: the cell cursor at the end of a stroke with the state in hand at its reticle, and the rule's states as a
     honeycomb under the palette's field, with the icons the rule's file gives them;
  2. a selection, and its copy in hand, turned a quarter to the right: the states turned with the cells;
  3. the question before edits are lost, and the mark at the file's name.

Nothing of the universe is typed but where things stand in it. What the drawings are made from:

    research/hutton32-computer/component-basis.rle    the sheet of parts (the author's own): the part drawn, cell for cell
    ghl/src/rule/generated/Hutton32b.rule             the rule's icons, as mock_vis.py reads them
    research/out/figparts/figparts.json               the rule's 32 colours
    research/out/lut_hutton32b_canonical.bin          the rule's table: how its states turn is not believed but tested
                                                      against it (`turning`), where the file is there
"""
import html
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
import icons  # noqa: E402
import kit  # noqa: E402
import mock_settings as ms  # noqa: E402
import mock_vis as mv  # noqa: E402
from kit import arc, ic  # noqa: E402
from mock_main import MENUS, RY, png_indexed, uri  # noqa: E402

SPEC = os.path.join(ROOT, "ui", "spec.html")
BEGIN, END = "<!-- mock_edit: begin -->", "<!-- mock_edit: end -->"
W, H = 1760, 990               # the window of the first two figures, one unit a device pixel
PX = 16                        # the pixels of a cell: where the rule's icons of 15 are drawn (`scale.icons`)
LEFT, TOP = -14, -22           # the cell at the window's upper left
SHEET = os.path.join(ROOT, "research", "hutton32-computer", "component-basis.rle")
PART = (362, 142, 43, 23)      # the part of the sheet that is set down at (0, 0): the rendezvous
PIECE = (15, 16, 13, 7)        # what of it is selected: the delay of its internal clock
RULE = "Hutton32b"
LUT = os.path.join(ROOT, "research", "out", "lut_hutton32b_canonical.bin")
# the strip as the program lays it out in a window so wide: the tools from here, three kinds of them
TOOLS_X = 791
TOOLS = (("run.rewind", "run.play", "run.step", "run.slower", "run.faster", "run.max"),
         ("edit.draw", "edit.select", "edit.copy", "edit.paste", "edit.undo", "edit.redo"),
         ("view.zoom-out", "view.zoom-in", "view.fit", "view.cursor"),
         ("overlay.tiles", "light.activity", "full.toggle", "own.shot"))


def esc(t):
    return html.escape(str(t), quote=False)


# ---- the cells -------------------------------------------------------------------------------------------------------
def rle(path):
    """The live cells of an RLE file of many states: {(x, y): state}."""
    text = "".join(line.strip() for line in open(path, encoding="utf-8", errors="replace") if not line.startswith("#") and "=" not in line)
    cells, x, y = {}, 0, 0
    for n, c, low in re.findall(r"(\d*)(?:([p-y]?[A-X.$])|(!))", text.replace(" ", "")):
        if low:
            break
        k = int(n or 1)
        if c == "$":
            x, y = 0, y + k
            continue
        s = 0 if c == "." else ord(c) - 64 if len(c) == 1 else (ord(c[0]) - 111) * 24 + ord(c[1]) - 64
        if s:
            cells.update({(x + i, y): s for i in range(k)})
        x += k
    return cells


def piece(cells, x, y, w, h):
    """What of `cells` lies in a rectangle, from its corner."""
    return {(i - x, j - y): s for (i, j), s in cells.items() if x <= i < x + w and y <= j < y + h}


def turning():
    """How the states turn with a quarter turn to the right: an arrow to the right becomes one down, the crossing that carries a
    signal across becomes the one that carries it down. Tested on the rule's table with any two of the four neighbours live."""
    tau = list(range(32))
    for first in (9, 13, 17, 21):                  # ordinary and special arrows, at rest and excited: right, up, left, down
        for k, to in enumerate((3, 0, 1, 2)):
            tau[first + k] = first + to
    tau[29], tau[30] = 30, 29
    if os.path.exists(LUT):
        import numpy as np
        t = np.fromfile(LUT, dtype=np.uint8).reshape((32,) * 5)      # by the centre, north, east, south, west
        m, r, o = np.asarray(tau, np.uint8), np.arange(32), np.zeros(1, int)
        for c in range(9, 32):
            for n, e, s, w in ((r, r, o, o), (o, r, r, o), (r, o, r, o), (r, o, o, r), (o, r, o, r), (o, o, r, r)):
                a = t[c][np.ix_(n, e, s, w)]
                b = t[tau[c]][np.ix_(m[w], m[n], m[e], m[s])].transpose(1, 2, 3, 0)
                assert (b == m[a]).all(), f"state {c} does not turn so"
    return tau


def turned(cells, h, tau):
    """A piece `h` cells high, turned a quarter to the right."""
    return {(h - 1 - y, x): tau[s] for (x, y), s in cells.items()}


def put(cells, at, more):
    out = dict(cells)
    out.update({(at[0] + x, at[1] + y): s for (x, y), s in more.items()})
    return out


class Look:
    """The rule's colours and icons, and a stretch of cells as the program draws them at 16 pixels a cell."""

    def __init__(self):
        d, _, _ = ms.figparts()
        self.pal = [tuple(c) for c in d["palette"]]
        _, bins = mv.pack_icons(self.pal)
        self.icon = {}
        for s in range(1, 32):
            strip, n = bins["i15"], 15
            self.icon[s] = [[tuple(strip[((y * 31 + s - 1) * n + x) * 4:((y * 31 + s - 1) * n + x) * 4 + 4]) for x in range(n)] for y in range(n)]

    def css(self, s):
        return "#%02X%02X%02X" % self.pal[s]

    def png(self, cells, x0, y0, w, h):
        """`w` by `h` cells from (x0, y0) as a picture, a pixel a device pixel; what is empty is clear."""
        inks, rows = {None: 0}, [bytearray(w * PX) for _ in range(h * PX)]
        for (x, y), s in cells.items():
            if not (x0 <= x < x0 + w and y0 <= y < y0 + h):
                continue
            for j in range(PX):
                for i in range(PX):
                    r, g, b, a = self.icon[s][j * 15 // PX][i * 15 // PX]
                    if a:
                        rows[(y - y0) * PX + j][(x - x0) * PX + i] = inks.setdefault((r, g, b), len(inks))
        assert len(inks) <= 256, len(inks)
        return uri(png_indexed(rows, [(0, 0, 0)] + [k for k in inks if k]))

    def alone(self, s):
        """The icon of a state by itself, 15 a side."""
        inks, rows = {None: 0}, []
        for line in self.icon[s]:
            rows.append(bytes(inks.setdefault((r, g, b), len(inks)) if a else 0 for r, g, b, a in line))
        return uri(png_indexed(rows, [(0, 0, 0)] + [k for k in inks if k]))


# ---- the pieces ------------------------------------------------------------------------------------------------------
def at(x, y, w=None, h=None, item=None, inner="", cls="", n=None, more=""):
    size = (f"width:{w}px;" if w is not None else "") + (f"height:{h}px;" if h is not None else "")
    cl = f'<span class="cl">{n}</span>' if n else ""
    return f'<div class="at{" " + cls if cls else ""}"{f" data-item={chr(34)}{item}{chr(34)}" if item else ""} style="left:{x}px;top:{y}px;{size}{more}">{cl}{inner}</div>'


def tool(act, stands):
    how = stands.get(act, "")
    name = "pause" if how == "playing" else icons.of_action(act)
    return f'<span class="k-tool{" " + how if how.startswith("is-") else ""}" data-act="{act}">{ic(name)}</span>'


def strip(width, x, kinds, stands, right, field, upto=None):
    """The top strip in a window `width` wide: the program, the menus, the tools from `x` (those that end before `upto`), what stands at its right."""
    out, k = [], x
    for i, kind in enumerate(TOOLS[:kinds]):
        if i:
            if upto is None or k + 15 + 32 <= upto:
                out.append(f'<i class="k-sep at" style="left:{k + 7 - 4}px;top:8px"></i>')
            k += 19
        for act in kind:
            if upto is None or k + 32 <= upto:
                out.append(f'<span class="at" style="left:{k}px;top:6px">{tool(act, stands)}</span>')
            k += 36
    btn = f'<path d="M18,{RY // 2 + .5}h10M64.5,{RY // 2 - 4.5}h10v10h-10zM110.5,{RY // 2 - 4.5}l10,10M120.5,{RY // 2 - 4.5}l-10,10"/>'
    return at(0, 0, width, RY, cls="top k-plate k-float", inner=(
        '<span class="k-label brand">GHL</span><span class="menuw"><span class="k-menu">' + "".join(f"<span>{m}</span>" for m in MENUS) + "</span></span>"
        + "".join(out) + f'<span class="right">{field}{right}</span><svg class="winbtn" viewBox="0 0 138 {RY}" width="138" height="{RY}">{btn}</svg>'))


def find():
    return f'<span class="k-input pal" data-act="keys.palette">{ic("search")}<span class="nm" data-act="keys.palette"></span><i class="k-key"><span class="ky" data-act="keys.palette"></span></i></span>'


def rulers(width, height, left, top):
    """The window's two rulers in cells: a long tick every eight, a short one every two (ViewState::ticks at 16 pixels a cell)."""
    words, long, short = [], "", ""
    for c in range(left + left % 2, left + width // PX + 1, 2):
        x = (c - left) * PX + .5
        if c % 8:
            short += f"M{x},{RY}v4"
        else:
            long += f"M{x},{RY}v12"
            if x > 12:
                words.append(f'<text x="{x + 4}" y="{RY + 11}">{str(c).replace("-", "−")}</text>')
    for c in range(top + top % 2, top + height // PX + 1, 2):
        y = (c - top) * PX + .5
        if y <= RY + 1:
            continue
        if c % 8:
            short += f"M0,{y}h4"
        else:
            long += f"M0,{y}h12"
            if y > RY + 24:
                words.append(f'<text transform="translate(10,{y - 4}) rotate(-90)">{str(c).replace("-", "−")}</text>')
    return (f'<path class="k-g-tick" d="M0,{RY + .5}H{width}M.5,{RY}V{height}"/><path class="k-g-fine" d="{short}"/><path class="k-g-tick" d="{long}"/><g class="e-n">' + "".join(words) + "</g>")


def reticle(c, left, top, flag="", rings=True):
    """The cell cursor on cell `c`: its marks on the rulers, the cell framed, the rings about it (none over what is in hand); a state in hand on a line
    from the ring."""
    x, y = (c[0] - left) * PX, (c[1] - top) * PX
    cx, cy = x + PX // 2, y + PX // 2
    on_rulers = f'<path class="e-a" style="stroke-width:2" d="M{cx},{RY}v13M0,{cy}h13"/>'
    if not rings:
        return on_rulers, (cx, cy)
    return (on_rulers + f'<g class="k-turn"><circle class="e-a" cx="{cx}" cy="{cy}" r="24" style="stroke-dasharray:2 6"/></g>'
            f'<g class="k-turn is-back" style="--k-turn:40s"><path class="k-lead" style="stroke-width:2" d="{arc(cx, cy, 38, 20, 80)}{arc(cx, cy, 38, 200, 250)}"/>'
            f'<circle cx="{cx}" cy="{cy}" r="46" style="fill:none;stroke:var(--k-chrome2);stroke-opacity:.9;stroke-dasharray:1 9"/></g>'
            f'<rect class="e-a" x="{x - 2}" y="{y - 2}" width="{PX + 4}" height="{PX + 4}" style="stroke-width:1.5"/>{flag}'), (cx, cy)


def veil(x0, y0, x1, y1):
    """The ground under words that lie over the cells, in this box of the window: what lives there does not read through them, and over empty cells
    nothing is seen of it. (Its own layer, over the cells and under the marks.)"""
    return f'<div class="k-ground e-veil" style="clip-path:inset({y0:g}px {W - x1:g}px {H - y1:g}px {x0:g}px)"></div>'


def frame(x, y, w, h, left, top, cls, words):
    """Cells framed: a hairline just outside them, a mark of a target's at each corner, their size under the lower right one; and the veil under that."""
    x0, y0, x1, y1 = (x - left) * PX - .5, (y - top) * PX - .5, (x + w - left) * PX + .5, (y + h - top) * PX + .5
    a = 9
    corners = "".join(f"M{px + sx * a},{py - sy * 1}h{-sx * (a + 1)}v{sy * (a + 1)}" for px, py, sx, sy in ((x0, y0, 1, 1), (x1, y0, -1, 1), (x0, y1, 1, -1), (x1, y1, -1, -1)))
    return (f'<g class="{cls}"><rect class="e-wash" x="{x0}" y="{y0}" width="{x1 - x0}" height="{y1 - y0}"/><rect class="e-line" x="{x0}" y="{y0}" width="{x1 - x0}" height="{y1 - y0}"/>'
            f'<path class="e-corner" d="{corners}"/><text class="e-size" x="{x1 + 1}" y="{y1 + 15}" text-anchor="end">{words}</text></g>',
            veil(int(x1 + 1 - 7.22 * len(words)) - 3, y1 + 2.5, x1 + 3.5, y1 + 18.5))


def readout(gen, state, name, marked, about, population):
    mark = '<span class="k-mod"></span>' if marked else ""
    return (at(24, 68, item="frame.status", inner=f'<div class="k-readout k-large e-read"><b>{gen}</b><span>generation</span><small>{state}</small></div>')
            + at(28, 245, 330, cls="about", item="edit.unsaved", inner=f'<span class="k-file">{mark}{name}</span><span class="k-body">{about}</span><span class="k-cap k-dim">{population}</span>'))


def states(look, chosen, on):
    """The rule's states as a honeycomb, sixteen in a row: a cell its number and the icon the rule gives it, in a ring of its colour; state 0, which has
    none, has the eraser's. The one drawn with is full; the one the keys are on has the focus's frame."""
    out, hexa = [], "15,.5 29.5,8.8 29.5,25.2 15,33.5 .5,25.2 .5,8.8"
    for s in range(32):
        r, k = divmod(s, 16)
        x, y = k * 30 + (r % 2) * 15, r * 26
        pic = f'<image href="{look.alone(s)}" x="7.5" y="5" width="15" height="15"/>' if s else f'<g transform="translate(9,7) scale(.5)" class="e-ic"><use href="#i-eraser" width="24" height="24"/></g>'
        ring = look.css(s) if s else "var(--c-ink3)"
        full = f'<polygon points="15,3.4 27,10.3 27,23.7 15,30.6 3,23.7 3,10.3" style="fill:{ring};fill-opacity:.3"/>' if s == chosen else ""
        keys = '<polygon points="15,-2 31.5,7.4 31.5,26.6 15,36 -1.5,26.6 -1.5,7.4" class="e-a" style="stroke-width:1.5"/>' if s == on else ""
        out.append(f'<g transform="translate({x},{y})"><polygon points="{hexa}" style="fill:none;stroke:{ring};stroke-opacity:{1 if s in (chosen, on) else .55}"/>{full}{pic}'
                   f'<text x="15" y="28.5" text-anchor="middle"{" class=" + chr(34) + "is-on" + chr(34) if s in (chosen, on) else ""}>{s}</text>{keys}</g>')
    return f'<svg class="e-comb" width="495" height="60" viewBox="0 0 495 60">{"".join(out)}</svg>'


STYLE = '''<style>
/* The drawings of editing (ui/tools/mock_edit.py): a window of 1760 x 990 in the kit's classes, and the top of one of 2560. What follows only places
   the pieces, and says how the marks over the cells are drawn: hairlines, as the reticle's. */
.editfig{position:relative;container-type:inline-size;aspect-ratio:1760/990;overflow:hidden;background:#000} .editfig.is-top{aspect-ratio:1700/330}
.app.editfig>.win{position:absolute;left:0;top:0;width:1760px;height:990px;border-radius:0;overflow:hidden;transform-origin:0 0;--z:tan(atan2(100cqw,1760px));scale:var(--z)}
.app.editfig.is-top>.win{width:1700px;height:330px;--z:tan(atan2(100cqw,1700px))} .editfig.is-top .win>.e-all{position:absolute;left:-860px;top:0;width:2560px;height:1440px}
.app.editfig [data-b]{opacity:1}
.editfig .cl{position:absolute;left:0;top:0;z-index:5;transform-origin:0 0;scale:calc(1 / var(--z));translate:calc(-7px / var(--z)) calc(-7px / var(--z))}
.editfig .nm::before{content:attr(data-tip)} .editfig .ky::before{content:attr(data-key)} .editfig .ky{font:inherit;font-size:var(--k-t-cap)}
html.marks .app.editfig .nm,html.marks .app.editfig .ky{outline:0}
.editfig .top .k-sep{height:28px} .editfig .e-lattice{position:absolute;inset:0;--l:color-mix(in srgb,var(--c-line) 36%,transparent);--m:color-mix(in srgb,var(--c-line) 38%,transparent);
  background:repeating-linear-gradient(90deg,var(--m) 0 1px,transparent 1px 160px) var(--x) 0,repeating-linear-gradient(var(--m) 0 1px,transparent 1px 160px) 0 var(--y),repeating-linear-gradient(90deg,var(--l) 0 1px,transparent 1px 16px),repeating-linear-gradient(var(--l) 0 1px,transparent 1px 16px);background-size:160px 160px,160px 160px,16px 16px,16px 16px}
.editfig svg.lay{overflow:visible} .editfig .e-n text{font:600 9px var(--c-font);fill:var(--c-ink3)}
.editfig .e-a{fill:none;stroke:var(--c-accent)} .editfig .e-a1{fill:none;stroke:var(--c-accent);stroke-width:1}
/* what is selected in the focus's colour, what is in hand and not set down yet in the warm one, dashed */
.editfig .is-sel{--e:var(--c-accent)} .editfig .is-hand{--e:var(--c-hot)}
.editfig .e-wash{fill:var(--e);fill-opacity:.07} .editfig .e-line{fill:none;stroke:var(--e);stroke-opacity:.8} .editfig .is-hand .e-line{stroke-dasharray:4 4} .editfig .e-corner{fill:none;stroke:var(--e);stroke-width:2}
.editfig .e-veil{position:absolute;inset:0;opacity:.82} .editfig .e-size{font:400 13px var(--c-num);fill:var(--e)} .editfig .e-flag{font:400 15px var(--c-num);fill:var(--c-ink)}
.editfig .e-read{width:330px;height:169px;box-sizing:border-box;align-content:start} .editfig .e-read>small{white-space:nowrap} .editfig .e-st{display:inline-block;width:8px;height:8px;margin:0 1px 0 2px;background:var(--st);vertical-align:-.5px} .editfig .e-read>small>b{font:400 11px/1 var(--c-num);color:var(--c-ink)} .editfig .e-read>small>i{font-style:normal;color:var(--c-hot)}
.editfig .k-file>.k-mod{margin:0 7px 0 1px;vertical-align:1px} .editfig .right .k-file{display:inline-flex;align-items:center}
/* the rule's states, dropped from the palette's field: the list's own plate and bus, a tap a row of the honeycomb */
.editfig .e-pick{--tail:63px} .editfig .e-pick>.e-row{display:block;height:74px;padding:4px 0 10px 40px} .editfig .e-pick>.e-row::before,.editfig .e-pick>.e-row::after{display:none}
.editfig .e-taps{position:absolute;left:11px;top:0;width:30px;height:74px;fill:none;stroke:var(--k-chrome2);stroke-opacity:.65;overflow:visible} .editfig .e-comb{overflow:visible} .editfig .e-comb text{font:400 9px var(--c-num);fill:var(--c-ink3)} .editfig .e-comb text.is-on{fill:var(--c-ink)} .editfig .e-ic{color:var(--c-ink2)}
.editfig .e-comb image{image-rendering:pixelated}
.editfig .e-ask{filter:drop-shadow(0 14px 30px #000)} .editfig .e-ask .k-btn>.k-key{margin-left:2px}
figure.mock.whole:target .editfig{width:min(100vw,177.78vh)} figure.mock.whole:target .editfig.is-top{width:100vw}
</style>'''


def figure(fid, inner, caption, keys, cls=""):
    key = "".join(f'<li><span class="cl">{i}</span><span>{t}</span></li>' for i, t in enumerate(keys, 1))
    return (f'<figure class="mock whole" id="{fid}">\n<div class="app editfig{cls}">\n<div class="win k-ground">{kit.numbers(inner)}</div>\n</div>\n'
            f'<a class="whole-close" href="#s-edit">Back to the document</a>\n'
            f'<figcaption>{caption} <a href="#{fid}">This link</a> shows it at the size of the browser\'s window.</figcaption>\n<ul class="clkey">{key}</ul>\n</figure>')


def badge(*items):
    return "(" + ", ".join(f'<span data-badge="{i}"></span>' for i in items) + ")"


def cells_layer(look, cells, left, top, w, h):
    """The universe: its lattice, every tenth line of it heavier, and the cells."""
    nw, nh = w // PX + 1, h // PX + 1
    return f'<div class="e-lattice" style="--x:{-left % 10 * PX}px;--y:{-top % 10 * PX}px"></div><img class="cells" alt="" src="{look.png(cells, left, top, nw, nh)}" style="left:0;top:0;width:{nw * PX}px;height:{nh * PX}px">'


def box_of(cells):
    xs, ys = [c[0] for c in cells], [c[1] for c in cells]
    return max(xs) - min(xs) + 1, max(ys) - min(ys) + 1


def main():
    look, tau = Look(), turning()
    part = piece(rle(SHEET), *PART)
    assert part[(PART[2] - 1, 9)] == 25, "the part's way out is its last confluent cell"
    lead = [(PART[2] + i, 9) for i in range(13)]          # the wire drawn from its way out
    here = dict(part)
    here.update({c: 9 for c in lead})
    end = lead[-1]

    def about(cells):
        w, h = box_of(cells)
        return f"{w} × {h} cells · {RULE}, 32 states", f"population {len(cells):,} · {PX} pixels a cell"

    # 1. drawing: the stroke's last cell is under the cursor, the way down is being chosen
    x, y = (end[0] - LEFT) * PX, (end[1] - TOP) * PX
    cx, cy = x + 8, y + 8
    flag = (f'<path class="e-a1" d="M{cx + 17},{cy + 17}L{cx + 44},{cy + 44}h10"/><image href="{look.alone(9)}" x="{cx + 58}" y="{cy + 36}" width="15" height="15" style="image-rendering:pixelated"/>'
            f'<text class="e-flag" x="{cx + 78}" y="{cy + 49}">9</text>')
    marks, _ = reticle(end, LEFT, TOP, flag)
    say, pop = about(here)
    field = f'<span class="k-input k-focus e-f" style="width:380px;box-sizing:border-box;gap:10px">{ic("search")}<span>12<i class="k-caret"></i></span></span>'
    pick = ('<div class="k-list is-palette e-pick" style="width:580px"><header><b>Choose the state to draw</b><span>its number, a part of its name, or the arrows</span></header>'
            '<div class="e-row"><svg class="e-taps" viewBox="0 0 30 74"><path d="M0,21.5H24M0,47.5H39"/></svg>' + states(look, 9, 12) + "</div>"
            '<footer><span>state 12 of 32</span><span><i class="k-key">← ↑ ↓ →</i> choose</span><span><i class="k-key">Enter</i> draw with it</span><span><i class="k-key">Esc</i> close</span></footer></div>')
    stands = {"run.play": "", "edit.draw": "is-on", "edit.copy": "is-off", "edit.redo": "is-off", "view.cursor": "is-on"}
    one = (cells_layer(look, here, LEFT, TOP, W, H) + veil(cx + 55, cy + 34, cx + 90, cy + 53)
           + f'<svg class="lay" viewBox="0 0 {W} {H}">{rulers(W, H, LEFT, TOP)}{marks}</svg>'
           + strip(W, TOOLS_X, 3, stands, "", field, upto=1218)
           + at(1172, RY, 580, item="edit.state", inner=pick, n=3)
           + readout(0, f'<i>draw</i> <span class="e-st" style="--st:{look.css(9)}"></span> <b>9</b> · edits the start', "untitled", True, say, pop)
           + at(x - 60, y - 60, 130, 130, item="edit.draw", n=2) + at(24, 190, 330, 20, item="edit.start", n=1))
    fig1 = figure("mock-edit-draw", one,
                  f'<b>Drawing.</b> {badge("edit.draw", "edit.state")} A new universe under {RULE}, a part of Hutton32-Computer\'s sheet set down in it, and a wire of {len(lead)} cells drawn from its way out '
                  f'in one stroke; the state for the way down is being chosen.',
                  ["The state line names the mode, with the colour and the number of the state in hand, and says what an edit made now belongs to: <em>the start</em>, which a rewind brings back, or <em>this run</em> " + badge("edit.start"),
                   "The cell cursor at the end of the stroke, with the state in hand on a line from its ring: the icon the rule's file gives it, and its number. While a tool is in hand the word of 32 cells is not framed: what is worked on is a cell",
                   "The rule's states, under the palette's field: a cell of the honeycomb each, in its colour, with its icon where the rule has icons and its name at the foot where it has names. The one drawn with is full, the one the keys are on framed; state 0 erases " + badge("edit.state")])

    # 2. a piece selected, its copy turned and in hand
    px, py, pw, ph = PIECE
    copy = turned(piece(here, *PIECE), ph, tau)
    down = {(end[0] + 1, 9): 12, **{(end[0] + 1, 10 + i): 12 for i in range(3)}}
    here2 = {**here, **down}
    here2[end] = 9
    hand = (end[0] + 4, 3)
    say2, pop2 = about(here2)
    marks2, _ = reticle(hand, LEFT, TOP, rings=False)
    ghost = (f'<img class="cells" alt="" src="{look.png(copy, 0, 0, ph, pw)}" style="left:{(hand[0] - LEFT) * PX}px;top:{(hand[1] - TOP) * PX}px;width:{ph * PX}px;height:{pw * PX}px">')
    (sel, under), (own, under2) = frame(px, py, pw, ph, LEFT, TOP, "is-sel", f"{pw} × {ph}"), frame(hand[0], hand[1], ph, pw, LEFT, TOP, "is-hand", f"{ph} × {pw}")
    svg2 = rulers(W, H, LEFT, TOP) + sel + own + marks2
    stands2 = {"edit.paste": "is-on", "edit.redo": "is-off", "view.cursor": "is-on"}
    two = (cells_layer(look, here2, LEFT, TOP, W, H) + ghost + under + under2 + f'<svg class="lay" viewBox="0 0 {W} {H}">{svg2}</svg>'
           + strip(W, TOOLS_X, 3, stands2, "", find())
           + readout(0, f'<i>paste</i> <b>{ph} × {pw}</b> · edits the start', "untitled", True, say2, pop2)
           + at((px - LEFT) * PX - 4, (py - TOP) * PX - 4, pw * PX + 8, ph * PX + 8, item="edit.select", n=1)
           + at((hand[0] - LEFT) * PX - 4, (hand[1] - TOP) * PX - 4, ph * PX + 8, pw * PX + 8, item="edit.paste", n=2))
    fig2 = figure("mock-edit-paste", two,
                  f'<b>Selecting, turning, pasting.</b> {badge("edit.select", "edit.copy", "edit.turn", "edit.paste")} A piece of {pw} × {ph} cells selected and copied; its copy is in hand, turned a quarter to the right, '
                  f'its corner at the cursor.',
                  [f"The selection: a hairline just outside its cells, a target's mark at each corner, its size in cells under the lower right one, all in the focus's colour {badge('edit.select')}",
                   f"What is in hand and not set down yet, in the warm colour, its line dashed: the arrows move it, <kbd>Enter</kbd> sets it down, <kbd>Esc</kbd> drops it. It was turned with <kbd>R</kbd>, and its states with it: an arrow to the right has become one down {badge('edit.paste', 'edit.turn')}"])

    # 3. the question, in the main window's upper part
    left3, top3 = -100, -6
    here3 = put(here2, hand, copy)
    say3, pop3 = about(here3)
    ask = (f'<div class="k-drop"><div class="k-ask">{hexa("floppy-disk")}<b>rendezvous.rle has edits not saved</b><p><b>4 edits,</b> the last at generation 0. Opening squares.rle lets go of them.</p>'
           '<span><span class="k-btn is-main">Save<i class="k-key">S</i></span><span class="k-btn">Discard<i class="k-key">D</i></span><span class="k-btn is-quiet">Stay<i class="k-key">Esc</i></span></span></div></div>')
    stands3 = {"edit.redo": "is-off", "edit.copy": "is-off"}
    three = ('<div class="e-all">' + cells_layer(look, here3, left3, top3, 2560, 340) + f'<svg class="lay" viewBox="0 0 2560 1440" style="width:2560px;height:1440px">{rulers(2560, 340, left3, top3)}</svg>'
             + strip(2560, 893, 4, stands3, '<span class="k-file" data-item="edit.unsaved"><span class="k-mod"></span>rendezvous.rle</span>', find())
             + at(1050, RY, 460, cls="e-ask", item="edit.unsaved", inner=ask, n=1) + at(2300, 12, 110, 20, item="edit.unsaved", n=2) + "</div>")
    fig3 = figure("mock-edit-ask", three,
                  f'<b>Before edits are lost.</b> {badge("edit.unsaved")} The upper part of the main window: another pattern was opened while this one had edits not saved.',
                  ["The question, let down from the strip where messages are: which file, how many edits, what would let go of them. One key answers it, and until then the universe goes on under it",
                   "The file's name, marked for as long as the pattern has edits not saved: the warm mark a changed setting has"], cls=" is-top")

    block = BEGIN + "\n" + STYLE + "\n" + fig1 + "\n" + fig2 + "\n" + fig3 + "\n" + END
    s = open(SPEC, encoding="utf-8", newline="").read()
    crlf = "\r\n" in s
    if crlf:
        s = s.replace("\r\n", "\n")
    if BEGIN not in s:
        mark = "<h3>What a person can do here</h3>\n<div data-items-of=\"edit\"></div>\n"
        assert s.count(mark) == 1, "the section's list of items"
        s = s.replace(mark, BEGIN + "\n" + END + "\n" + mark)
    s = s[:s.index(BEGIN)] + block + s[s.index(END) + len(END):]
    open(SPEC, "w", encoding="utf-8", newline="").write(s.replace("\n", "\r\n") if crlf else s)
    print(f"spec.html: editing, {len(block):,} bytes; the part {box_of(part)}, {len(part)} cells; the piece {len(piece(here, *PIECE))} cells")


def hexa(name):
    """A mark in a cell of the honeycomb, as the kit's questions have one (controls_rest.py)."""
    return ('<span class="k-hex"><svg viewBox="0 0 46 52"><path d="M23,1L45,13.6V38.4L23,51L1,38.4V13.6z"/>'
            f'<path d="M23,5.5L41,15.8V36.2L23,46.5L5,36.2V15.8z" stroke-opacity=".35"/></svg>{ic(name)}</span>')


if __name__ == "__main__":
    main()
