"""Pieces of the kit that its page (controls_rest.py) and the drawings of the surfaces (mock_own.py) both have, drawn once: the question of a key two
commands want, a colour's picker, an arrangement as a small window. In the classes of ui/kit/kit.css."""
import math

import controls
import pictos
import wires
from controls_rest import esc, hue_ring, polar


def ic(name):
    """An icon of the set, as the kit has it (kit.py)."""
    return f'<svg class="k-icon" aria-hidden="true"><use href="#i-{name}"/></svg>'


def hexa(icon):
    """The mark of a question, or of what a colour means: an icon in a cell."""
    return (f'<span class="k-hex"><svg viewBox="0 0 46 52"><path d="M23,1L45,13.6V38.4L23,51L1,38.4V13.6z"/><path d="M23,5.5L41,15.8V36.2L23,46.5L5,36.2V15.8z" stroke-opacity=".35"/></svg>'
            f'{ic(icon)}</span>')


def change_over(key, has, wants):
    """Two that want one key, as what that is: a change-over switch, the key on its blade. It stands on the one that has it; the way to the other is
    dashed."""
    hot, idle = "var(--c-hot)", "var(--k-chrome2)"
    w = (wires.hidden([(44, 29.5), (77.5 - wires.EDGE, 29.5)], wires.ON, wires.UP, hot) + wires.hole(120.5, 45.5, "color-mix(in srgb,var(--k-chrome2) 90%,transparent)")
         + wires.breaker(77.5, 29.5, 120.5, 13.5, None, hot) + f'<path d="M83.5,31.8L116,43.7" stroke="{hot}" stroke-dasharray="2 3" stroke-opacity=".75"/>'
         + wires.hidden([(124, 13.5), (142, 13.5)], wires.UP, wires.DOWN, hot) + wires.hidden([(124, 45.5), (142, 45.5)], wires.UP, wires.DOWN, idle))
    return (f'<p style="margin-top:12px;position:relative;height:58px"><span class="k-keycap is-large" style="position:absolute;left:0;top:9px"><span>{esc(key)}</span></span>'
            f'<svg class="k-over" width="330" height="58" viewBox="0 0 330 58" style="position:absolute;left:0;top:0">{w}<text x="149" y="17">{esc(has)}</text><text class="is-idle" x="149" y="49">{esc(wants)}</text></svg></p>')


def key_wanted(title, key, has, wants, answers, then, attrs="", cls="", place=""):
    """The question of a key that two want: the switch, the answers, the first of them the one Enter takes, and what comes of each (`then`: pieces,
    each with whether it is stronger)."""
    kinds = [" is-main"] + [""] * (len(answers) - 2) + [" is-quiet"]
    says = "".join(f"<b>{esc(t)}</b>" if strong else esc(t) for strong, t in then)
    return (f'<div class="k-ask{cls}"{attrs}{f" style={chr(34)}{place}{chr(34)}" if place else ""}>{hexa("keyboard")}<b>{esc(title)}</b>{change_over(key, has, wants)}'
            f'<span>{"".join(f"<span class={chr(34)}k-btn{k}{chr(34)}>{esc(a)}</span>" for a, k in zip(answers, kinds))}</span><small>{says}</small></div>')


# ---- a colour, and the hues that are taken
def rgb(h):
    return tuple(int(h[i:i + 2], 16) for i in (1, 3, 5))


def linear(u):
    u /= 255
    return u / 12.92 if u <= .04045 else ((u + .055) / 1.055) ** 2.4


def oklab(h):
    r, g, b = (linear(x) for x in rgb(h))
    p, m, s = (x ** (1 / 3) for x in (.4122214708 * r + .5363325363 * g + .0514459929 * b, .2119034982 * r + .6806995451 * g + .1073969566 * b,
                                      .0883024619 * r + .2817188376 * g + .6299787005 * b))
    return (.2104542553 * p + .7936177850 * m - .0040720468 * s, 1.9779984951 * p - 2.4285922050 * m + .4505937099 * s, .0259040371 * p + .7827717662 * m - .8086757660 * s)


def contrast(a, b):
    a, b = (.2126 * linear(r) + .7152 * linear(g) + .0722 * linear(b_) for r, g, b_ in (rgb(a), rgb(b)))
    return (max(a, b) + .05) / (min(a, b) + .05)


