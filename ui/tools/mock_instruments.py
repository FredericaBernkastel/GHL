"""The drawing of the instruments made larger than the main window has them, in ui/spec.html, made of the kit's pieces.

    python ui/tools/mock_instruments.py      # rewrites the drawing between its markers in the section `s-probe`

The main window draws the readout, the frames and what is under the cursor at one size each, and the engines at their
smallest. This is what they show with more room (ui/spec.html, Probe and instruments): a float plate each, what the main
window draws of them at its head, the rest as readings a row, in as many columns as there is room for, the ones most
asked after first and never one cut; and the last minutes of what goes up and down by itself.

Every figure is one the program read (ui/data/instruments.json, written by ui/tests/gallery.rs,
`what_the_instruments_read_in_a_minute`): squares.rle for 66 seconds, at 8,192 generations a second, at full speed and at
16,384; then the cell, its tile and its node, once with plain cells holding the state and once with the recursion. The
frames alone are the main window's own (research/logs/2026-12-02/uibench-cpu.tsv), in a larger room.

How the rows stand is the program's rule (`compose/chrome/instruments.rs`, `Rows`), worked out here in the same way with
the same measures: `rows` below.
"""
import html
import json
import math
import os
import re
import sys

from PIL import ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
SPEC = os.path.join(ROOT, "ui", "spec.html")
sys.path.insert(0, HERE)
import icons  # noqa: E402
import kit  # noqa: E402
from controls_rest import KIND_INK, up  # noqa: E402
from kit import ic, stage  # noqa: E402
from mock_main import frames as frames_chart, tsv  # noqa: E402

FW, FH = 1440, 1422           # the figure: a part of the main window, one unit a device pixel
UIBENCH = os.path.join(ROOT, "research", "logs", "2026-12-02", "uibench-cpu.tsv")  # the frames, as in the main window's drawing
# each kind of record in the colour the program gives it (compose/chrome/instruments.rs, `record`)
INK = {**KIND_INK, "strides": "--k-chrome2", "reclaims": "--c-eng-recursion", "the GPU": "--c-eng-gpu", "warnings": "--c-warn"}
ENGINE = {"host recursion": "--c-eng-recursion", "host cells": "--c-eng-tiles"}
BEGIN, END = "<!-- mock_instruments: begin -->", "<!-- mock_instruments: end -->"

# the rows' measures, the program's (compose/chrome/instruments.rs)
ROW, UNDER, HEAD_ROW, GROUP = 15, 7, 12, 14
COLUMN, BETWEEN = 196, 28
CHART, CHART_HEAD = 40, 12 + 7
PITCH, BAR = 2.5, 1.6
FONT = ImageFont.truetype(os.path.join(ROOT, "ui", "fonts", "rajdhani", "Rajdhani-Medium.ttf"), 120)


def esc(t):
    return html.escape(str(t), quote=False)


