"""The drawing of the settings window in ui/spec.html, in three states, made of the kit's pieces.

    python ui/tools/mock_settings.py      # rewrites the drawing between its markers in the section `s-own`

The window is a panel over the universe, which plays on beneath it (ui/spec.html, Making it one's own): at its left a
field that finds settings by name and the tree of every group of settings, as deep as they go; at its right the page
of the group chosen. Three states are drawn, one a figure:

  1. at rest, on The program > Light, two settings changed: the light's page, each changed setting with its shipped
     value beside it and a way back;
  2. while a search runs: "glow" typed, the tree narrowed to the groups that hold a match, each with its count, and
     the first match of a visual on its page, four levels down;
  3. on The program > View > Frame rate, 240 frames a second chosen: what each rate costs the universe under the window.

Nothing of the window is declared here. What the drawing is made from:

    ui/data/settings.json           the window's scenes as the program has them in these states: the tree's rows, the
                                    page, each setting with its words, its value, its shipped one and the control it is
                                    set with (ui/tests/settings.rs, the_drawing_is_made_from_the_programs_own_scenes,
                                    which writes it with UPDATE_DATA=1 and fails while it is not what the program has)
    research/out/figparts/figparts.json, squares_20480.bin
                                    the universe under the window: squares.rle at generation 20,480, as in the
                                    drawing of the main window, and Hutton32's 32 colours for the states that glow
"""
import html
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
SPEC = os.path.join(ROOT, "ui", "spec.html")
SCENES = os.path.join(ROOT, "ui", "data", "settings.json")
sys.path.insert(0, HERE)
import controls  # noqa: E402
import controls_rest  # noqa: E402
import icons  # noqa: E402
import kit  # noqa: E402
import wires  # noqa: E402
from kit import ic  # noqa: E402
from mock_main import png_indexed, uri  # noqa: E402

FW, FH = 1440, 1060           # the figure: a part of the main window of 2560 x 1440, one unit a device pixel
PANEL = (80, 40, 1280, 990)   # the settings window in it: its place and size
LEFT = 344                    # the width of the column of the search and the tree
PX = 3                        # the universe's pixels a cell, as in the main window
CROP = (40, 12)               # the universe's cell at the figure's upper left
BEGIN, END = "<!-- mock_settings: begin -->", "<!-- mock_settings: end -->"
RATE_WIDE = 800               # the scale of the frames a second across, under its name


# ---- what the drawing is made from -----------------------------------------------------------------------------------
def figparts():
    d = json.load(open(os.path.join(ROOT, "research", "out", "figparts", "figparts.json"), encoding="utf-8"))["tiles"]["squares"]
    snap = d["snaps"][0]
    assert d["name"] == "squares.rle" and d["rule"] == "Hutton32" and len(d["palette"]) == 32
    cells = open(os.path.join(ROOT, "research", "out", "figparts", snap["cells"]), "rb").read()
    return d, snap, cells


def registry():
    s = open(SPEC, encoding="utf-8").read()
    reg = json.loads(re.search(r'<script type="application/json" id="spec-registry">(.*?)</script>', s, flags=re.S).group(1))
    return {o["id"]: o for o in reg["items"]}


# the item of the registry each setting drawn belongs to: by its page and its name
ITEMS = {"Light": {"HDR output": "light.hdr", "Paper white": "light.paper", "Peak": "light.peak", "Mean limit": "light.limit", "Light what changed": "light.activity",
                   "Fall": "light.activity", "Which states glow": "light.states", "Sparks": "light.sparks",
                   "Keep large areas from flashing": "light.flash", "Test card": "light.card"},
         "Look and dressing": {"Accent": "own.look", "Size": "own.look", "Glow": "light.glow", "Halo": "light.halo", "Ground": "light.ground", None: "own.dressing"},
         "Colours": {None: "own.colours"},
         "Files and folders": {None: "own.settings"},
         "Frame rate": {None: "view.cap"}}
VISUALS = "vis.settings"


# ---- drawing -------------------------------------------------------------------------------------------------------
def esc(t):
    return html.escape(str(t), quote=False)


