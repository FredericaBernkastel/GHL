"""The drawings of what a person makes their own (ui/spec.html, Making it one's own), made of the kit's pieces: the settings
window at the keys, at a key two actions want, at the look and the dressing, at a rule's colours, at the arrangements kept and
at the settings' own file; and the screensaver's settings in a window of their own, as Windows asks for them.

    python ui/tools/mock_own.py                 # rewrites each drawing between its markers, <!-- mock_own: NAME begin --> and end
    python ui/tools/mock_own.py --page OUT.html # the same on a page of their own, to look at

The window round the pages is the settings window's as mock_settings.py draws it. Nothing of what is on them is declared here:

    ui/data/own.json      the pages' scenes as the program has them in these states (ui/tests/own.rs,
                          the_drawings_are_made_from_the_programs_own_scenes, which writes it with UPDATE_DATA=1 and fails
                          while it is not what the program has)
"""
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import controls  # noqa: E402
import mock_settings as ms  # noqa: E402
import pieces  # noqa: E402
import wires  # noqa: E402
from kit import ic  # noqa: E402
from mock_settings import esc, lit  # noqa: E402

MARK = "<!-- mock_own: {} {} -->"
SCENES = os.path.join(ms.ROOT, "ui", "data", "own.json")


def rows_of(scene):
    return [r for g in scene["page"]["groups"] for r in g["rows"]]


def fold(name, count, is_open=True):
    return f'<div class="k-fold">{ic("chevron-down" if is_open else "chevron-right")}{esc(name)} <small>{count}</small></div>'


def left_of(scene):
    return ms.search(scene["find"], changed=scene["changed"]), "".join(ms.tree_rows(scene["tree"]))


# ---- the keys --------------------------------------------------------------------------------------------------------------
COLUMNS = (330, 158, 176)       # of a command, its key and its place; the rest is the row's end


def caps(text, cls=""):
    return "".join(f'<span class="k-keycap{cls}"><span>{esc(x)}</span></span>' for x in re.split(r"[ +](?!$)", text)) if text else '<span class="k-body is-none">none</span>'


def says(scene, r):
    """What a row says at its end: what can be done while its key is waited for, what it has while another is asked about, why it stays."""
    if scene["clash"] and scene["clash"]["i"] == r["i"]:
        return scene["clash"]["now"]
    if scene["waiting"] and scene["focused"] == r["i"]:
        return "Esc leaves it, Delete takes it away" if r["is"]["key"] else "Esc leaves it"
    return r["is"]["stays"]


def keys(scene, high):
    """The page of the keys: its heads, that stay as the page moves, then a fold a menu and its commands, as far as `high` goes."""
    cols = "".join(f'<col style="width:{x}px">' for x in COLUMNS) + "<col>"
    heads = "".join(f'<th{" class=is-on" if h == scene["sort"] else ""}>{h}{ic("chevron-down") if h == scene["sort"] else ""}</th>' for h in ("command", "key", "where")) + "<th></th>"
    out = [ms.page_head(scene), f'<table class="k-table is-data s-keys"><colgroup>{cols}</colgroup><tr>{heads}</tr></table>']
    asked, y = scene["clash"], 0
    for g in scene["page"]["groups"]:
        if y > high:
            break
        out.append(fold(g["name"], g["count"], g["open"]))
        y += 32
        trs, ask = [], ""
        for r in g["rows"] if g["open"] else ():
            k, on = r["is"], r["i"] == scene["focused"]
            wanted = asked["key"] if asked and asked["i"] == r["i"] else None
            if wanted:
                ask = pieces.key_wanted(asked["title"], asked["key"], asked["has"], asked["wants"], asked["answers"], asked["then"], ' data-item="own.keys"', " s-clash", f"top:{28 * (len(trs) + 1) + 2}px")
            waits = bool(scene["waiting"]) and on
            cap = ('<span class="k-bind is-waiting" data-item="own.keys">press a key<i class="k-caret" style="margin-left:6px"></i></span>' if waits
                   else f'<span class="k-bind" data-item="own.keys">{caps(wanted, " is-wrong")}</span>' if wanted
                   else caps(k["key"], " is-mod" if r["shipped"] else ""))
            end = (f'<span class="k-reset">{esc(r["shipped"])} as shipped <span class="k-btn k-small" data-item="own.reset">Put back</span></span>' if r["shipped"]
                   else f'<span class="is-say">{esc(says(scene, r))}</span>' if says(scene, r) else "")
            cls = " ".join(x for x in ("is-on" if on else "", "is-mod" if r["shipped"] else "") if x)
            trs.append(f'<tr{f" class={chr(34)}{cls}{chr(34)}" if cls else ""}><td>{ic(k["icon"])}{lit(r["name"], r["lit"])}</td><td>{cap}</td><td class="is-dim">{esc(k["where"])}</td><td class="is-end">{end}</td></tr>')
            y += 28
        if trs:
            out.append(f'<div class="s-in"><table class="k-table is-data s-keys"><colgroup>{cols}</colgroup>{"".join(trs)}</table>{ask}</div>')
    return "".join(out)


