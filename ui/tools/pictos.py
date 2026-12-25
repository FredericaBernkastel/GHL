"""The lamps of the console: a pictogram for every visual, every overlay and every panel of the specification.

    python ui/tools/pictos.py        # checks the table against the registry of ui/spec.html and prints its size

An overlay's pictogram is its action's icon (ui/tools/icons.py). A visual has no action of its own and no icon in
the two sets says "a memo table, slot by slot", so a visual's pictogram is drawn here, in the icons' manner: a grid
of 24, a line of one and a half with round ends, a few filled points. A pictogram is a small picture of what the
visual draws, not a measurement. A lamp wears the colour of what its visual reads: an engine's colour, the rule's,
the results'. A panel's pictogram is the icon of its head (the program's, ui/src/board.rs), in the chrome's own blue.

ui/tools/kit.py shows the lamp as a piece and makes each family's light; ui/tools/mock_main.py lays the console.
"""
import functools
import json
import math
import os
import re
import urllib.parse

import icons

HERE = os.path.dirname(os.path.abspath(__file__))
SPEC = os.path.normpath(os.path.join(HERE, "..", "spec.html"))

# a family: its class in the kit, the token of its colour
FAMILIES = (("rule", "--c-cool"), ("memo", "--c-eng-recursion"), ("tiles", "--c-eng-tiles"), ("events", "--c-eng-events"),
            ("gpu", "--c-eng-gpu"), ("race", "--c-holo"), ("results", "--c-glow"), ("panel", "--c-holo2"))
AXES = "M4 4V20H21"


def p(d, more=""):
    return f'<path d="{d}"{more}/>'


def dot(x, y, r=1.3):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="#fff" stroke="none"/>'


def box(x, y, w, h, full=False):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}"' + (' fill="#fff" stroke="none"/>' if full else "/>")


def dots(*xy, r=1.3):
    return "".join(dot(x, y, r) for x, y in xy)