def lit(name, at):
    """A name with what a search found in it marked: `at`, its stretches of bytes."""
    raw, out, k = name.encode(), "", 0
    for a, b in at:
        out += esc(raw[k:a].decode()) + f'<span class="k-hl">{esc(raw[a:b].decode())}</span>'
        k = b
    return out + esc(raw[k:].decode())


def fmt(v):
    """A figure as the program writes it: two places at the most, and none it does not need."""
    return f"{v:.2f}".rstrip("0").rstrip(".")


def tree_rows(rows):
    """The tree's rows as the program has them: a group a row, its kids under it where it is open. At rest a group with a changed setting in it has
    the warm mark, and a closed one its count of groups; while a search runs each has its count of matches."""
    out = []
    for r in rows:
        chev = ic("chevron-down" if r["open"] else "chevron-right") if r["can"] else "<i></i>"
        icon = ic(r["icon"]) if r["icon"] else "<i></i>"
        end = r["end"]
        right = ("" if end is None else '<span class="k-mod"></span>' if end == "changed" else f'<span class="k-badge is-cool">{end["found"]}</span>' if "found" in end
                 else f'<small>{end["holds"]}</small>')
        on = ' class="is-on"' if r["on"] else ""
        out.append(f'<div style="--d:{r["depth"]}"{on}>{chev}{icon}<span>{lit(r["name"], r["lit"])}</span>{right}</div>')
    return controls.tree(out)


def control(s, item, pal):
    """A setting's control, the one the program sets it with, bound to its item."""
    v, b, kind = s["is"], f' data-item="{item}"' if item else "", s["control"]
    mod, off = " is-mod" if s["shipped"] else "", " is-off" if s["why"] else ""
    if kind == "switch":
        return f'<span class="k-switch{" is-on" if v["on"] else ""}{off}"{b}></span><span class="k-body{off}">{"on" if v["on"] else "off"}</span>'
    if kind == "number":
        at = lambda x: 100 * (x - v["min"]) / (v["max"] - v["min"])  # noqa: E731
        was = f';--s:{at(s["was"]["value"]):.1f}%' if s["was"] else ""
        lo, hi = s["ends"] or ("", "")
        num = f'<span class="k-number{mod}{off}"{b}><b>{fmt(v["value"])}</b><small>{esc(v["unit"])}</small><i></i></span>'
        return (f'<span class="s-rng"><span class="k-slider{mod}{off}" style="--v:{at(v["value"]):.1f}%{was}"{b}><i></i><b></b>{"<u></u>" if was else ""}</span>'
                f'<span class="s-ends"><small>{esc(lo or fmt(v["min"]))}</small><small>{esc(hi or fmt(v["max"]))}</small></span></span>{num}')
    if kind == "states":
        return controls.comb(pal, frozenset(i for i, on in enumerate(v["states"]) if on), (0,), b)
    if kind == "seg":
        return f'<span class="k-seg"{b}>' + "".join(f'<span{" class=is-on" if i == v["index"] else ""}>{esc(o)}</span>' for i, o in enumerate(v["options"])) + "</span>"
    if kind == "selector":
        return f'<span class="s-ctl"{b}>{controls_rest.selector(v["options"], v["index"])}</span>'
    if kind == "taps":
        of = [re.fullmatch(r"([\d.,]+)(.*)", o).groups() for o in v["options"]]
        return f'<span class="s-ctl"{b}>{controls_rest.selector_row([f for f, _ in of], v["index"], wide=48)}</span><span class="k-body s-unit">{esc(of[0][1].strip())}</span>'
    if kind == "list":
        return f'<span class="k-select{mod}"{b}><span>{esc(v["options"][v["index"]])}</span><small>{v["index"] + 1}/{len(v["options"])}</small>{ic("chevron-down")}</span>'
    if kind == "text":
        shows = f'<span>{esc(v["text"])}</span>' if v["text"] else f'<span data-hint="{esc(s["empty"])}"></span>'
        return f'<span class="k-input{" is-mono" if re.search(r"[/\\\\]", v["text"]) else ""}"{b}>{shows}</span>'
    if kind == "colour":
        return f'<span class="k-colour{mod}" style="--st:{v["colour"]}"{b}><i></i>{v["colour"]}</span>'
    if kind == "words":
        return f'<span class="s-mono"{b}>{esc(v["words"])}</span>'
    if kind == "press":
        return f'<span class="k-btn is-line{off}"{b}>{esc(s["press"])}</span>'
    if kind == "rate":
        return controls.rate(v, RATE_WIDE, b)
    raise ValueError(kind)