# ---- the look, a rule's colours --------------------------------------------------------------------------------------------
def picker(p):
    """A colour's picker as the program has it; under the accent's, what is held of it."""
    held = ()
    if p["state"] is None:
        name, colour, far = p["near"]
        held = ((None, "words", f'{p["words"]:.1f} to 1', f', of {p["least"][0]:g} at the least', p["words"] < p["least"][0]),
                (colour, f"nearest: {name}", f"{far:.2f}", f', of {p["least"][1]:.2f} at the least', far < p["least"][1]))
    return pieces.picker(p["now"], p["shipped"], "" if p["state"] is None else p["state"], p["taken"] if held else (), p["plate"] if held else None, p["least"], held)


def look(scene):
    return ms.page(scene, (), focus=scene["focused"]) + f'<div class="s-pop" style="left:{ACCENT[0]}px;top:{ACCENT[1]}px">{picker(scene["picker"])}</div>'


ACCENT = (437, 144)             # where the accent's picker hangs from its cell, on the page


def colours(scene):
    rows = rows_of(scene)
    at = scene["focused"]
    comb = controls.comb(scene["colours"], frozenset(range(len(scene["colours"]))), (0,), ' data-item="own.colours"', hand=at + 1, changed=[r["i"] + 1 for r in rows if r["shipped"]], per=15, focus=True)
    return (ms.page_head(scene) + f'<div class="s-two"><div>{comb}</div>{picker(scene["picker"])}</div>' + ms.setting(next(r for r in rows if r["i"] == at), "own.colours", (), focus=True))


# ---- the arrangements -----------------------------------------------------------------------------------------------------
def arrangements(scene):
    line = []
    for r in (r for r in rows_of(scene) if not (r["is"] and "kept" in r["is"])):
        if r["is"]:
            line.append(f'<span class="k-input" style="width:208px"><span>{esc(r["is"]["text"])}</span></span>')
        else:
            line.append(f'<span class="k-btn{"" if len(line) == 1 else " is-line"}{" is-off" if r["why"] else ""}">{esc(r["press"])}</span>')
    return ms.page_head(scene) + pieces.arrangements(scene, ' data-item="own.layout"') + f'<div class="s-again s-hand">{"".join(line)}</div>'


# ---- the screensaver's settings, alone --------------------------------------------------------------------------------------
def saver(s):
    """The screensaver's settings in a window of their own, as Windows' own settings ask for them."""
    entries, at = s["entries"], s["at"]
    total = sum(e["minutes"] for e in entries)
    lanes = "".join(f'<i style="--n:{e["minutes"]}"{" class=is-on" if i == at else ""}>{i + 1}</i>' for i, e in enumerate(entries))
    rows = "".join(f'<tr{" class=is-on" if i == at else ""}><td class="is-num is-dim">{i + 1}</td><td><span class="k-file"{" style=color:var(--c-ink)" if i == at else ""}>{esc(e["pattern"])}</span></td>'
                   f'<td>{esc(e["speed"])}</td><td class="is-num">{e["minutes"]} min</td></tr>' for i, e in enumerate(entries))
    fields = "".join(f'<div class="k-set" style="height:{high}px"><div><b>{esc(r["name"])}</b><span>{esc(r["about"])}</span></div><div>{ms.control(r, "", ())}</div></div>' for r, high in zip(s["fields"], FIELDS))
    cols = "".join(f'<col style="width:{x}px">' for x in (26, 329, 130, 91))
    w, h = s["window"]
    return (f'<div class="k-dialog s-alone" data-item="full.scr" style="width:{w:.0f}px;height:{h:.0f}px"><header><p class="k-head">{ic("monitor-play")}Screensaver</p><span class="k-badge">{len(entries)} entries</span>'
            f'<span class="k-badge">{total} min a round</span><span class="k-ctl"><i>{ic("x")}</i></span></header><div><div class="k-lanes">{lanes}</div>'
            f'<table class="k-table is-data"><colgroup>{cols}</colgroup><tr><th class="is-num"></th><th>pattern</th><th>speed</th><th class="is-num">plays for</th></tr>{rows}</table>'
            f'<div class="k-fold is-plain"><span>Entry {at + 1}</span> <small>of {len(entries)}</small></div>{fields}'
            f'<div class="s-btns"><span class="k-btn k-small">Add an entry</span><span class="k-btn k-small"><span>Take entry {at + 1} out</span></span></div>'
            f'<div class="s-shuffle"><span class="k-switch"></span><span class="k-body">Shuffle: the entries play in an order of chance</span></div></div>'
            '<footer><span class="k-body">When Windows starts it, and after how long, stays in its own settings.</span><span class="k-btn is-main">OK</span><span class="k-btn">Cancel</span></footer></div>')