# id of the item: (family, the drawing)
VISUALS = (
    # ---- the rule as a circuit ----
    ("visrule.network", "rule", p("M4 6H9M4 12H9M4 18H9M9 6L15 9M9 12L15 9M9 12L15 15M9 18L15 15M15 9L20 12M15 15L20 12") + dots((4, 6), (4, 12), (4, 18), (15, 9), (15, 15), (20, 12))),
    ("visrule.word", "rule", "".join(box(x, 3, 3, 3, True) for x in (2.5, 6.5, 10.5, 14.5, 18.5)) + p("M4 8.5V12L12 18M12 8.5V18M20 8.5V12L12 18") + dot(12, 19.5, 2)),
    ("visrule.cells", "rule", "".join(box(x, y, 3, 3) for y in (4, 17) for x in (3, 8, 13, 18)) + "".join(box(x, 10.5, 3, 3, True) for x in (3, 8, 13, 18))),
    ("visrule.paths", "rule", p("M3 12H7L12 6H21M7 12L12 18H21M12 6L16 10H21M12 18L16 14H21") + dot(3, 12)),
    ("visrule.table", "rule", box(3, 4, 18, 16) + p("M3 9.3H21M3 14.7H21M9 4V20M15 4V20") + box(10, 10.3, 4, 3.4, True)),
    ("visrule.rows", "rule", p("M3 4.5H8M10.5 4.5H21M3 8.5H13M15.5 8.5H21M3 12.5H5.5M8 12.5H17M3 16.5H11M13.5 16.5H21M3 20.5H16")),
    ("visrule.cost", "rule", p(AXES) + p("M6 17C10 16 13 9 20 7") + p("M6 8C11 8 14 12 20 16")),
    ("visrule.transitions", "rule", "".join(box(3, y, 4, 4) + p(f"M9.5 {y + 2}H15.5M13.8 {y + .5}L15.5 {y + 2}L13.8 {y + 3.5}") + box(17.5, y, 4, 4, True) for y in (3, 10, 17))),
    ("visrule.compile", "rule", p(AXES) + p("M6 7H10V11H14V15H18V17.5H21")),
    ("visrule.share", "rule", p("M4.5 12L20 5", ' stroke-width=".7"') + p("M4.5 12H20", ' stroke-width="3"') + p("M4.5 12L20 19", ' stroke-width="1.5"') + dot(4.5, 12, 2)),
    ("visrule.planes", "rule", "".join(box(3 + 3.8 * i, 3.5 + 4.6 * k, 2.6, 2.6, True) for k, row in enumerate(("10110", "01101", "11010", "00111")) for i, c in enumerate(row) if c == "1")
     + p("M3 7.6H21M3 12.2H21M3 16.8H21M3 21.4H21", ' stroke-width=".6"')),
    ("visrule.gate", "rule", p("M7 6H12A6 6 0 0 1 12 18H7Z") + p("M2.5 9H7M2.5 15H7M18 12H21.5") + dot(12, 12, 1.6)),
    # ---- the recursion's memo ----
    ("vismemo.tree", "memo", box(3, 3, 18, 18) + p("M12 3V21M3 12H21M16.5 3V12M12 7.5H21")),
    ("vismemo.computed", "memo", "".join(box(3 + 6.5 * i, 3 + 6.5 * j, 5, 5, (i, j) in ((1, 0), (2, 1), (0, 2))) for i in range(3) for j in range(3))),
    ("vismemo.node", "memo", box(2.5, 7, 9, 10) + p("M7 7V17M2.5 12H11.5M13.5 12H17.5M15.8 10.3L17.5 12L15.8 13.7") + box(19, 10, 3, 4, True)),
    ("vismemo.table", "memo", "".join(box(3 + 4 * i, 4.5 + 4.2 * j, 2.6, 2.6, True) if (i + 2 * j) % 3 == 0 else dot(4.3 + 4 * i, 5.8 + 4.2 * j, .7) for i in range(5) for j in range(4))),
    ("vismemo.floor", "memo", p("M2 20H22") + box(4, 13, 4.5, 7) + box(10.5, 8, 4.5, 12) + box(17, 15, 3.5, 5)),
    ("vismemo.learning", "memo", p(AXES) + p("M6 6C8 15 13 18 20 18.5")),
    ("vismemo.waves", "memo", p("M4 19A15 15 0 0 1 19 4M4 13.5A9.5 9.5 0 0 1 13.5 4M4 8.5A4.5 4.5 0 0 1 8.5 4") + dot(4.5, 4.5, 1.4)),
    # ---- the engines at work ----
    ("viseng.cone", "gpu", p("M12 4L4 20H20Z") + p("M8.5 11H15.5M6.3 15.5H17.7")),
    ("viseng.epoch", "gpu", box(3, 3, 18, 18) + p("M9 3V21M15 3V21M3 9H21M3 15H21") + dots((6, 6), (12, 6), (12, 12), (18, 12), (18, 18), r=1.5)),
    ("viseng.lanes", "gpu", p("M5 3V21M9.7 3V21M14.3 3V21M19 3V21") + dots((5, 7), (9.7, 11), (14.3, 15), (19, 19), r=1.6)),
    ("viseng.machine", "gpu", box(3, 4, 7, 6) + box(14, 4, 7, 6) + box(8.5, 14, 7, 6) + p("M10 7H14M6.5 10V17H8.5M17.5 10V17H15.5")),
    ("viseng.cost", "gpu", p(AXES) + p("M6 17L11 14L15 10L20 6") + p("M6 9.5H13", ' stroke-dasharray="2 2.5"')),
    ("viseng.selection", "tiles", box(3, 15, 5, 5) + box(11, 3, 10, 10) + p("M3 15L11 3M8 20L21 13", ' stroke-dasharray="2 2.5"')),
    ("viseng.strips", "tiles", box(3, 3.5, 18, 3, True) + p("M3 10H21M3 13.5H21") + box(3, 16.5, 18, 3, True) + p("M3 21.5H21", ' stroke-width=".6"')),
    ("viseng.work", "tiles", p("M12 21C12 14 5 12 5 6M12 21C12 14 10 10 10 4M12 21C12 14 15 11 16 7M12 21C12 15 19 13 20 9") + dots((5, 6), (10, 4), (16, 7), (20, 9), (12, 21))),
    ("viseng.events", "events", p("M4 20V14H9V9H14V5H18.5") + dot(19.5, 5, 2)),
    ("viseng.film", "race", box(2.5, 7, 5.5, 10) + box(9.3, 7, 5.5, 10) + box(16, 7, 5.5, 10) + dots((4, 4), (8, 4), (12, 4), (16, 4), (20, 4), (4, 20), (8, 20), (12, 20), (16, 20), (20, 20), r=.8)),
    ("viseng.lengths", "race", p(AXES) + p("M6 8L20 16M6 16L20 8M6 12.5H20")),
    ("viseng.holder", "race", box(3, 8, 7, 6, True) + box(10.8, 8, 4, 6) + box(15.6, 8, 5.4, 6, True) + p("M3 18.5H21M3 17.5V19.5M12 17.5V19.5M21 17.5V19.5")),
    ("viseng.race", "race", p("M4 3.5V20.5") + box(4, 5.5, 11, 3, True) + box(4, 10.5, 16, 3, True) + box(4, 15.5, 7, 3, True)),
    # ---- the floor and the results ----
    ("visres.universes", "results", box(3, 9, 10, 10) + p("M7 9V6H17V16H13M11 6V3H21V13H17")),
    ("visres.floor", "results", p("M3 14H21", ' stroke-dasharray="2 2.5"') + box(5, 8, 3, 12, True) + box(10.5, 11, 3, 9, True) + box(16, 5, 3, 15, True)),
    ("visres.suite", "results", p("M7 6H17M9 12H19M5 18H13") + dots((7, 6), (17, 6), (9, 12), (19, 12), (5, 18), (13, 18), r=1.6)),
    ("visres.xl-ratio", "results", p("M3 17H21") + dots((5, 13), (7.5, 8), (10, 11), (12, 5), (14.5, 9), (17, 12), (19, 7), (9, 20), r=1.2)),
    ("visres.xl-rate", "results", p(AXES) + dots((7, 17), (9.5, 14), (11, 16), (13, 11), (15.5, 12), (17, 8), (19.5, 6), r=1.2)),
    ("visres.here", "results", dots((5, 16), (8, 9), (17, 6), (19, 15), (11, 19), r=1.2) + dot(13, 12, 1.5) + '<circle cx="13" cy="12" r="4.5"/>'),
    ("visres.again", "results", '<circle cx="12" cy="13.5" r="7.5"/>' + p("M12 13.5V9.5M10 3H14M12 3V6")),
)