def focused(control):
    """A control with the keyboard's focus on it."""
    return re.sub(r'class="(k-[^"]*)"', r'class="\1 k-focus"', control, count=1)


def stands_under(s):
    """Whether a setting's control stands under its name: it is as wide as the page, or its longest choice has no room beside it."""
    return s["control"] in ("states", "rate") or s["control"] == "selector" and max(map(len, s["is"]["options"])) > 40


def setting(s, item, pal, n=None, focus=False):
    """A setting's row; `focus`: the keys are on it."""
    held = control(s, item, pal)
    cls = ["k-set"] + ["is-mod"] * bool(s["shipped"]) + {"this": ["is-hit"], "not": ["is-dim"]}.get(s["found"], []) + ["is-wide"] * stands_under(s)
    back = f'<span class="k-reset"><span>{esc(s["shipped"])}</span><span class="k-btn k-small" data-item="own.reset">Put back</span></span>' if s["shipped"] else ""
    cl = f'<span class="cl">{n}</span>' if n else ""
    icon = ic(s["icon"]) if s["icon"] else '<span class="s-noi"></span>'
    about = f'{s["about"]} ({s["why"]})' if s["why"] else s["about"]
    hangs = f' data-needs="{esc(s["needs"])}"' if s["needs"] else ""
    return (f'<div class="{" ".join(cls)}" data-name="{html.escape(s["name"])}"{hangs}>{cl}<div>{icon}<b>{lit(s["name"], s["lit"])}</b><span>{esc(about)}</span></div>'
            f'<div>{focused(held) if focus else held}</div><div>{back}</div></div>')


def head():
    """The window's head: its icon and its name, and the four buttons the settings window has (the gear is not one)."""
    ctl = "".join(f'<i data-act="{a}">{ic(icons.of_action(a))}</i>' for a in kit.PANEL_BUTTONS[1:])
    return f'<div class="s-hd"><div class="k-head">{ic("sliders-horizontal")}SETTINGS</div><span class="k-ctl">{ctl}</span></div>'


def search(q, found=None, at=None, n=None, changed=0):
    cl = f'<span class="cl">{n}</span>' if n else ""
    if q:
        field = (f'<div class="k-input k-large is-caret k-focus" data-item="own.find">{ic("list-filter")}<span>{esc(q)}</span>'
                 f'<small>{at} of {found}</small><i class="is-up"></i><i class="is-down"></i><i>{ic("x")}</i></div>')
    else:
        field = (f'<div class="k-input k-large" data-item="own.find">{ic("list-filter")}<span data-hint="Find a setting by its name"></span>'
                 f'<i class="k-key"><b class="ky" data-act="own.find"></b></i></div>')
    seg = f'<span class="k-seg" data-item="own.changed"><span class="is-on">All</span><span><span class="k-mod"></span>Changed {changed}</span></span>'
    every = '<span class="s-grow"></span><span class="k-btn is-quiet s-low" data-item="own.reset">Put all back</span>' if changed else ""
    return f'<div class="s-find">{cl}{field}<div class="s-only">{seg}{every}</div></div>'


