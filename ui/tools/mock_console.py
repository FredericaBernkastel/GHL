"""The drawing of the console (the panel Overlays) in ui/spec.html at its least and its most, made of the kit's pieces.

    python ui/tools/mock_console.py      # rewrites the drawing between its markers in the section `s-overlay`

The console is a panel with no plate: its head, and a lamp for every visual, every overlay and every other panel, packed
as the honeycomb of the main window's drawing (ui/tools/pictos.py). It has two sizes (ui/src/board.rs, `CONSOLE`), and is
made no smaller than the first nor larger than the second; both are drawn side by side, one unit a device pixel:

  1. the least, the drawing's: the head and the honeycomb;
  2. the most: the honeycomb as wide as the panel, its pictograms ICON_MOST times the drawing's, and under each overlay's
     pictogram what it costs a frame, red past the frame's budget (ui/src/app/mod.rs, `frame_interval`).

The state drawn is the main window's: squares.rle at generation 20,480 on Hutton32, held by plain cells, with the
lamps the main window's drawing lights (mock_main.LIT) and the changed cells turned on as well; the lamps of what
cannot be shown for a rule with a gate network disabled (pictos.NO_NETWORK_OFF). What it is made from:

    ui/tools/pictos.py, mock_main.py    the lamps, the honeycomb, the lamps lit and disabled, the head and its buttons
    ui/src/board.rs                     the two sizes
    ui/src/app/overlays.rs              each overlay's name, by which its row of the measured table is found
    the measured table of ui/spec.html  what each overlay costs a frame: the session's layer and the turning of its
                                        marks into what is drawn, measured on a soup that plain cells hold at a
                                        generation a frame, as they hold this universe
    research/out/figparts               the universe's generation
"""
import html
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
SPEC = os.path.join(ROOT, "ui", "spec.html")
sys.path.insert(0, HERE)
import mock_main  # noqa: E402
import pictos  # noqa: E402
from kit import ic  # noqa: E402

BEGIN, END = "<!-- mock_console: begin -->", "<!-- mock_console: end -->"
FW, FH = 1070, 430              # the figure, one unit a device pixel
LIT = set(mock_main.LIT) | {"overlay.changed"} | pictos.PANELS_OPEN
OVS = ("overlay.bbox", "overlay.tiles", "overlay.events", "overlay.nodes", "overlay.gpu", "overlay.outcomes", "overlay.changed")
VARIANT = {"overlay.bbox": "Bbox", "overlay.tiles": "Tiles", "overlay.events": "Events", "overlay.nodes": "Nodes", "overlay.gpu": "Gpu",
           "overlay.outcomes": "Outcomes", "overlay.changed": "Changed"}


# ---- what the drawing is made from -----------------------------------------------------------------------------------
def steps():
    s = open(os.path.join(ROOT, "ui", "src", "board.rs"), encoding="utf-8").read()
    m = re.search(r"const CONSOLE: \[Vec2; 2\] = \[(.*?)\];", s)
    return [(int(float(a)), int(float(b))) for a, b in re.findall(r"vec2\(([\d.]+), ([\d.]+)\)", m.group(1))]


def overlays_rs():
    """Each overlay's name and the words its legend gives its marks, from the program."""
    s = open(os.path.join(ROOT, "ui", "src", "app", "overlays.rs"), encoding="utf-8").read()
    names, keys = {}, {}
    for v in VARIANT.values():
        names[v] = re.search(rf'Ov::{v} => "([^"]*)",', s[s.index("pub fn builtin_name"):]).group(1)
        m = re.search(rf'Ov::{v} => (?:format!\()?"([^"]*)"', s[s.index("pub fn legend"):])
        keys[v] = m.group(1)
    return names, keys


def costs():
    """What each overlay costs a frame, in ms, from the measured table: (the session's layer, its marks), on the soup at
    a generation a frame (the last of each cell's three figures)."""
    s = open(SPEC, encoding="utf-8").read()
    out = {}
    for name in re.findall(r"<tr><td>([^<]+)</td><td>[\d. ·]+</td><td>[\d. ·]+</td><td>\d+ ·", s):
        row = re.search(rf"<tr><td>{re.escape(name)}</td><td>([\d. ·]+)</td><td>([\d. ·]+)</td>", s)
        out[name] = tuple(float(c.split("·")[-1]) for c in row.groups())
    return out


def checked():
    d = json.load(open(os.path.join(ROOT, "research", "out", "figparts", "figparts.json"), encoding="utf-8"))["tiles"]["squares"]
    snap = d["snaps"][0]
    assert snap["g"] == 20480
    return snap