# the dial's circuit (ui/tools/mock_main.py): a pictogram for each engine a run can be held on (`Session::engines`, in
# its order), in the colour of where it runs, and for the two sources that say how the engines are chosen. A pictogram
# says how the engine computes (a quadtree, plain cells, a tile at a time); the GPU's wear a chip's legs round it.
CHIP = box(5, 5, 14, 14) + p("M9 2V5M12 2V5M15 2V5M9 19V22M12 19V22M15 19V22M2 9H5M2 12H5M2 15H5M19 9H22M19 12H22M19 15H22")
QUAD = "M12 3V21M3 12H21M16.5 3V12M12 7.5H21"
GLIDER = "".join(box(4.25 + 6 * c, 4.25 + 6 * r, 3.5, 3.5, True) for c, r in ((1, 0), (2, 1), (0, 2), (1, 2), (2, 2)))
RACE = p("M4 3.5V20.5") + box(4, 5.5, 11, 3, True) + box(4, 10.5, 16, 3, True) + box(4, 15.5, 7, 3, True)
# (what it stands for, its family, the drawing, and where the first draft, a core map, had it in a flower of seven)
CORE = (
    ("host", "memo", box(3, 3, 18, 18) + p(QUAD), (0, 1)),
    ("host-cells", "tiles", box(3, 3, 18, 18) + p("M9 3V21M15 3V21M3 9H21M3 15H21") + GLIDER, (0, 2)),
    ("gpu-plain", "gpu", CHIP + p("M5 9.7H19M5 14.3H19M9.7 5V19M14.3 5V19"), (1, 2)),
    ("gpu-shared-tile", "gpu", CHIP + box(8.5, 8.5, 7, 7, True), (2, 2)),
    ("gpu-memo", "gpu", CHIP + p("M12 5V19M5 12H19M15.5 5V12M12 8.5H19"), (2, 1)),
    ("pin", "race", None, (1, 0)),           # the action's icon: a run held on one engine
    ("race", "race", RACE, (1, 1)),          # the visual of the races' own
)

# an overlay: its action (whose icon it wears), its family
OVERLAYS = (("overlay.bbox", "results"), ("overlay.tiles", "tiles"), ("overlay.events", "events"), ("overlay.nodes", "memo"),
            ("overlay.gpu", "gpu"), ("overlay.outcomes", "memo"), ("overlay.changed", "results"))