def page_head(scene):
    """The head of the page of the group chosen: where it lies, its name with how much there is of it and how much is changed or found, the way back."""
    p = scene["page"]
    _, changed, found = p["counts"]
    crumbs = ic("chevron-right").join(f"<span>{esc(t)}</span>" for t in p["path"])
    badges = [(p["holds"], "", p["holds"]), (changed > 0, " is-hot", f"{changed} changed"), (scene["found"] and found, " is-cool", f"{found} found")]
    back = f'<span class="k-btn is-quiet k-small" data-item="own.reset">Put the {"group" if len(p["path"]) > 3 else "section"} back</span>' if changed else ""
    of = '<p class="k-body s-sub">{}<b>{}</b>{}</p>'.format(*map(esc, p["of"])) if p["of"] else ""
    return (f'<div class="s-head"><div class="k-crumbs">{crumbs}</div><div class="s-title"><p class="k-head">{ic(p["icon"])}{esc(p["path"][-1])}</p>'
            + "".join(f'<span class="k-badge{c}">{t}</span>' for on, c, t in badges if on) + f'<span class="s-grow"></span>{back}</div>{of}</div>')


def page(scene, pal, calls=None, focus=None):
    """The page of the group chosen, as the program has it: its head, and its settings under the heads of their groups. `calls`: the numbers of the
    drawing's key, by a setting's name, or by `note`, `said` and `press`; `focus`: the setting the keys are on."""
    p, calls = scene["page"], calls or {}
    out = [page_head(scene)]
    items = ITEMS.get(p["path"][-1], {})
    cl = lambda k: f'<span class="cl">{calls[k]}</span>' if k in calls else ""  # noqa: E731
    for g in p["groups"]:
        if g["name"]:
            out.append(f'<div class="k-fold">{ic("chevron-down" if g["open"] else "chevron-right")}{esc(g["name"])} <small>{g["count"]}</small></div>')
        for s in g["rows"]:
            item = items.get(s["name"], items.get(None, VISUALS if p["of"] else ""))
            if s["is"] is None and s["press"]:                          # a button beside its name
                out.append(setting(s, item, pal, calls.get(s["name"])))
            elif s["is"] is None and s["control"] == "press":           # a button by its own name
                out.append(f'<div class="s-again"><span class="k-btn" data-item="view.cap-cost">{esc(s["name"])}</span><span class="k-body">{esc(s["about"])}</span>{cl("press")}</div>')
            elif s["is"] is None:                                       # a line of words
                words = f'<b>{esc(s["name"])}:</b> {esc(s["about"])}' if s["about"] else esc(s["name"])
                bound = ' data-item="view.cap-cost"' if s["said"] else ""
                how = " is-warn" if s["warns"] else " is-said" if s["said"] else ""
                out.append(f'<div class="k-note{how}"{bound}>{ic(s["icon"] or p["icon"])}<span>{words}</span>{cl("said" if s["said"] else "note")}</div>')
            else:
                out.append(setting(s, item, pal, calls.get(s["name"]) or (calls.get("this") if s["found"] == "this" else None), focus is not None and s.get("i") == focus))
    return "".join(out)


def foot(made, n=None):
    """The window's foot: every change is in force at once, so OK only closes it; Cancel puts back what was changed since
    it opened, then closes it."""
    cl = f'<span class="cl">{n}</span>' if n else ""
    return (f'<div class="s-foot">{cl}<span class="k-body">Every change is in force at once: {made or "none"} made since the window opened.</span>'
            f'<span class="s-grow"></span><span class="k-btn is-main" data-act="own.ok">OK</span><span class="k-btn" data-act="own.cancel">Cancel</span></div>')


def window(left, right, scroll=None, n_tree=None, bottom=""):
    x, y, w, h = PANEL
    th = f'<span class="cl">{n_tree}</span>' if n_tree else ""
    sc = f'<i class="k-scroll" style="top:{scroll[0]}px;height:{scroll[1]}px"></i>' if scroll else ""
    return (f'<div class="s-win k-plate k-float k-s2 k-cut-tl k-cut-br k-pane is-over" data-item="own.window" style="left:{x}px;top:{y}px;width:{w}px;height:{h}px">'
            f'{head()}<div class="s-body"><div class="s-left">{left[0]}{th}<div class="k-tree s-tree" data-item="own.tree">{left[1]}</div></div>'
            f'<div class="s-right"><div class="s-page" data-wires>{right}</div>{sc}</div></div>{bottom}</div>')