# ---- the two sizes ---------------------------------------------------------------------------------------------------
def least(hive):
    """The least size, the drawing's: the head and the honeycomb."""
    return f'<div class="fill lamps">{mock_main.head("layers", "Overlays")}{hive}</div>'


ICON_MOST = 1.15     # a pictogram at most this many times the drawing's (ui/src/compose/chrome.rs, ICON_MOST)
TH = 11.3            # a timing's line: Share Tech Mono at the caption's 10, its ascent and descent (FaceId::VisKeyNum)


def budget():
    """A frame's budget, in ms: the session's frame interval (ui/src/app/mod.rs)."""
    s = open(os.path.join(ROOT, "ui", "src", "app", "mod.rs"), encoding="utf-8").read()
    return float(re.search(r"frame_interval: Duration::from_millis\((\d+)\)", s).group(1))


def cost_ms(ms):
    """As the console says it (ui/src/app/scene.rs, cost_ms): six characters at most."""
    return f"{ms:.2f}ms" if ms < 9.995 else f"{ms:.1f}ms" if ms < 99.95 else f"{ms:.0f}ms"


def most(hive, hw, hh, lamps, names, cost, w):
    """The most: the honeycomb as wide as the panel, and under each overlay's pictogram its cost a frame."""
    inner = w - 12 - 8
    k = inner / hw
    sc = min(k, ICON_MOST)
    assert 20 * k - 18 * sc - TH >= 3, "a timing stands clear of the pictogram under it"
    frame = budget()
    times = ""
    for it in OVS:
        m = re.search(rf'<i class="k-lamp[^"]*" data-act="{re.escape(it)}"[^>]*?left:(\d+)px;top:(\d+)px', hive)
        cx, cy = (int(m[1]) + 10) * k, (int(m[2]) + 10) * k
        top = cy - (20 * sc + TH) / 2 + 20 * sc
        off = it in pictos.NO_NETWORK_OFF
        s_, m_ = cost[names[VARIANT[it]]]
        cls = "k-dim" if off else "over" if s_ + m_ > frame else ""
        times += (f'<b class="tm {cls}" style="left:{cx - 11 * k:.1f}px;top:{top:.1f}px;width:{22 * k:.1f}px">'
                  f'{"–" if off else cost_ms(s_ + m_)}</b>')
    # every pictogram at sc, those with a timing raised by half a line, so that the two stand in the cell's middle
    big = re.sub(r'(<i class="k-lamp[^"]*" data-act="overlay\.[^"]*")', r'\1 data-t', hive)
    return (f'<div class="fill lamps">{mock_main.head("layers", "Overlays")}'
            f'<div class="big" style="--k:{k:.4f};--s:{sc:.4f};--th:{TH}px;width:{hw * k:.1f}px;height:{hh * k:.1f}px">{big}{times}</div></div>'), hh * k


def lamp_of(lamps, item, on, off=False):
    for area, it, act, fam, m in lamps:
        if it == item:
            return pictos.lamp(it, act, fam, m, on=on, off=off)
    raise KeyError(item)