# the panels that are no visual's, as the program names them (`PanelId`), each with the action that opens and closes it
# or, where it has none, the item it is read by. (The console has no lamp in itself; the Rules window and the settings'
# are opened over the board for a while, by their commands.)
PANELS = (("Readout", "frame.status"), ("Dial", "probe.dial"), ("Boards", "vis.boards"), ("Drawer", "frame.left"), ("Frames", "probe.frames"),
          ("Engines", "probe.hud"), ("Probe", "probe.cell"), ("Log", "probe.log"))
# those of them that are open in the drawings: every one the board as shipped has (mock_main.py checks it)
PANELS_OPEN = {key for name, key in PANELS if name != "Log"}

# the console's groups, overlays first: an area of the registry, its letter in the map below, its name in one word,
# and how many cells the name takes (two hold a word of 40 pixels, as far from the pictogram after it as two pictograms
# are from each other)
GROUPS = (("overlay", "U", "Universe", 3), ("visrule", "R", "Rule", 2), ("vismemo", "M", "Memo", 2),
          ("viseng", "E", "Engines", 2), ("visres", "X", "Results", 3), ("panel", "P", "Panels", 3))
# The console is a honeycomb, every other row half a cell in, with a region of touching cells for each group ('.' is
# no cell). A group's name lies in the first run of cells of its region that holds it; its lamps fill the rest, row by
# row. The map is drawn by hand for the lamps there are: a group that gains or loses a lamp no longer fills its
# region, and hive() says so. The regions lie in bands of two rows, two side by side in each, so that moved off each
# other (spread) they stand in two straight columns.
HIVE = ("UUUUURRRRRRR",
        "UUUUURRRRRRR",
        "MMMMMEEEEEEE",
        "MMMMEEEEEEEE",
        "XXXXXPPPPPP.",
        "XXXXXPPPPP..")
LAMP = 20                    # a lamp is this square, in the middle of its cell
DX, DY = 22, 20              # a cell's step across and down
HEX_A, HEX_B = 13.3, 6.7     # a cell's outline: its points this far above and below its middle, its sides this far (a + b = DY)
OUT = 3                      # an island's hairline runs this far outside its cells' edge: a lamp's square stays inside it
CLEAR = 3                    # a pictogram stands this far or more off any hairline (audit)
GAP = 6                      # and the islands' hairlines stand this far apart: each island is moved off the others (spread)
# what cannot be shown at all for a rule with a gate network, as the drawings' Hutton32 has: the events, which step only
# rules without one (the overlay of the cells they evaluate next, and the visual of their work)
NO_NETWORK_OFF = ("overlay.events", "viseng.events")


def mask(inner):
    svg = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">'
           + inner + "</svg>")
    return "url('data:image/svg+xml," + urllib.parse.quote(svg, safe=" =/:,.-") + "')"


def registry():
    s = open(SPEC, encoding="utf-8").read()
    reg = json.loads(re.search(r'<script[^>]*id="spec-registry"[^>]*>(.*?)</script>', s, flags=re.S).group(1))
    return reg


@functools.lru_cache(maxsize=None)
def panel_icons():
    """The icon of every panel's head, by the panel's name in the program (ui/src/board.rs, `PanelId::icon`)."""
    s = open(os.path.join(HERE, "..", "src", "board.rs"), encoding="utf-8").read()
    body = s[s.index("pub fn icon(self)"):]
    return dict(re.findall(r'PanelId::(\w+) => "([a-z0-9-]+)"', body[:body.index("\n  }")]))