def universe(d, snap, cells):
    """The universe at 3 pixels a cell under the window, as in the drawing of the main window."""
    fx, fy, fw, fh = d["frame"]
    cx, cy = CROP
    nw, nh = FW // PX + 1, FH // PX + 1
    rows = []
    for j in range(nh):
        y = cy + j
        row = []
        for i in range(nw):
            x = cx + i
            row.append(cells[(y - fy) * fw + (x - fx)] if fx <= x < fx + fw and fy <= y < fy + fh else 0)
        rows.append(row)
    png = png_indexed(rows, [tuple(c) for c in d["palette"]])
    return f'<img class="cells" alt="" src="{uri(png)}" style="width:{nw * PX}px;height:{nh * PX}px">'


STYLE = '''<style>
/* The settings window's drawing: a part of the main window, 1440 x 960, in the kit's classes, made as small as the page
   needs. What follows only places the pieces. */
.setfig{position:relative;container-type:inline-size;aspect-ratio:1440/1060;overflow:hidden;background:#000}
.app.setfig>.win{position:absolute;left:0;top:0;width:1440px;height:1060px;overflow:hidden;transform-origin:0 0;--z:tan(atan2(100cqw,1440px));scale:var(--z)}
.setfig .win img.cells{position:absolute;left:0;top:0;image-rendering:pixelated;max-width:none;opacity:.9}
.setfig .cl{position:absolute;left:0;top:0;z-index:3;transform-origin:0 0;scale:calc(1 / var(--z));translate:calc(-7px / var(--z)) calc(-7px / var(--z))}
.setfig .ky::before{content:attr(data-key)} .setfig .ky{font:inherit}
/* at the size of the browser's window while it is the link's target, as the main window's drawing is */
figure.mock.whole:target .setfig{width:min(100vw,135.8vh)}
/* bound controls keep their light in the drawing, as in the main window's; the reader's marks still ring them */
.app.setfig [data-b]{opacity:1}
.setfig .s-win{position:absolute;display:flex;flex-direction:column;padding:14px 0 0 0;filter:drop-shadow(0 18px 40px #000)}
.setfig .s-win>.s-hd{display:flex;justify-content:space-between;align-items:center;padding:0 16px 0 22px}
.setfig .s-body{flex:1;min-height:0;display:grid;grid-template-columns:''' + str(LEFT) + '''px minmax(0,1fr);margin-top:12px}
.setfig .s-left{position:relative;display:flex;flex-direction:column;gap:10px;padding:0 0 12px 12px;min-height:0;border-right:1px solid color-mix(in srgb,var(--k-chrome2) 25%,transparent)}
.setfig .s-find{position:relative;display:grid;gap:8px;padding:0 12px 0 10px}
.setfig .s-only{display:flex;align-items:center} .setfig .s-only>.s-grow{flex:1} .setfig .s-only>.s-low{height:20px;padding:0 8px;font:600 var(--k-t-cap)/1 var(--c-font)}
.setfig .s-ctl{display:inline-flex} .setfig .k-set>div:nth-of-type(2)>.s-unit{align-self:flex-end;padding-bottom:1px;color:var(--c-ink3)}
.setfig .s-only .k-seg>span{height:20px;padding:0 9px;font-size:var(--k-t-cap);gap:6px}
.setfig .s-tree{position:relative;overflow:hidden;padding-right:4px}
.setfig .s-tree>div>.k-badge{height:15px}
.setfig .s-right{position:relative;min-height:0;overflow:hidden}
.setfig .s-page{display:grid;align-content:start;gap:2px;padding:0 26px 8px 24px}
.setfig .s-head{position:relative;display:grid;gap:8px;padding:2px 0 10px}
.setfig .s-title{display:flex;align-items:center;gap:10px}
.setfig .s-title>.k-head{font-size:24px;margin-right:6px} .setfig .s-title>.k-head>.k-icon{width:22px;height:22px}
.setfig .s-title>.s-grow{flex:1}
.setfig .s-head>.s-sub{margin:0} .setfig .s-head>.s-sub>b{color:var(--c-ink)}
.setfig .k-note{margin:2px 0 6px}
.setfig .k-fold{margin-top:6px;height:26px}
.setfig .k-set{--ctl-w:300px;--back-w:156px;padding-top:6px;padding-bottom:6px}
.setfig .k-set>.cl,.setfig .k-note>.cl{left:2px;top:2px}
.setfig .k-set .s-noi{grid-column:1;grid-row:1/span 2;width:16px}
.setfig .k-set>div:nth-of-type(2) .k-body{color:var(--c-ink2)}
.setfig .s-rng{position:relative;flex:1;display:grid;gap:3px;padding-top:6px}
.setfig .s-rng>.s-ends{display:flex;justify-content:space-between}
.setfig .s-rng>.s-ends>small{font:500 var(--k-t-cap)/1 var(--c-font);color:var(--c-ink3)}
.setfig .k-set>div:nth-of-type(2)>.k-number{margin-left:4px}
.setfig .k-set.is-wide>div:nth-of-type(2){padding:8px 0 0 24px}
.setfig .k-note.is-said{margin-top:12px;--bar:var(--c-hot);color:var(--c-ink)}
.setfig .s-again{position:relative;display:flex;align-items:center;gap:14px;padding:8px 0 0 14px} .setfig .s-again>.k-body{color:var(--c-ink3)}
.setfig .s-again>.cl{left:2px;top:4px}
.setfig .s-mono{font:400 11.5px/1.2 var(--c-mono);color:var(--c-ink2)} .setfig .k-set .k-input{width:300px}
.setfig .s-find>.cl{left:6px;top:4px}
.setfig .s-left>.cl{left:8px;top:74px}
.setfig .s-foot{position:relative;display:flex;align-items:center;gap:10px;padding:11px 18px 12px 22px;box-shadow:inset 0 1px 0 color-mix(in srgb,var(--k-chrome2) 25%,transparent)}
.setfig .s-foot>.k-body{color:var(--c-ink3)} .setfig .s-foot>.s-grow{flex:1} .setfig .s-foot>.k-btn{min-width:96px}
.setfig .s-foot>.cl{left:6px;top:6px}
</style>'''