FIELDS = (49, 49, 33, 49, 50)   # how high each has its row (ui/src/compose/chrome/saver_dialog.rs, `FIELDS`)


STYLE = '''<style>
/* what the pages of one's own have beside the kit: where their pieces lie */
.setfig .s-keys{width:100%;table-layout:fixed} .setfig .s-keys td{height:28px;padding-top:0;padding-bottom:0} .setfig .s-keys .k-keycap{vertical-align:middle}
.setfig .s-keys .k-bind{height:24px;margin-left:-6px} .setfig .s-keys td.is-end{text-align:right} .setfig .s-keys .is-say{color:var(--c-ink3)} .setfig .s-keys .k-reset{justify-content:flex-end}
.setfig .s-in{position:relative} .setfig .s-clash{position:absolute;left:330px;width:470px;z-index:2;filter:drop-shadow(0 12px 24px #000)}
.setfig .s-two{display:grid;grid-template-columns:minmax(0,1fr) 348px;gap:28px;align-items:start;padding:10px 0 12px 16px}
.setfig .s-pop{position:absolute;z-index:3}
.setfig .k-minis{padding:10px 0 14px 4px} .setfig .s-hand{padding:8px 0 0 4px;gap:10px}
.setfig .k-body.is-none{color:var(--c-ink3)}
.setfig .s-alone{position:absolute;left:410px;top:180px;background:#0c121e} .setfig .s-alone>div{display:block} .setfig .s-alone .k-lanes{margin-bottom:13px} .setfig .s-alone .k-table{width:100%;table-layout:fixed}
.setfig .s-alone .k-fold{margin:21px 0 0;padding-left:4px} .setfig .s-alone .k-set{display:flex;align-items:center;justify-content:space-between;gap:14px;box-sizing:border-box;padding:0 14px 0 4px}
.setfig .s-alone .k-set>div:nth-of-type(1){display:block;flex:1} .setfig .s-alone .k-set>div>b{display:block} .setfig .s-alone .k-set>div:nth-of-type(2){width:270px;padding:0} .setfig .s-alone .k-set .k-input{flex:1;width:auto}
.setfig .s-btns{display:flex;gap:8px;padding:14px 0 0} .setfig .s-shuffle{display:flex;align-items:center;gap:11px;padding:13px 0 0}
</style>'''