def lamps():
    """Every lamp, in the console's order: (area, item, action or None, family, mask)."""
    reg = registry()
    items = {i["id"]: i for i in reg["items"]}
    acts = {k["action"]: k for k in reg["keys"]}
    out = []
    for act, fam in OVERLAYS:
        k = acts[act]
        assert k["item"] == act and act in items, act
        out.append(("overlay", act, act, fam, mask(icons.shapes(k["icon"], icons.L))))
    for item, fam, drawing in VISUALS:
        assert item in items, f"no item {item}"
        out.append((item.split(".")[0], item, None, fam, mask(drawing)))
    sets = {name: where for _, name, where, _, _ in icons.rows()}
    for name, key in PANELS:
        assert key in acts or key in items, key
        icon = panel_icons()[name]
        out.append(("panel", key, key if key in acts else None, "panel", mask(icons.shapes(icon, sets[icon]))))
    assert len({o[1] for o in out}) == len(out)
    # every visual of the catalogue has a lamp: the items of the four areas of visuals, but for the three that are
    # not visuals (a control of all of them, a capability, an action on a case, a panel matching the drawing)
    want = {i for i, v in items.items() if i.split(".")[0] in ("visrule", "vismemo", "viseng", "visres") and v["state"] != "cut"} - {"vismemo.level", "vismemo.elsewhere", "visres.case", "visrule.drawn"}
    have = {o[1] for o in out if o[0] not in ("overlay", "panel")}
    assert want == have, (sorted(want - have), sorted(have - want))
    return out, {a["id"]: a["name"] for a in reg["areas"]}


def lamp(item, act, fam, m, on=False, more="", place="", off=False):
    """A lamp; `off`: its thing cannot be shown for this universe at all, and the lamp is disabled. A panel's says which."""
    bind = f' data-act="{act}"' if act else f' data-item="{item}"'
    if fam == "panel":
        bind += f' data-panel="{next(n for n, k in PANELS if k == item)}"'
    state = " is-disabled" if off else (" is-on" if on else "")
    return f'<i class="k-lamp is-{fam}{state}"{bind}{more} style="{place}--p:{m}"></i>'


def neighbours(r, c):
    """The six cells round a cell of the honeycomb, with the two ends of the side each lies across (from the
    cell's middle). Odd rows stand half a cell to the right."""
    k = r % 2
    h = DX / 2
    return (((r, c + 1), (h, -HEX_B), (h, HEX_B)), ((r, c - 1), (-h, -HEX_B), (-h, HEX_B)),
            ((r - 1, c - 1 + k), (0, -HEX_A), (-h, -HEX_B)), ((r - 1, c + k), (0, -HEX_A), (h, -HEX_B)),
            ((r + 1, c - 1 + k), (0, HEX_A), (-h, HEX_B)), ((r + 1, c + k), (0, HEX_A), (h, HEX_B)))