def figure(fid, inner, caption, keys):
    key = "".join(f'<li><span class="cl">{i}</span><span>{t}</span></li>' for i, t in enumerate(keys, 1))
    return (f'<figure class="mock whole" id="{fid}">\n<div class="app setfig">\n<div class="win k-ground">{kit.numbers(inner)}</div>\n</div>\n'
            f'<a class="whole-close" href="#s-own">Back to the document</a>\n'
            f'<figcaption>{caption} <a href="#{fid}">This link</a> shows it at the size of the browser\'s window.</figcaption>\n<ul class="clkey">{key}</ul>\n</figure>')


def main():
    items = registry()
    d, snap, cells = figparts()
    pal = ["#%02x%02x%02x" % tuple(c) for c in d["palette"]]
    scenes = json.load(open(SCENES, encoding="utf-8"))
    for of in ITEMS.values():
        assert all(i in items for i in of.values()), "every item there is"
    under = universe(d, snap, cells)

    # 1. at rest, on The program > Light
    rest = scenes["rest"]
    rows = tree_rows(rest["tree"])
    n_light, n_changed, _ = rest["page"]["counts"]
    groups = [g for g in rest["page"]["groups"] if g["name"]]
    left = (search("", n=1, changed=rest["changed"]), "".join(rows))
    one = figure("mock-settings", under + window(left, page(rest, pal, {"note": 3, "Paper white": 4}), n_tree=2, bottom=foot(rest["made"], n=5)),
                 f"<b>The settings window, at rest.</b> <span data-badge=\"own.window\"></span> Over the universe, which plays on beneath it: "
                 f"the program's group <i>Light</i> chosen, {n_light} settings in {len(groups)} groups, {n_changed} of them changed. "
                 f"The tree, the settings, their words, values and controls are the program's own, as it has them in this state on the evaluation machine's display.",
                 ["The field that finds settings by name, and the way to show only the changed ones (<span data-badge=\"own.find\"></span>, <span data-badge=\"own.changed\"></span>)",
                  "The tree of every group, as deep as the settings go: a closed group says how many it holds, one with a changed setting in it has the warm mark (<span data-badge=\"own.tree\"></span>)",
                  "What the window is on: the display's own range, read from Windows",
                  "A changed setting: the warm bar at its left, the mark of the shipped value over its track, the shipped value beside it and the way back (<span data-badge=\"own.reset\"></span>)",
                  "OK closes the window and keeps every change, each in force since it was made (<span data-badge=\"own.ok\"></span>); Cancel puts back what was changed since the window opened, then closes it (<span data-badge=\"own.cancel\"></span>)"])

    # 2. while a search runs
    find = scenes["find"]
    q, (at, n_hits) = find["find"], find["found"]
    rows2 = tree_rows(find["tree"])
    left2 = (search(q, found=n_hits, at=at, n=1, changed=find["changed"]), "".join(rows2))
    ordinal = ("first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth")[at - 1]
    deep = ("no", "one", "two", "three", "four", "five")[len(find["page"]["path"])]
    two = figure("mock-settings-find", under + window(left2, page(find, pal, {"this": 3}), n_tree=2, bottom=foot(find["made"])),
                 f"<b>The settings window, while it finds.</b> <span data-badge=\"own.find\"></span> “{q}” typed: {n_hits} settings hold it, "
                 f"the tree keeps the {len(find['tree'])} groups on their ways down, and the {ordinal} match is shown on its page, {deep} groups down. "
                 f"The page's settings are a visual's (<span data-badge=\"vis.settings\"></span>).",
                 ["The words typed; which match is shown, of how many, and the steps to the one before and after",
                  "Only the groups that hold a match are left, all open, each with its count of matches; the words lit in teal wherever they stand",
                  "The match on its page: a teal ground and bar; the page's other settings stay, dimmed, so the match is seen among its neighbours"])

    # 3. the frame rate, 240 a second chosen
    frames = scenes["frames"]
    scale = next(s["is"] for g in frames["page"]["groups"] for s in g["rows"] if s["control"] == "rate")
    name = next(s["name"] for g in frames["page"]["groups"] for s in g["rows"] if s["control"] == "rate")
    left3 = (search("", changed=frames["changed"]), "".join(tree_rows(frames["tree"])))
    three = figure("mock-settings-frames", under + window(left3, page(frames, pal, {name: 1, "said": 2, "press": 3}), bottom=foot(frames["made"])),
                   f"<b>The settings window, at the frame rate.</b> <span data-badge=\"view.cap\"></span> {scale['name']} frames a second chosen on a display of {scale['own']} Hz, "
                   f"with what each rate cost the universe under the window when the program measured it "
                   f"(<code>research/logs/2026-12-25/frame-rate/page.txt</code>).",
                   ["The frames a second on a slider: twice as many is as far everywhere, from 30 to no cap. The common rates and the display's own hold the post as it comes by (the marks under the ticks), and between them it takes any number. "
                    "Each tick is as high as the speed a run at full speed has left with so many frames; under each common rate stands how much slower that is, and over the post the same of the one chosen",
                    "What the rate in force costs the universe that is open, in a sentence: measured by itself while the page is open over a run at full speed (<span data-badge=\"view.cap-cost\"></span>)",
                    "All of them measured again, or for the first time: a universe that stands is played for it and put back"])

    block = BEGIN + "\n" + STYLE + "\n" + one + "\n" + two + "\n" + three + "\n" + wires.script() + "\n" + END
    s = open(SPEC, encoding="utf-8", newline="").read()
    crlf = "\r\n" in s
    if crlf:
        s = s.replace("\r\n", "\n")
    s = s[:s.index(BEGIN)] + block + s[s.index(END) + len(END):]
    open(SPEC, "w", encoding="utf-8", newline="").write(s.replace("\n", "\r\n") if crlf else s)
    print(f"spec.html: the settings window, {len(block):,} bytes; {n_hits} matches for '{q}', {n_light} light settings, {rest['changed']} changed")


if __name__ == "__main__":
    main()