def of_hsv(h, s, v):
    f = lambda n: v - v * s * max(0, min((k := (n + h / 60) % 6), 4 - k, 1))  # noqa: E731
    return "#%02X%02X%02X" % tuple(round(255 * f(n)) for n in (5, 3, 1))


def hsv(c):
    r, g, b = (x / 255 for x in rgb(c))
    hi, lo = max(r, g, b), min(r, g, b)
    d = hi - lo
    h = 0 if d == 0 else 60 * ((g - b) / d % 6) if hi == r else 60 * ((b - r) / d + 2) if hi == g else 60 * ((r - g) / d + 4)
    return h, d / hi if hi else 0, hi


def picker(now, shipped, label="", taken=(), plate=None, least=(0, 0), held=()):
    """A colour's picker: the hues as a ring, the plane of the one chosen in it, its three parts, the shipped one beside it. `taken`: the colours
    that mean something (name, colour): a hue at which the colour chosen would come nearer to one than `least[1]` has a mark in that one's colour
    outside the ring. `plate`: what words in it stand on: below the dashed line they cannot be read (`least[0]` to 1). `held`: what is held of it,
    a line each: (a colour or none, words, the figure, the rest, whether it is too little)."""
    h, s, v = hsv(now)
    marks = ""
    for k in range(120 if taken else 0):
        a = 3 * k
        at = oklab(of_hsv(a, s, v))
        near = min((math.dist(at, oklab(c)), c) for _, c in taken)
        if near[0] < least[1]:
            (x0, y0), (x1, y1) = polar(92, 87, a - 91.6), polar(92, 87, a - 88.4)
            marks += f'<path d="M{x0:.1f},{y0:.1f}A87,87 0 0 1 {x1:.1f},{y1:.1f}" fill="none" stroke="{near[1]}" stroke-width="4"/>'
    x, y = 40 + 104 * s, 40 + 104 * (1 - v)
    cross = (f'<path d="M{x:.1f},40V144M40,{y:.1f}H144" fill="none" stroke="#fff" stroke-opacity=".45"/>'
             f'<rect x="{x - 4.5:.1f}" y="{y - 4.5:.1f}" width="9" height="9" fill="none" stroke="#fff"/>')
    bound = ""
    if plate:
        pts = []
        for i in range(53):
            val = next((x / 200 for x in range(200, -1, -1) if contrast(of_hsv(h, i / 52, x / 200), plate) < least[0]), 0)
            pts.append(f"{40 + 104 * i / 52:.1f},{40 + 104 * (1 - val):.1f}")
        bound = f'<path d="M{"L".join(pts)}" fill="none" stroke="#fff" stroke-opacity=".7" stroke-dasharray="3 3"/>'
    parts = "".join(f'<span class="k-part"><span>{n}</span><i class="k-meter" style="--v:{100 * p / 255:.0f}%;--e:{e}"></i><b>{p}</b></span>' for n, p, e in zip("RGB", rgb(now), ("#ff5a5a", "#46e08a", "#6f8dff")))
    chip = lambda c, o="": f'<span class="k-chip is-on" style="--st:{c};--ink:{controls.on_colour(c)}{o}"><b>{esc(label)}</b></span>'  # noqa: E731
    lines = "".join(f'<span{" class=is-wrong" if wrong else ""}>{f"<i style={chr(34)}background:{c}{chr(34)}></i>" if c else ""}<span>{esc(words)} <b>{esc(figure)}</b>{esc(rest)}</span></span>' for c, words, figure, rest, wrong in held)
    return (f'<div class="k-colours" style="--hue:hsl({h:.0f} 100% 50%)"><div class="is-ring"><div class="is-plane"></div><svg width="184" height="184" viewBox="0 0 184 184">{hue_ring(h)}{marks}{bound}{cross}</svg></div>'
            f'<div><span style="display:flex;gap:4px;justify-content:center">{chip(now)}{chip(shipped, ";opacity:.55")}</span>{parts}'
            f'<span class="k-input"><span class="k-n" style="font-size:12px">{now.upper()}</span></span><span class="k-btn k-small{"" if now.upper() != shipped.upper() else " is-off"}">Put back</span></div>'
            f'{f"<div class={chr(34)}k-least{chr(34)}>{lines}</div>" if lines else ""}</div>')


# ---- an arrangement as a small window
MINI = (208, 117)
STRIP = 44                  # how high the strip over a window is