def value_wide(r):
    return 6.2 * (-(-len(r["value"]) // 4) * 4) + 4


def stands(r, w):
    """How high a reading stands in a column `w` wide, and whether its figure goes under its name."""
    value = value_wide(r)
    under = FONT.getlength(r["name"]) / 10 + value + 20 > w
    lines = min(max(-(-value // max(w - 12, 40)), 1), 3)
    return (ROW + 2 + 15 * lines if under else ROW), under


def columns(high, n):
    """Groups `high` each in `n` columns, in their order, the tallest column as low as can be: where each column begins."""
    best = None

    def part(i, left, tallest, begins):
        nonlocal best
        if i == len(high):
            if best is None or tallest < best[0]:
                best = (tallest, begins)
            return
        if not left:
            return
        h = 0
        for j in range(i, len(high)):
            h += high[j] + (GROUP if j > i else 0)
            part(j + 1, left - 1, max(tallest, h), begins + [i])
    part(0, n, 0, [])
    return best


def rows(of, w, room, first=None, chart=False):
    """The readings `of` a panel in a room: those most asked after first, in groups, in columns; `first`, the rank from which a chart
    comes before the rest of them, where there is one."""
    groups = list(dict.fromkeys(r["group"] for r in of))
    n = max(1, min(int((w + BETWEEN) // (COLUMN + BETWEEN)), len(groups)))
    col = (w - (n - 1) * BETWEEN) / n

    def lay(shown):
        gs = [g for g in groups if any(r["group"] == g for r in shown)]
        high = [HEAD_ROW + sum(UNDER + stands(r, col)[0] for r in shown if r["group"] == g) for g in gs]
        return gs, *columns(high, n)
    shown = []
    for r in sorted(of, key=lambda r: r["rank"]):
        least = 14 + CHART_HEAD + CHART if chart and first is not None and r["rank"] >= first and lay(shown)[1] + 14 + CHART_HEAD + CHART <= room else 0
        if lay(shown + [r])[1] + least <= room:
            shown.append(r)
    gs, high, begins = lay(shown)
    out = []
    for k, b in enumerate(begins):
        inner = ""
        for g in gs[b:begins[k + 1] if k + 1 < len(begins) else len(gs)]:
            inner += f'<h6 class="k-tag" style="margin-bottom:0">{esc(g)}</h6>'
            for r in (r for r in of if r in shown and r["group"] == g):
                inner += f'<div{" class=is-under" if stands(r, col)[1] else ""}><span>{esc(r["name"])}</span><i></i><b>{up(r["value"])}</b></div>'
        out.append(f'<div class="k-facts" style="width:{col:g}px">{inner}</div>')
    return f'<div class="in-cols">{"".join(out)}</div>', high, len(shown)


def past(d, of, name, w, h):
    """The last of what goes up and down by itself, `w` across and `h` high under its head: a mark a quarter of a second. The speed in the colour
    of the engine that held the state; the population from the fewest it was, a dot each with a hairline from the one before."""
    k = ("speed", "frames", "population").index(of)
    # (the room of the figures at its head and its foot, of the longest there are: `readings::label`)
    letters = max(len(f"{f([s[k] for s in d['samples']]):,.0f}") for f in (min, max))
    label = max(50, 5.2 * (-(-letters // 4) * 4) + 8)
    n = int((w - label) // PITCH)
    kept = d["samples"][-n:]
    v = [s[k] for s in kept]
    low, top_v = (min(v) if of == "population" else 0), max(v)
    share = lambda x: (x - low) / (top_v - low) if top_v > low else 0.5 if of == "population" else 0  # noqa: E731
    top, foot = 6.5, h - 4.5
    out = [f'<path class="k-c-grid" d="M{label:g},{top}H{w}M{label:g},{foot}H{w}"/>']
    for y, t in ((top, top_v), (foot, low)):
        out.append(f'<text x="{label - 8:g}" y="{y + 3.5}" text-anchor="end" style="font:600 10px var(--c-font);fill:var(--c-ink3)">{t:,.0f}</text>')
    x0, was = label + (n - len(kept)) * PITCH, None
    for i, s in enumerate(kept):
        now = i + 1 == len(kept)
        x, y = x0 + i * PITCH, foot - share(s[k]) * (foot - top)
        ink = f' style="fill:var({ENGINE[s[3]]})"' if of == "speed" and not now else ""
        if of == "population" and was is not None and abs(was - y) > 1:
            out.append(f'<rect class="k-c-bar" style="fill-opacity:.35" x="{x:.1f}" y="{min(was, y):.1f}" width="1" height="{abs(was - y):.1f}"/>')
        was = y
        a, b = (y - BAR / 2, BAR) if of == "population" else (min(y, foot - 1), max(foot - y, 1))
        out.append(f'<rect class="k-c-bar{" is-now" if now else ""}"{ink}{kit.LIT_GLOW if now else ""} x="{x:.1f}" y="{a:.1f}" width="{BAR}" height="{b:.1f}"/>')
    return (f'<div class="k-facts in-past" style="width:{w}px"><h6 class="k-tag" style="margin-bottom:0"><small>{n / 4:.0f} s</small>{esc(name)}</h6></div>'
            + stage(w, h, "".join(out)))


def plate(x, y, w, h, inner, item, n):
    return (f'<div class="at k-pane" data-item="{item}" style="left:{x}px;top:{y}px;width:{w}px;height:{h}px"><span class="cl">{n}</span>'
            f'<div class="k-plate k-float k-s2 k-cut-tl k-cut-br k-bar-r k-panel">{inner}</div></div>')


def tag(icon, name):
    return f'<div class="k-tag th">{ic(icon, "k-small")}{esc(name)}</div>'


def small(value, name, state=None, line=""):
    sw = f'<span class="k-state"><i{f" style=--st:{state}" if state else " class=is-none"}></i>{up(value)}</span>' if state is not False else up(value)
    return f'<div class="k-readout k-small"><b>{sw}</b><span>{name}</span>{f"<small>{up(line)}</small>" if line else ""}</div>'


def button(act, words):
    return f'<span class="k-btn k-small" data-item="{act}">{ic(icons.of_action(act))}{words} <i class="k-key"><b class="ky" data-act="{act}"></b></i></span>'


def readout(d, x, y, w, h, n):
    r, run, inner = d["readout"], d["run"], w - 36
    box = (f'<div class="k-readout k-large in-big"><b>{r["generation"]}</b><span>generation</span><small>{up(r["state"])}</small></div>')
    room = h - 28 - 166.5 - 14
    body, high, _ = rows(run, inner, room, 8, True)
    left = room - high - 14 - CHART_HEAD
    chart = f'<div class="in-gap">{past(d, "population", "Population", inner, left)}</div>' if left >= CHART else ""
    return plate(x, y, w, h, box + '<div class="in-gap"></div>' + body + chart, "frame.status", n)


def engines(d, x, y, w, h, n):
    inner = w - 36
    room = h - 28 - 26 - 33
    body, high, _ = rows(d["engines"], inner, room, 14, True)
    left = room - high
    charts = ""
    of = [("speed", "Generations a second"), ("frames", "Frames a second")]
    each = 14 + CHART_HEAD + CHART
    k = min(int(left // each), len(of))
    for name, words in of[:k]:
        charts += f'<div class="in-gap">{past(d, name, words, inner, (left - k * (14 + CHART_HEAD)) / k)}</div>'
    foot = f'<div class="in-foot">{button("probe.race", "Race now")}{button("probe.copy", "Copy")}</div>'
    return plate(x, y, w, h, tag("cpu", "Engines") + '<div style="height:10px"></div>' + body + charts + foot, "probe.hud", n)


def cursor(c, x, y, w, h, n):
    inner = w - 36
    at, state, _, _ = c["large"]
    sw = "#%02x%02x%02x" % tuple(c["swatch"])
    room = h - 28 - 26 - 64 - 14 - 33
    body, high, _ = rows(c["rows"], inner, room)
    big = f'<div class="in-pair">{small(at, "cursor", False)}{small(state, "state", sw)}</div>'
    foot = f'<div class="in-foot">{button("probe.copy", "Copy")}</div>'
    return plate(x, y, w, h, tag("crosshair-2-dot", "Under the cursor") + '<div style="height:10px"></div>' + big + '<div class="in-gap"></div>' + body + foot, "probe.cell", n)


def nothing(x, y, n):
    """Under the cursor as the main window has it, with the cursor over no cell."""
    return (f'<div class="at k-pane" data-item="probe.cell" style="left:{x}px;top:{y}px;width:219px;height:210px"><span class="cl">{n}</span>{tag("crosshair-2-dot", "Under the cursor")}'
            f'<div class="in-pair" style="margin-top:10px">{small("–", "cursor", False)}{small("–", "state")}</div><div style="margin-top:10px" class="in-one">{small("–", "tile", False)}</div></div>')


def shipped():
    """The boards as shipped, each with its visuals' names: from the program's own list of them (ui/src/board.rs, `VisBoard::shipped`; ui/src/vis.rs)."""
    src = lambda f: open(os.path.join(ROOT, "ui", "src", f), encoding="utf-8").read()  # noqa: E731
    names = dict(re.findall(r'info\(VisId::(\w+), "[^"]+", "([^"]+)"', src("vis.rs")))
    of = re.findall(r'of\("([^"]+)", &\[([^\]]+)\]\)', src("board.rs"))
    return [(name, [names[v.strip()] for v in vis.split(",")]) for name, vis in of]


BOARDS = shipped()
SHOWN = 3


def boards(x, y, w, h, n):
    """The boards, a row each: its tile, what it is called and of which visuals, and the small button that keeps the visuals open now under it."""
    inner = w - 36
    pitch = min(max((h - 28 - 26 + 8) // 9, 32), 50)
    out = []
    for i in range(9):
        name, of = BOARDS[i] if i < len(BOARDS) else (None, ())
        says = (name, ", ".join(of[:-1]) + " and " + of[-1]) if name else ("Empty", f"F {i + 1} keeps what is open")
        look = " is-on" if i + 1 == SHOWN else "" if name else " is-off"
        out.append(f'<div class="in-board{look}" style="top:{40 + i * pitch}px;width:{inner}px"><span class="k-tile k-small{look}">{i + 1}</span><b>{esc(says[0])}</b><small>{esc(says[1])}</small>'
                   f'<span class="k-ctl"><i>{ic("bookmark-plus")}</i></span></div>')
    return plate(x, y, w, h, tag("layout-dashboard", "Boards") + "".join(out), "vis.boards", n)


def threes(x, y, w, h, n):
    """The boards in a wide panel, three by three as their digits are on a pad, a visual a line."""
    cell, high = (w - 36 - 40) // 3, (h - 28 - 26) // 3
    out = []
    for i in range(9):
        name, of = BOARDS[i] if i < len(BOARDS) else (None, ())
        look = " is-on" if i + 1 == SHOWN else "" if name else " is-off"
        lines = "<br>".join(esc(v) for v in of) if name else f"F {i + 1} keeps what is open"
        out.append(f'<div class="in-board is-card{look}" style="left:{20 + (i % 3) * (cell + 20)}px;top:{40 + (i // 3) * high + max(high - 66, 0) // 2}px;width:{cell}px"><span class="k-tile k-small{look}">{i + 1}</span><b>{esc(name or "Empty")}</b><small>{lines}</small>'
                   f'<span class="k-ctl"><i>{ic("bookmark-plus")}</i></span></div>')
    return plate(x, y, w, h, tag("layout-dashboard", "Boards") + "".join(out), "vis.boards", n)


def tiles(x, y, n):
    """The nine tiles with no plate, large where they fit."""
    each = "".join(f'<span class="k-tile{" is-on" if i + 1 == SHOWN else " is-off" if i >= len(BOARDS) else ""}">{i + 1}</span>' for i in range(9))
    return (f'<div class="at k-pane" data-item="vis.boards" style="left:{x}px;top:{y}px;width:285px;height:212px"><span class="cl">{n}</span>{tag("layout-dashboard", "Boards")}'
            f'<div style="display:grid;grid-template-columns:repeat(3,87px);gap:8px 12px;margin-top:12px">{each}</div></div>')


def frames(x, y, w, h, n):
    """The frames as the main window draws them, from the same log, in a larger room."""
    inner, ch = w - 36, h - 28 - 30 - 8 - 12 - 8
    ub = next(r for r in tsv(UIBENCH) if r["pattern"] == "squares.rle")
    fps, gap99, worst = float(ub["fps_500"]), float(ub["gap_500_p99_ms"]), float(ub["gap_500_max_ms"])
    return plate(x, y, w, h, f'<div class="k-head">{ic("activity")}Frames</div><div class="k-cap" style="margin:8px 0">99 % within {gap99:.2f} ms · worst {worst:.2f} ms</div>'
                 + stage(inner, ch, frames_chart(inner, ch, fps, gap99, worst)), "probe.frames", n)


def log(d, x, y, w, h, n):
    inner = w - 36
    took = lambda ms: f'<i class="k-meter" style="--v:{100 * min(max((math.log10(max(ms, 1e-3)) + 1) / 3, 0), 1):.0f}%"></i><b>{ms:.2f} ms</b>' if ms else "<i></i><b></b>"  # noqa: E731
    picks = "".join(f'<span class="k-pick{" is-on" if on else ""}"><i class="k-check{" is-on" if on else ""}"></i>{esc(k)}</span>' for k, on in d["log_kinds"])
    many = int((h - 28 - 26 - 53) // 17)
    lines = "".join(f'<div style="--e:var({INK[r["kind"]]})"><b>{r["when"]}</b><i>{esc("flight" if "flight" in r["kind"] else r["kind"])}</i><span>{up(r["words"])}</span>{took(r["took"])}</div>' for r in d["log"][-many:])
    return plate(x, y, w, h, tag("logs", "What the engines did") + f'<div class="k-picks" style="margin:10px 0 13px">{picks}</div><div class="k-log" style="width:{inner}px">{lines}</div>', "probe.log", n)


STYLE = '''<style>
/* The instruments made larger: a part of the main window in the kit's classes. What follows only places the pieces. */
.instfig{position:relative;container-type:inline-size;aspect-ratio:''' + f"{FW}/{FH}" + ''';overflow:hidden}
.app.instfig>.win{position:absolute;left:0;top:0;width:''' + f"{FW}px;height:{FH}px" + ''';overflow:hidden;transform-origin:0 0;--z:tan(atan2(100cqw,''' + f"{FW}px" + '''));scale:var(--z)}
.instfig .at{position:absolute;box-sizing:border-box}
.instfig .cl{position:absolute;left:0;top:0;z-index:3;transform-origin:0 0;scale:calc(1 / var(--z));translate:calc(-7px / var(--z)) calc(-7px / var(--z))}
.instfig .ky::before{content:attr(data-key)} .instfig .ky{font:inherit}
figure.mock.whole:target .instfig{width:min(100vw,''' + f"{100 * FW / FH:.1f}vh" + ''')}
.app.instfig [data-b]{opacity:1}
.instfig .k-panel{position:absolute;inset:0;box-sizing:border-box;display:flex;flex-direction:column} .instfig .k-panel>*{flex:none}
.instfig .th{display:flex;align-items:center;gap:8px;height:16px}
.instfig .in-cols{display:flex;gap:''' + str(BETWEEN) + '''px;align-items:flex-start}
.instfig .in-pair{display:flex;gap:8px;align-items:stretch} .instfig .in-pair>.k-readout:first-child{flex:1} .instfig .in-one>.k-readout{display:grid}
.instfig .in-big{display:grid;height:166.5px;box-sizing:border-box;align-content:start}
.instfig .in-gap{margin-top:14px} .instfig .in-past{margin-bottom:7px}
.instfig .in-foot{margin-top:auto;display:flex;gap:8px}
.instfig .k-state>i.is-none{background:none}
.instfig .in-board{position:absolute;left:20px;display:grid;grid-template-columns:44px minmax(0,1fr) 18px;grid-template-rows:17px 13px;column-gap:12px;height:30px}
.instfig .in-board>.k-tile{grid-row:1/3} .instfig .in-board>b{align-self:center;font:600 var(--k-t-label)/1 var(--c-font);color:var(--c-ink)} .instfig .in-board.is-on>b{color:var(--c-hot)}
.instfig .in-board>small{align-self:center;overflow:hidden;text-overflow:ellipsis;font:500 var(--k-t-cap)/1.2 var(--c-font);color:var(--c-ink2);white-space:nowrap} .instfig .in-board.is-off>:is(b,small){color:var(--c-ink3)}
.instfig .in-board.is-card{height:auto;grid-template-rows:17px auto} .instfig .in-board.is-card>small{grid-column:2/4;align-self:start;line-height:12px;white-space:nowrap} .instfig .in-board.is-card>.k-ctl{grid-row:1;align-self:start}
.instfig .in-board>.k-ctl{grid-column:3;grid-row:1/3;align-self:center;opacity:1;visibility:visible}
</style>'''


def main():
    d = json.load(open(os.path.join(ROOT, "ui", "data", "instruments.json"), encoding="utf-8"))
    inner = (readout(d, 24, 24, 460, 430, 1) + engines(d, 508, 24, 520, 560, 2) + cursor(d["cursor"]["cells"], 1052, 24, 364, 408, 3) + cursor(d["cursor"]["recursion"], 1052, 456, 364, 530, 4)
             + frames(24, 478, 460, 250, 5) + log(d, 508, 608, 520, 378, 6) + nothing(24, 760, 7)
             + boards(24, 1010, 460, 388, 8) + tiles(508, 1010, 9) + threes(820, 1010, 596, 388, 10))
    keys = ["The readout: the generation as the main window draws it, then the pattern and its run, a reading a row, and the population as far back as there is room for, from the fewest it was to the most",
            "The engines: every reading of the run in the columns there is room for, those most asked after first; the generations a second, each quarter of a second in the colour of the engine that held the state, and the frames shown (<span data-badge=\"probe.hud\"></span>, <span data-badge=\"probe.memory\"></span>)",
            "What is under the cursor, while plain cells hold the state: the cell, and its tile with its strips (<span data-badge=\"probe.cell\"></span>, <span data-badge=\"probe.tile\"></span>)",
            "The same while the recursion does: the tile has no strips then, and the node of the quadtree is read (<span data-badge=\"probe.node\"></span>)",
            "The frames: the chart takes the room (<span data-badge=\"probe.frames\"></span>)",
            "What the engines did, a record a line, a cell a kind to show or leave out (<span data-badge=\"probe.log\"></span>)",
            "The cursor over no cell: a dash for each",
            "The boards, a row each: what it is called and which visuals it is of; a press on its tile is <kbd>F</kbd> and its digit, the small button keeps the visuals that are open now under it (<span data-badge=\"vis.boards\"></span>)",
            "Between the main window's size and that, the tiles alone, large where they fit",
            "In a wide panel three by three, as the digits are on a pad, a visual a line; maximized, with the large tiles"]
    key = "".join(f'<li><span class="cl">{i}</span><span>{t}</span></li>' for i, t in enumerate(keys, 1))
    fid = "mock-instruments"
    figure = (f'<figure class="mock whole" id="{fid}">\n<div class="app instfig">\n<div class="win k-ground">{kit.numbers(inner)}</div>\n</div>\n<a class="whole-close" href="#s-probe">Back to the document</a>\n'
              f'<figcaption><b>The instruments made larger.</b> What each shows with more room than the main window gives it: a minute of <code>squares.rle</code>, at 8,192 generations a second, at full speed, and at 16,384, '
              f'as the program read it (<code>ui/data/instruments.json</code>). <a href="#{fid}">This link</a> shows it at the size of the browser\'s window.</figcaption>\n<ul class="clkey">{key}</ul>\n</figure>')
    block = BEGIN + "\n" + STYLE + "\n" + figure + "\n" + END
    s = open(SPEC, encoding="utf-8", newline="").read()
    crlf = "\r\n" in s
    s = s.replace("\r\n", "\n")
    if BEGIN not in s:
        mark = "<h3>The rules for the hard cases</h3>\n<ul>\n<li><b>A reading names its generation.</b>"
        assert s.count(mark) == 1
        s = s.replace(mark, block + "\n\n" + mark)
    else:
        s = s[:s.index(BEGIN)] + block + s[s.index(END) + len(END):]
    open(SPEC, "w", encoding="utf-8", newline="").write(s.replace("\n", "\r\n") if crlf else s)
    print(f"spec.html: the instruments made larger, {len(block):,} bytes")


if __name__ == "__main__":
    main()