def figure():
    lamps, _ = pictos.lamps()
    hive, hw, hh = pictos.hive(LIT, disabled=pictos.NO_NETWORK_OFF)
    names, _ = overlays_rs()
    cost = costs()
    snap = checked()
    (w1, h1), (w2, h2) = steps()
    assert (w1, h1) == (hw + 16, 10 + 30 + 12 + hh + 12), ("the least size is the drawing's console", (w1, h1), (hw, hh))
    body, big_h = most(hive, hw, hh, lamps, names, cost, w2)
    assert 10 + 30 + 12 + big_h + 10 <= h2 < 10 + 30 + 12 + big_h + 12, ("the most is the honeycomb's height", big_h)
    x1, x2, y = 40, 40 + w1 + 60, 34
    parts = [
        mock_main.at(x1, y, w1, h1, item="vis.lamps", n=1, cls="cs", inner=least(hive)),
        mock_main.at(x2, y, w2, h2, item="overlay.cost", n=2, cls="cs", inner=body),
        f'<div class="sz k-tag" style="left:{x1}px;top:{y + h1 + 10}px">least · {w1} × {h1}</div>',
        f'<div class="sz k-tag" style="left:{x2}px;top:{y + h2 + 10}px">most · {w2} × {h2}</div>',
    ]
    assert x2 + w2 + 40 <= FW and y + h2 + 40 <= FH, "the two sizes have their room"
    lit_n = len([1 for _, it, _, _, _ in lamps if it in LIT])
    frame_ms = budget()
    style = f"""<style>
/* the console at its least and its most (ui/tools/mock_console.py): the main window's drawing's classes, a unit a pixel */
.confg{{position:relative;container-type:inline-size;aspect-ratio:{FW}/{FH};overflow:hidden;background:#000}}
.app.confg>.win{{position:absolute;left:0;top:0;width:{FW}px;height:{FH}px;overflow:hidden;transform-origin:0 0;--z:tan(atan2(100cqw,{FW}px));scale:var(--z)}}
figure.mock.whole:target .confg{{width:min(100vw,calc(100vh * {FW} / {FH}))}}
.confg .cl{{position:absolute;left:0;top:0;z-index:3;transform-origin:0 0;scale:calc(1 / var(--z));translate:calc(-7px / var(--z)) calc(-7px / var(--z))}}
.confg .cs{{outline:1px dashed color-mix(in srgb,var(--k-chrome2) 40%,transparent)}}
.confg .sz{{position:absolute;white-space:nowrap}}
/* the most: the honeycomb drawn larger, its hairlines one pixel still, its pictograms --s times the drawing's; an
   overlay's raised by half a line over its timing, at the kit's size, red past the frame's budget */
.confg .big{{position:relative;margin:12px 0 0 4px}}
.confg .big>.k-hive{{position:absolute;left:0;top:0;margin:0;transform-origin:0 0;scale:var(--k)}}
.confg .big>.k-hive>svg>path{{vector-effect:non-scaling-stroke}}
.confg .big .k-lamp{{scale:calc(var(--s) / var(--k))}}
.confg .big .k-lamp[data-t]{{translate:0 calc(var(--th) / -2 / var(--k))}}
.confg .big>.tm{{position:absolute;text-align:center;font:400 var(--k-t-cap)/{TH}px var(--c-num);color:var(--c-ink2)}}
.confg .big>.tm.over{{color:var(--c-warn)}} .confg .big>.tm.k-dim{{color:var(--c-ink3)}}
</style>"""
    fig = f"""{BEGIN}
{style}
<figure class="mock whole" id="mock-console">
<div class="app confg"><div class="win k-ground">
{chr(10).join(parts)}
</div></div>
<a class="whole-close" href="#s-overlay">Back to the document</a>
<figcaption><b>The console at its least and at its most</b> <span data-badge="vis.lamps"></span> <span data-badge="overlay.cost"></span>, in the state of the main window's drawing: squares.rle at generation {snap['g']:,} on Hutton32, held by plain cells, the {lit_n} lamps it lights with the changed cells on as well. It is made no smaller than its least and no larger than its most; between the two the honeycomb grows with the width, its pictograms up to {ICON_MOST:g} times the drawing's, and once a cell holds a line under its pictogram, each overlay says there what it costs a frame, red where that is more than a frame's {frame_ms:g} ms. Two lamps are disabled: Hutton32 has a gate network, and the events, which step only rules without one, have nothing to show, neither their overlay nor their visual. The timings are the measured table's, on a soup that plain cells hold at a generation a frame, as they hold this one. <a href="#mock-console">This link</a> shows it at the size of the browser's window.</figcaption>
<ul class="clkey"><li><span class="cl">1</span><span>The least, the drawing's: the head and the whole honeycomb, every lamp at its place, lit, off or disabled</span></li><li><span class="cl">2</span><span>The most: the honeycomb as wide as the panel, its hairlines still one pixel, and under each overlay's pictogram what it costs a frame, the session's layer and the drawing of its marks together: red past the frame's budget, a dash for a disabled one. Nothing else: the legend has its own plate (<kbd>O</kbd> <kbd>L</kbd>)</span></li></ul>
</figure>
{END}"""
    return fig


def splice(fig):
    s = open(SPEC, encoding="utf-8").read()
    if BEGIN in s:
        a, b = s.index(BEGIN), s.index(END) + len(END)
        s = s[:a] + fig + s[b:]
    else:
        at = s.index("<h3>An overlay of one's own</h3>")
        s = s[:at] + "<h3>The console at its three sizes</h3>\n" + fig + "\n" + s[at:]
    open(SPEC, "w", encoding="utf-8", newline="\n").write(s)


if __name__ == "__main__":
    splice(figure())
    print("the console's drawing written into", SPEC)