def island(cells, off=(0, 0)):
    """The outline of a region of cells, drawn OUT outside its edge, moved by `off`: the path of every closed line round
    the region."""
    def centre(r, c):
        return c * DX + (DX // 2 if r % 2 else 0) + DX / 2, r * DY + DY / 2

    def key(x, y):
        return round(x * 10), round(y * 10)
    # the sides at the region's edge, each with the unit normal that points into its cell
    sides, ends = [], {}
    for r, c in cells:
        cx, cy = centre(r, c)
        for n, (ax, ay), (bx, by) in neighbours(r, c):
            if n in cells:
                continue
            nx, ny = by - ay, ax - bx
            if nx * (ax + bx) + ny * (ay + by) > 0:
                nx, ny = -nx, -ny
            d = math.hypot(nx, ny)
            a, b = (cx + ax, cy + ay), (cx + bx, cy + by)
            sides.append((a, b, (nx / d, ny / d)))
            for p in (a, b):
                ends.setdefault(key(*p), []).append(len(sides) - 1)
    assert all(len(v) == 2 for v in ends.values()), "a corner of the outline has two sides"
    path, left = "", set(range(len(sides)))
    while left:
        i = min(left)
        a, b, _ = sides[i]
        start, at_, loop = key(*a), b, [i]
        left.discard(i)
        while key(*at_) != start:
            j = next(j for j in ends[key(*at_)] if j in left)
            left.discard(j)
            loop.append(j)
            a, b, _ = sides[j]
            at_ = b if key(*a) == key(*at_) else a
        # a corner moves out along both its sides' normals: the mitre of two lines each OUT out
        pts = []
        for k, j in enumerate(loop):
            i = loop[k - 1]
            (v,) = {key(*p) for p in sides[i][:2]} & {key(*p) for p in sides[j][:2]}
            (n1x, n1y), (n2x, n2y) = sides[i][2], sides[j][2]
            f = -OUT / (1 + n1x * n2x + n1y * n2y)
            pts.append(f"{v[0] / 10 + f * (n1x + n2x) + off[0]:.1f},{v[1] / 10 + f * (n1y + n2y) + off[1]:.1f}")
        path += "M" + "L".join(pts) + "Z"
    return path


def side_normal(a, b):
    """The unit normal of a cell's side from `a` to `b` (both from the cell's middle), pointing out, and how far the
    side stands from the middle along it."""
    nx, ny = b[1] - a[1], a[0] - b[0]
    if nx * (a[0] + b[0]) + ny * (a[1] + b[1]) < 0:
        nx, ny = -nx, -ny
    d = math.hypot(nx, ny)
    nx, ny = nx / d, ny / d
    return (nx, ny), a[0] * nx + a[1] * ny


@functools.lru_cache(maxsize=None)
def spread_of(hive_map, out, gap):
    """spread() of a map, kept: the hive is drawn many times over."""
    rows, cols = len(hive_map), len(hive_map[0])
    return spread({g[1]: [(r, c) for r in range(rows) for c in range(cols) if hive_map[r][c] == g[1]] for g in GROUPS})


def spread(regions):
    """Where each region is moved, in whole pixels, so that two islands' hairlines, each OUT outside its cells, stand GAP
    apart: two cells of two regions are far enough apart where they are along one of the cells' three normals. The
    regions lie in bands of two rows, two side by side in each: the right ones move right by the least that parts them from
    the left ones, and each band down from the one above it by the least that parts the two."""
    centre = lambda r, c: (c * DX + (DX / 2 if r % 2 else 0), r * DY)  # noqa: E731
    axes = {}
    for _, a, b in neighbours(0, 0):
        (nx, ny), apo = side_normal(a, b)
        nx, ny = (nx, ny) if nx > 0 or (abs(nx) < 1e-9 and ny > 0) else (-nx, -ny)
        axes[(round(nx, 3), round(ny, 3))] = (nx, ny, apo)
    place = {}
    for k, cells in regions.items():
        band = min(r for r, _ in cells) // 2
        assert all(r // 2 == band for r, _ in cells), f"the region {k} lies in one band of two rows"
        place[k] = (0 if any(c == 0 for _, c in cells) else 1, band)
    assert len(set(place.values())) == len(place), "two regions a band, side by side"

    def apart(a, b, dx, dy):
        """Whether two regions keep their distance with the second moved by (dx, dy) against the first."""
        for p_ in regions[a]:
            for q in regions[b]:
                (px, py), (qx, qy) = centre(*p_), centre(*q)
                x, y = qx + dx - px, qy + dy - py
                if max(abs(x * nx + y * ny) - 2 * apo - 2 * OUT for nx, ny, apo in axes.values()) < GAP - 0.01:
                    return False
        return True
    pairs = [(a, b) for a in regions for b in regions if a != b and place[a][1] <= place[b][1]]
    right = next(d for d in range(4 * DX) if all(apart(a, b, d, 0) for a, b in pairs if place[a] == (0, place[b][1]) and place[b][0] == 1))
    down = next(d for d in range(4 * DY) if all(apart(a, b, right * (place[b][0] - place[a][0]), d * (place[b][1] - place[a][1]))
                                                for a, b in pairs if place[a][1] < place[b][1]))
    return {k: (right * side, down * band) for k, (side, band) in place.items()}


def audit(lines, out):
    """What the eye would catch, measured: every lamp's pictogram (its square inset 2, `.k-lamp::before`, the lit bar
    inside it) CLEAR or more off every hairline, and two islands' hairlines GAP or more apart."""
    def segs(path):
        for loop in re.findall(r"M([^Z]*)Z", path):
            p_ = [tuple(map(float, q.split(","))) for q in loop.split("L")]
            yield [(p_[i], p_[(i + 1) % len(p_)]) for i in range(len(p_))]

    def dist(p_, a, b):
        (px, py), (ax, ay), (bx, by) = p_, a, b
        dx, dy = bx - ax, by - ay
        t = max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)))
        return math.hypot(px - ax - t * dx, py - ay - t * dy)
    loops = list(segs(lines))
    for m in re.finditer(r'class="k-lamp[^"]*".*?left:(\d+)px;top:(\d+)px', "".join(out)):
        x, y, e = int(m[1]) + 2, int(m[2]) + 2, LAMP - 4
        box = [(x + i * e / 4, y) for i in range(5)] + [(x + i * e / 4, y + e) for i in range(5)] + \
              [(x, y + i * e / 4) for i in range(1, 4)] + [(x + e, y + i * e / 4) for i in range(1, 4)]
        near = min(dist(q, a, b) for q in box for loop in loops for a, b in loop)
        assert near >= CLEAR, f"a pictogram at {x},{y} comes within {near:.1f} px of a hairline"
    for i, la in enumerate(loops):
        for lb in loops[i + 1:]:
            near = min(min(dist(a, c, d) for c, d in lb) for a, _ in la)
            near = min(near, min(min(dist(c, a, b) for a, b in la) for c, _ in lb))
            assert near >= GAP - 0.5, f"two islands come within {near:.1f} px"