def figures():
    """Each drawing: its name, its markup."""
    s = json.load(open(SCENES, encoding="utf-8"))
    d, snap, cells = ms.figparts()
    under = ms.universe(d, snap, cells)
    b = lambda *of: " ".join(f'<span data-badge="{i}"></span>' for i in of)  # noqa: E731
    # (what the accent colours has the accent of the scene)
    accent = lambda scene: next((f' style="--c-accent:{r["is"]["colour"]}"' for r in rows_of(scene) if r["name"] == "Accent"), "")  # noqa: E731
    fig = lambda name, scene, right, cap: (name, ms.figure(f"mock-own-{name}", under + f"<div{accent(scene)}>{ms.window(left_of(scene), right, bottom=ms.foot(scene['made']))}</div>", cap, []))  # noqa: E731
    k, c, l, r, a, f = (s[x] for x in ("keys", "clash", "look", "colours", "arrangements", "file"))
    changed = next(x for x in rows_of(k) if x["shipped"])
    p = l["picker"]
    now = next(x for x in rows_of(r) if x["shipped"])
    return [
        fig("keys", k, keys(k, 760), f'<b>The keys, one of them waited for.</b> {b("own.keys")} {k["page"]["holds"].capitalize()} in a table, a fold a menu, sorted by the head that is pressed. '
            f'“{esc(changed["name"])}” is on {esc(changed["is"]["key"])}, its shipped key beside it with the way back; a command that stays where it is says why. The table is the key table of this document.'),
        fig("clash", c, keys(c, 760), f'<b>A key two commands want.</b> {b("own.keys")} {esc(c["clash"]["key"])} was pressed for “{esc(c["clash"]["wants"])}”, and “{esc(c["clash"]["has"])}” has it in the same place. '
            'Neither changes until it is answered; under the answers stands what comes of each.'),
        fig("look", l, look(l), f'<b>The look and the dressing.</b> {b("own.look", "own.dressing")} The accent’s picker is open: {esc(p["now"])} is read at {p["words"]:.1f} to 1 on the chrome’s plates, and the nearest colour with a meaning is '
            f'{esc(p["near"][0])}’, {p["near"][2]:.2f} away. A hue at which it could be taken for one of those has its mark outside the ring.'),
        fig("colours", r, colours(r), f'<b>A rule’s colours.</b> {b("own.colours")} The {r["page"]["holds"]} of {esc(r["page"]["of"][1])}, {esc(now["name"].lower())} in {esc(now["is"]["colour"])} in place of {esc(now["shipped"])}: the cells under the window, the '
            'visuals and the readings have it with the next frame.'),
        fig("arrangements", a, arrangements(a), f'<b>The arrangements kept.</b> {b("own.layout")} Each as it stands in a window of this size: the panels, the visuals in the holo blue. The one on screen says so, the one in hand has the line under the tiles, and the last place is for one more.'),
        fig("file", f, ms.page(f, (), focus=f["focused"]), f'<b>The settings’ file, one line of it wrong.</b> {b("own.settings")} It is named with its line and the reason, and stays as it is; the settings are as shipped until it can be read, or until a new one is begun.'),
        ("saver", ms.figure("mock-own-saver", under + saver(s["saver"]), f'<b>The screensaver’s settings, as Windows asks for them.</b> {b("full.scr")} A window of their own, over Windows’ settings and as large as its list: the round it plays as long as its parts last, the entries, the fields of the one in hand. Only OK keeps what was changed.', [])),
    ]


def main():
    page_to = sys.argv[sys.argv.index("--page") + 1] if "--page" in sys.argv else None
    figs = figures()
    spec = open(ms.SPEC, encoding="utf-8", newline="").read()
    if page_to:
        sprite = re.search(r'<svg width="0" height="0"[^>]*>.*?</svg>', spec[spec.index("The icon vocabulary"):], flags=re.S).group(0)
        html = ('<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><base href="file:///' + ms.ROOT.replace(os.sep, "/") + '/ui/"><link rel="stylesheet" href="kit/kit.css"><style>body{margin:0;background:#000;color:#cde}figure{margin:0}.whole-close,figcaption,.clkey{display:none}'
                '.setfig{width:1440px}</style></head><body>' + sprite + ms.STYLE + STYLE + "\n".join(m for _, m in figs) + wires.script() + "</body></html>")
        open(page_to, "w", encoding="utf-8", newline="\n").write(html)
        print(page_to, len(html), [n for n, _ in figs])
        return
    crlf = "\r\n" in spec
    s = spec.replace("\r\n", "\n")
    for i, (name, markup) in enumerate(figs):
        begin, end = MARK.format(name, "begin"), MARK.format(name, "end")
        assert s.count(begin) == 1 and s.count(end) == 1, f"ui/spec.html has no place for the drawing {name}: {begin}"
        s = s[:s.index(begin)] + begin + "\n" + (STYLE + "\n" if i == 0 else "") + markup + "\n" + s[s.index(end):]
    open(ms.SPEC, "w", encoding="utf-8", newline="").write(s.replace("\n", "\r\n") if crlf else s)
    print(f"spec.html: {len(figs)} drawings of one's own, {sum(len(m) for _, m in figs):,} bytes")


if __name__ == "__main__":
    main()