def mini(window, panels, picture):
    """An arrangement as a small window: each panel's outline where it stands, `picture` (by the panel, its side and its colour) in it; the visual
    that has the window's middle warm. `panels`: what each is, where it is (x, y, wide, high) and of what kind ("", "vis" or "mid")."""
    w, h = MINI
    k = min(w / window[0], h / window[1])
    dx, dy = math.floor((w - window[0] * k) / 2), math.floor((h - window[1] * k) / 2)
    on = lambda v, by: math.floor(v * k + .5) + by  # noqa: E731
    s = []
    for of, (x, y, pw, ph), kind in panels:
        x0, y0, x1, y1 = on(x, dx), on(y, dy), on(x + pw, dx), on(y + ph, dy)
        ink = {"vis": "var(--c-holo)", "mid": "var(--c-hot)"}.get(kind, "var(--k-chrome2)")
        # (on black of its own: what stands behind it does not show through)
        s.append(f'<rect x="{x0}" y="{y0}" width="{x1 - x0}" height="{y1 - y0}" fill="#000"/>'
                 f'<rect x="{x0 + .5}" y="{y0 + .5}" width="{x1 - x0 - 1}" height="{y1 - y0 - 1}" fill="{ink}" fill-opacity="{".08" if kind == "mid" else ".10"}" stroke="{ink}" stroke-opacity=".8"/>')
        d = math.floor(min(12, x1 - x0 - 5, y1 - y0 - 4))
        if d >= 6:
            s.append(picture(of, (x0 + x1 - d) / 2, (y0 + y1 - d) / 2, d, ink))
    strip = f'<path d="M{dx},{on(STRIP, dy)}.5H{dx + round(window[0] * k)}" stroke="var(--k-chrome2)" stroke-opacity=".5"/>'
    # (in a group: a page takes a picture with a pictogram right in it for an icon, and draws it as large as a word)
    return f'<svg class="k-mini" width="{w}" height="{h}" viewBox="0 0 {w} {h}" fill="none">{strip}<g>{"".join(s)}</g></svg>'


def one_more():
    """The place of one more."""
    w, h = MINI
    return (f'<svg class="k-mini is-more" width="{w}" height="{h}" viewBox="0 0 {w} {h}" fill="none" stroke="var(--k-chrome2)"><rect x=".5" y=".5" width="{w - 1}" height="{h - 1}" stroke-dasharray="3 3" stroke-opacity=".7"/>'
            f'<path d="M{w // 2}.5,{h // 2 - 10}v21M{w // 2 - 10},{h // 2}.5h21"/></svg>')


def minis(tiles, attrs="", focus=False):
    """Arrangements side by side: (its window, its name, what it holds, whether it is in hand, whether it is on screen); `focus`: the keys are on them."""
    here = f'<small>{ic("check")}on screen</small>'
    return (f'<div class="k-minis{" is-keyed" if focus else ""}"{attrs}>' + "".join(f'<div{" class=is-on" if hand else ""}>{svg}<b>{esc(name)}{here if shown else ""}</b><span>{esc(holds)}</span></div>' for svg, name, holds, hand, shown in tiles) + "</div>")


def picture(of, x, y, side, ink):
    """A panel's pictogram, `side` a side: a visual's is its lamp's (pictos.py)."""
    if not of["vis"]:
        return f'<use href="#i-{of["icon"]}" x="{x:.1f}" y="{y:.1f}" width="{side:.1f}" height="{side:.1f}" style="color:{ink}"/>'
    drawn = next(d for item, _, d in pictos.VISUALS if item == of["vis"]).replace("#fff", ink)
    return (f'<svg x="{x:.1f}" y="{y:.1f}" width="{side:.1f}" height="{side:.1f}" viewBox="0 0 24 24" fill="none" stroke="{ink}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">'
            f'{drawn}</svg>')


def arrangements(scene, attrs=""):
    """The arrangements of a scene of the program's (ui/data/own.json), as its page has them."""
    rows = [r for g in scene["page"]["groups"] for r in g["rows"] if r["is"] and "kept" in r["is"]]
    tiles = []
    for k, r in enumerate(rows):
        m = scene["minis"][k] if k < len(scene["minis"]) else None
        kind = lambda p: "mid" if p["middle"] else "vis" if p["vis"] else ""  # noqa: E731
        svg = mini(m["window"], [(p, p["at"], kind(p)) for p in m["panels"]], picture) if r["is"]["kept"] else one_more()
        tiles.append((svg, r["name"], r["about"], k == scene["tile"], r["is"]["here"]))
    return minis(tiles, attrs, scene["focused"] == scene["tile"])