def hive(lit=(), more=None, disabled=()):
    """The console: (markup, width, height). Every lamp in its cell of the honeycomb, each group's name in its own
    cells, and each group an island: its own hairline round it, OUT outside its cells, GAP from the next island's
    (spread). `lit`: the items that are on; `more(item)`: what else a lamp's tag carries; `disabled`: the items that
    cannot be shown for this universe."""
    all_, _ = lamps()
    rows, cols = len(HIVE), len(HIVE[0])
    assert all(len(r) == cols for r in HIVE)

    def at(r, c):
        return HIVE[r][c] if 0 <= r < rows and 0 <= c < cols else None

    def left(r, c):
        """A cell's left edge."""
        return c * DX + (DX // 2 if r % 2 else 0)

    pad_x, pad_y = (DX - LAMP) // 2, (DY - LAMP) // 2
    regions = {}
    for area, letter, name, span in GROUPS:
        cells = [(r, c) for r in range(rows) for c in range(cols) if HIVE[r][c] == letter]
        mine = [o for o in all_ if o[0] == area]
        assert len(cells) == len(mine) + span, f"{name}: {len(mine)} lamps and a name of {span} cells do not fill {len(cells)} cells"
        # the region is one piece
        seen, todo = {cells[0]}, [cells[0]]
        while todo:
            r, c = todo.pop()
            for n, _, _ in neighbours(r, c):
                if n in cells and n not in seen:
                    seen.add(n)
                    todo.append(n)
        assert len(seen) == len(cells), f"{name}: its cells do not touch"
        regions[letter] = cells
    moved = spread_of(HIVE, OUT, GAP)
    # the hive's box: round every hairline, and every hairline half a pixel inside it
    paths = {letter: island(set(cells), moved[letter]) for letter, cells in regions.items()}
    pts = [(float(x), float(y)) for p_ in paths.values() for x, y in re.findall(r"(-?[\d.]+),(-?[\d.]+)", p_)]
    sx, sy = math.ceil(1 - min(x for x, _ in pts)), math.ceil(1 - min(y for _, y in pts))
    out, lines = [], ""
    for area, letter, name, span in GROUPS:
        cells = regions[letter]
        mine = [o for o in all_ if o[0] == area]
        ox, oy = moved[letter][0] + sx, moved[letter][1] + sy
        # the name: the first run of `span` cells of the region in one row
        run = next([(r, c + i) for i in range(span)] for r, c in cells if all(at(r, c + i) == letter for i in range(span)))
        x0, y0 = left(*run[0]) + 1 + ox, run[0][0] * DY + pad_y + oy
        out.append(f'<span class="k-tag" style="left:{x0}px;top:{y0}px;width:{span * DX - 2}px">{name}</span>')
        for (r, c), (_, item, act, fam, m) in zip([p for p in cells if p not in run], mine):
            out.append(lamp(item, act, fam, m, item in lit, more(item) if more else "", f"left:{left(r, c) + pad_x + ox}px;top:{r * DY + pad_y + oy}px;", item in disabled))
        lines += island(set(cells), (ox, oy))
    w, h = math.ceil(max(x for x, _ in pts) + sx + 1), math.ceil(max(y for _, y in pts) + sy + 1)
    audit(lines, out)
    return (f'<div class="k-hive" style="width:{w}px;height:{h}px"><svg viewBox="0 0 {w} {h}" width="{w}" height="{h}"><path d="{lines}"/></svg>'
            + "".join(out) + "</div>"), w, h


if __name__ == "__main__":
    all_, areas = lamps()
    print(len(all_), "lamps:", ", ".join(f"{name}: {sum(1 for o in all_ if o[0] == g)}" for g, _, name, _ in GROUPS))
    print("the console:", "%d x %d" % hive()[1:])
