"""Figure 1 of roadmap.md: the programme as a directed graph, as one SVG.

A spine of numbered steps runs from left to right through the first two horizons. The search
and the other rules fork off it below, the ladders of targets continue both lines, and the tracks
of research branch off where the steps that they need are done. Every label, every edge and the
lane of every track are read from the tables of roadmap.md; the script types none of them. It
checks the document against itself while it reads, and stops where a table and a heading differ.

Laid out for a full page in landscape: 1200 px stand for 240 mm, so that 11 px are 6.2 pt.

Usage:  python -I -X utf8 research/tools/roadmap_fig.py      (from the folder of the crate)
Writes roadmap.svg beside roadmap.md.
"""
import colorsys
import os
import re
import sys
from xml.sax.saxutils import escape

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ddfig as dd  # noqa: E402
from ddfig import Svg  # noqa: E402

HERE = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DOC = os.path.join(HERE, "roadmap.md")
OUT = os.path.join(HERE, "roadmap.svg")

W, M = 1200, 28
INK, GREY, HAIR, EDGE, CAP = "#2b3440", "#667380", "#e4e9ef", "#a9b6c3", "#55626f"
# The palette: five soft pastels, as the author of the crate gave them. Each is the fill of its hue.
BASE = {1: "#FDDFDF",      # pink: horizon 1
        2: "#DEF3FD",      # light blue: horizon 2
        3: "#F0DEFD",      # purple: horizon 3, the tracks of research
        4: "#DEFDE0",      # green: beyond the horizons
        5: "#FCF7DE"}      # yellow: a step that is begun
NAME = {1: "pink", 2: "blue"}     # how the key calls the colours of the steps


def tone(colour, sat, light):
    """The hue of `colour` at another saturation and lightness."""
    r, g, b = (int(colour[k:k + 2], 16) / 255 for k in (1, 3, 5))
    hue = colorsys.rgb_to_hls(r, g, b)[0]
    return "#%02x%02x%02x" % tuple(round(255 * v) for v in colorsys.hls_to_rgb(hue, light, sat))


def luminance(colour):
    v = [int(colour[k:k + 2], 16) / 255 for k in (1, 3, 5)]
    v = [x / 12.92 if x <= 0.03928 else ((x + 0.055) / 1.055) ** 2.4 for x in v]
    return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2]


def contrast(a, b):
    la, lb = sorted((luminance(a), luminance(b)), reverse=True)
    return (la + 0.05) / (lb + 0.05)


def hue_of(fill):
    """The tones of one hue. `fill` is for shapes; `c`, for lines and outlines, is the lightest tone
    of the hue that still stands 2.4 : 1 against white, so that a green line is seen as well as a
    purple one; `dark` is for words, on the fill or on white; `wash` is for the ground. No word is
    set in white: on a pastel fill it would not be read."""
    light = 0.72
    while contrast("#ffffff", tone(fill, 0.34, light)) < 2.4:      # low saturation: an outline, not an accent
        light -= 0.01
    dark = tone(fill, 0.50, 0.28)
    assert contrast(fill, dark) >= 4.5, "words would not be read on " + fill
    return dict(fill=fill.lower(), c=tone(fill, 0.34, light), dark=dark, tint=fill.lower(), wash=dd.mix(fill.lower(), "#ffffff", 0.72))


HZ = {k: hue_of(v) for k, v in BASE.items()}
NEUTRAL = dict(fill="#e9edf1", c="#9aa7b4", dark=INK)                                             # the step beside all others
SANS = "'Helvetica Neue', Helvetica, Arial, sans-serif"
SERIF = "Georgia, 'Times New Roman', serif"
R, RT, RL = 22.0, 7.0, 12.0          # radius of a step, of a rung, of the first node of a track
PITCH, TIER, LANE = 124.0, 72.0, 44.0
STATES = ["not begun", "begun", "first version", "at scale"]     # the states of a step, in their order
STATE_HUE = {"begun": HZ[5], "first version": HZ[1], "at scale": HZ[2]}


class Fig(Svg):
    """The canvas of ddfig, with the two kinds of text that the style adds: capitals set wide, and
    a serif for the caption. Both are entered in the audit of the layout like any other text."""

    def caps(self, x, y, s, size=11.2, fill=INK, spacing=1.4, anchor="start", weight="bold"):
        w = dd.text_width(s, size, weight == "bold") + spacing * len(s)
        a = f' font-weight="{weight}"' if weight else ""
        a += f' text-anchor="{anchor}"' if anchor != "start" else ""
        self.o.append(f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{fill}" letter-spacing="{spacing}"{a}>{escape(s)}</text>')
        dx = -w if anchor == "end" else -w / 2 if anchor == "middle" else 0.0
        self._texts.append(dict(box=(x + dx, y - dd.ASCENT * size, x + dx + w, y + dd.DESCENT * size), s=s, halo=False, check=True))
        return w

    def serif(self, x, y, s, size=13.2, fill=CAP):
        w = dd.text_width(s, size) * 1.07
        self.o.append(f'<text x="{x:.1f}" y="{y:.1f}" font-family="{SERIF}" font-size="{size}" fill="{fill}">{escape(s)}</text>')
        self._texts.append(dict(box=(x, y - dd.ASCENT * size, x + w, y + dd.DESCENT * size), s=s, halo=False, check=True))

    def node(self, x, y, n, hue, r=R, size=16):
        self.circle(x, y, r, fill=hue["fill"], stroke=hue["c"], sw=1.6)
        self.text(x, y + size * 0.36, str(n), size=size, weight="bold", anchor="middle", fill=hue["dark"], check=False)

    def ring(self, x, y, colour):
        self.circle(x, y, RT, fill="#ffffff", stroke=colour, sw=2.2)

    def go(self, x1, y1, x2, y2, colour=EDGE, sw=1.6, dash=None, arrow=True):
        self.line(x1, y1, x2, y2, stroke=colour, sw=sw, dash=dash, arrow=arrow)


# ---- the document ----------------------------------------------------------------------------------

def plain(s):
    """A cell of a table as text: links reduced to their words."""
    s = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", s)
    return re.sub(r"\s+", " ", s).strip()


def table(text, head):
    """The rows of the table whose header line begins with `head`."""
    lines = text.split("\n")
    at = [i for i, l in enumerate(lines) if l.startswith(head)]
    if len(at) != 1:
        raise SystemExit("table not found, or found twice: " + head)
    rows = []
    for l in lines[at[0] + 2:]:
        if not l.startswith("|"):
            break
        rows.append([plain(c) for c in l.strip().strip("|").split(" | ")])
    return rows


def section(text, title):
    i = text.index("\n## " + title)
    j = text.find("\n## ", i + 4)
    return text[i:j if j > 0 else len(text)]


def numbers(s, word):
    """The numbers that follow `word` or its plural in s: 'tracks 4 and 5' gives [4, 5]."""
    out = []
    for m in re.finditer(r"(?i)\b%ss? ((?:\d+[a-z]?(?:, | and | to )?)+)" % word, s):
        got = re.findall(r"\d+", m.group(1))
        if " to " in m.group(1) and len(got) == 2:
            got = [str(n) for n in range(int(got[0]), int(got[1]) + 1)]
        out += [int(n) for n in got]
    return out


def lower_first(s):
    return s[:1].lower() + s[1:]


def state_of(cell):
    """The state that a cell of the table names: it begins with one, and may go on with a word on
    what there is ('begun: the solver')."""
    for s in sorted(STATES, key=len, reverse=True):
        if cell == s or cell.startswith(s + ":"):
            return s
    return None


def load():
    text = open(DOC, encoding="utf-8").read()
    d = {}
    d["horizons"] = [(int(r[0].split(".")[0]), r[0].split(". ", 1)[1], r[1]) for r in table(text, "| Horizon | What is built |")]
    d["steps"] = {int(r[0].split(".")[0]): (r[0].split(". ", 1)[1], r[1], r[2], r[3]) for r in table(text, "| Step | First version | At scale | State |")}
    for n, v in d["steps"].items():
        if state_of(v[3]) is None:
            raise SystemExit("step %d has a state that is none of: %s" % (n, ", ".join(STATES)))
    m = re.search(r"state of each step on (\d{4}-\d{2}-\d{2})", text)
    if not m:
        raise SystemExit("the document does not say on which day the states of the steps were recorded")
    d["state_day"] = m.group(1)
    d["tracks"] = [(int(r[0].split(".")[0]), r[0].split(". ", 1)[1], r[1], r[2]) for r in table(text, "| Track | Can begin when |")]
    d["circuits"] = [(int(r[0]), r[1], int(r[2]), r[4]) for r in table(text, "| Tier | Name | Horizon | Circuits |")]
    d["rules"] = [(int(r[0]), r[1], int(r[2]), "") for r in table(text, "| Tier | Name | Horizon | Rules |")]
    d["proof"] = [(r[0], int(r[1])) for r in table(text, "| Level | Horizon |")]
    d["units"] = [(r[0].split(". ", 1)[0], r[0].split(". ", 1)[1], r[2]) for r in table(text, "| Unit | Claims |")]
    beyond = section(text, "7. Directions without an end")
    d["directions"] = [m.group(2) for m in re.finditer(r"(?m)^(\d+)\. \*\*(.+?)\.\*\*", beyond)]

    # ---- what each step needs: the table of the steps in their first versions, its sub-steps joined
    need, soft, beside = {n: set() for n in d["steps"]}, {}, {}
    for r in table(text, "| Step | Needs | Can run beside |"):
        n = int(re.match(r"\d+", r[0]).group(0))
        if "whatever" in r[1]:
            beside[n] = "needs %s; runs beside %s; %s" % (r[1], r[2], r[3])
            continue
        for clause in r[1].split(";"):
            got = {int(x) for x in re.findall(r"(?<![\w.])(\d+)[a-g]?(?!\w)", clause)} - {n}
            if "orders" in clause:
                soft.setdefault(n, []).append((sorted(got)[0], re.sub(r"^\s*step \d+\s+", "", clause).strip()))
            else:
                need[n] |= got
    above = {}

    def ancestors(n):
        if n not in above:
            above[n] = set()
            for a in need[n]:
                above[n] |= {a} | ancestors(a)
        return above[n]
    for n in need:                      # keep only the needs that no other need implies
        need[n] = {a for a in need[n] if not any(a in ancestors(b) for b in need[n] if b != a)}
    d["need"], d["soft"], d["beside"] = need, soft, beside
    d["depth"] = {n: len(ancestors(n)) for n in need}

    # ---- the document against itself
    heads = {int(n): t for n, t in re.findall(r"(?m)^### Step (\d+)\. (.+)$", text)}
    if heads != {n: v[0] for n, v in d["steps"].items()}:
        raise SystemExit("the table of the steps and the headings of the steps differ")
    track_heads = [int(n) for n in re.findall(r"(?m)^### Track (\d+)\. ", text)]
    if track_heads != [t[0] for t in d["tracks"]]:
        raise SystemExit("the table of the tracks and the headings of the tracks differ")
    if [h[0] for h in d["horizons"]] != [1, 2, 3]:
        raise SystemExit("three horizons were expected")
    for name in ("circuits", "rules"):
        if [r[0] for r in d[name]] != list(range(len(d[name]))):
            raise SystemExit("the tiers of the %s are not numbered from 0" % name)
    d["unit_of"] = {}
    for letter, _, rests in d["units"]:
        for n in numbers(rests, "track"):
            if n not in track_heads:
                raise SystemExit("unit %s rests on a track that does not exist" % letter)
            d["unit_of"].setdefault(n, []).append(letter)
        if [n for n in numbers(rests, "step") if n not in heads]:
            raise SystemExit("unit %s rests on a step that does not exist" % letter)
    if [n for n in track_heads if n not in d["unit_of"]]:
        raise SystemExit("a track has no unit of publication that rests on it")
    if len(d["directions"]) != len(re.findall(r"(?m)^\d+\. \*\*", beyond)):
        raise SystemExit("a direction could not be read")
    d["h1"] = set(numbers(d["horizons"][0][2], "step"))     # the steps whose first versions are horizon 1
    return d


def plan(d):
    """Which line each step and each track is drawn on. The layout below was designed for one shape
    of programme: a spine in horizon 1, one line that forks off it, tracks that branch off the
    spine or begin at once. A document of another shape stops the script here."""
    need, h1 = d["need"], d["h1"]
    spine = sorted((n for n in h1 if need[n] or any(n in need[m] for m in need)), key=lambda n: d["depth"][n])
    for a, b in zip(spine, spine[1:]):
        if need[b] != {a}:
            raise SystemExit("the steps of horizon 1 are no chain any more: redesign the figure")
    alone = sorted(n for n in h1 if n not in spine)
    fork = sorted((n for n in d["steps"] if n not in h1 and n not in d["beside"]), key=lambda n: d["depth"][n])
    if not fork or need[fork[0]] != {spine[-2]} or any(need[b] != {a} for a, b in zip(fork, fork[1:])):
        raise SystemExit("the steps beyond horizon 1 no longer fork off the spine as one chain: redesign the figure")
    if len(alone) != 1 or len(d["beside"]) != 1:
        raise SystemExit("one step without needs and one step beside all others were expected: redesign the figure")
    up, down = [], []
    for n, name, begins, first in d["tracks"]:
        steps = numbers(begins, "step")
        if begins.startswith("at once"):
            parts = [p.strip() for p in begins.split(";")]
            down.append(dict(n=n, name=name, first=first, begin="begins **at once**" + parts[0][len("at once"):],
                             join=(steps[0], parts[1]) if steps and len(parts) > 1 else None))
        else:
            src = max(steps, key=lambda s: d["depth"][s])
            if src not in spine:
                raise SystemExit("track %d begins after a step that is not on the spine: redesign the figure" % n)
            up.append(dict(n=n, name=name, first=first, begin="begins when " + begins, src=src))
    up.sort(key=lambda t: (-d["depth"][t["src"]], t["n"]))           # nearest the spine: the latest to begin
    down.sort(key=lambda t: (d["depth"][t["join"][0]] if t["join"] else 0, t["n"]))
    return dict(spine=spine, alone=alone[0], fork=fork, last=list(d["beside"])[0], up=up, down=down)


# ---- parts of the page -----------------------------------------------------------------------------

def state_dot(svg, x, y, state, r=3.6):
    if state == "not begun":
        svg.circle(x, y, r - 0.6, fill="#ffffff", stroke=EDGE, sw=1.4)
    else:
        svg.circle(x, y, r, fill=STATE_HUE[state]["c"])


def badge(svg, x, y, cell, anchor="middle", measure=False):
    """The state of a step as a badge with its top at y: a dot in the colour of the state, and the
    words of the table. Returns its width."""
    state = state_of(cell)
    w, h = dd.text_width(cell, 10.5) + 27.0, 17.0
    x0 = x - w / 2 if anchor == "middle" else x
    if not measure:
        hue = STATE_HUE.get(state)
        svg.rect(x0, y, w, h, fill=hue["fill"] if hue else "#ffffff", stroke=hue["c"] if hue else EDGE, sw=1, rx=8.5)
        state_dot(svg, x0 + 10, y + h / 2, state)
        svg.text(x0 + 18.5, y + 12.3, cell, size=10.5, fill=GREY if state == "not begun" else INK)
    return w


def step_label(svg, x, y, d, n, width=PITCH - 16, measure=False):
    """The state of the step as a badge, then its name, its first version and, in the colour of
    horizon 2, the same step at scale. Returns the height of the block."""
    name, first, scale, state = d["steps"][n]
    blocks = [(dd.wrap(name, 12.5, width, True), 12.5, "bold", INK, 14.4),
              (dd.wrap(first, 11, width), 11, None, GREY, 13.2),
              (dd.wrap("at scale: " + lower_first(scale), 11, width), 11, None, HZ[2]["dark"], 13.2)]
    badge(svg, x, y - 4, state, measure=measure)
    h, yy = 20.0, y
    for lines, size, weight, fill, lead in blocks:
        for l in lines:
            if not measure:
                svg.text(x, yy + h + size * 0.74, l, size=size, weight=weight, fill=fill, anchor="middle", max_width=width)
            h += lead
        h += 3.0
    return h


def rung_label(svg, x, y, name, mark, width=TIER - 6, measure=False):
    lines = dd.wrap(name, 11, width)
    h = 0.0
    for l in lines:
        if not measure:
            svg.text(x, y + h + 8.2, l, size=11, fill=INK, anchor="middle", max_width=width)
        h += 13.0
    if mark:
        if not measure:
            svg.text(x, y + h + 8.2, mark, size=10.5, fill=GREY, anchor="middle")
        h += 13.0
    return h


def track_lane(svg, d, t, xs, y, x_end):
    """One track: its first node, its line to the unit in which it is made public, and its words."""
    c = HZ[3]
    svg.node(xs, y, t["n"], c, r=RL, size=12.5)
    svg.go(xs + RL + 2, y, x_end, y, colour=c["c"], sw=1.6)
    x = xs + RL + 9
    w = svg.text(x, y - 8, t["name"], size=12.5, weight="bold", fill=INK)
    svg.text(x + w + 9, y - 8, t["first"], size=11, fill=GREY)
    svg.text(x, y + 17, t["begin"], size=11, fill=c["dark"])
    letters = " ".join(d["unit_of"][t["n"]])
    svg.rect(x_end + 6, y - 11, 22, 22, fill=c["fill"], stroke=c["c"], sw=1.4, rx=4)
    svg.text(x_end + 17, y + 4.5, letters, size=12.5, weight="bold", anchor="middle", fill=c["dark"], check=False)


def key_row(svg, y, h, key, draw):
    """A row under the graph, as in a table: a key in capitals at the left, entries to its right."""
    svg.line(M, y, W - M, y, stroke=HAIR, sw=1, check=False)
    lines = key.split("\n")
    yy = y + h / 2 + 4 - (len(lines) - 1) * 7
    for l in lines:
        svg.caps(M, yy, l, size=10.5, fill=GREY, spacing=1.2)
        yy += 14
    draw(y)


def build():
    d = load()
    p = plan(d)
    svg = Fig(W, margin=M, font=SANS)
    x_end, x_key = W - M - 30.0, 176.0
    X = {n: 86.0 + i * PITCH for i, n in enumerate(p["spine"])}
    X[p["alone"]] = X[p["spine"][0]]
    x_border = X[p["spine"][-1]] + PITCH / 2
    for i, n in enumerate(p["fork"]):
        X[n] = x_border + 70.0 + i * PITCH
    c_tiers = [t for t in d["circuits"] if t[2] > 1]            # the rungs beyond horizon 1
    r_tiers = [t for t in d["rules"] if t[2] > 1]
    xc = [X[p["spine"][-1]] + 100.0 + i * TIER for i in range(len(c_tiers))]
    xr = [X[p["fork"][-1]] + 100.0 + i * (TIER - 6) for i in range(len(r_tiers))]

    # ---- heights, from the words
    y_lane0 = 172.0
    up_y = {t["n"]: y_lane0 + (len(p["up"]) - 1 - i) * LANE for i, t in enumerate(p["up"])}
    y_spine = y_lane0 + (len(p["up"]) - 1) * LANE + 72.0
    h_spine = max([step_label(svg, 0, 0, d, n, measure=True) for n in p["spine"]] + [rung_label(svg, 0, 0, t[1], "by hand" if "made by hand" in t[3] else None, measure=True) for t in c_tiers])
    y_fork = y_spine + R + 14 + h_spine + 16 + R
    h_fork = max([step_label(svg, 0, 0, d, n, measure=True) for n in p["fork"] + [p["alone"]]] + [rung_label(svg, 0, 0, t[1], None, width=TIER - 12, measure=True) for t in r_tiers])
    y_ground = y_fork + R + 14 + h_fork + 8
    down_y = {t["n"]: y_ground + 30 + i * LANE for i, t in enumerate(p["down"])}
    y_wash = max(down_y.values()) + 26.0

    # ---- the ground under the two lines of steps: the horizons that follow one another. The tracks
    # lie outside it, above and below, because they run beside both.
    svg.rect(M, y_spine - 46, x_border - M, y_ground - y_spine + 46, fill=HZ[1]["wash"])
    svg.rect(x_border, y_spine - 46, W - M - x_border, y_ground - y_spine + 46, fill=HZ[2]["wash"])

    # ---- title and the bands
    svg.caps(M, 40, "ROADMAP: THREE HORIZONS OF LOGIC SYNTHESIS IN CELLULAR AUTOMATA", size=18, spacing=1.4)
    n_rungs = len(d["circuits"]) + len(d["rules"]) + len(d["proof"])
    svg.text(M, 62, "%d steps, each in a first version and at scale; %d tracks of research that branch off; %d rungs of targets; %d units of publication; %d directions without an end"
             % (len(d["steps"]), len(d["tracks"]), n_rungs, len(d["units"]), len(d["directions"])), size=13, fill=GREY)
    svg.line(M, 74, W - M, 74, stroke=INK, sw=1.6)
    for (n, name, _), (x0, x1) in zip(d["horizons"][:2], [(M, x_border - 5), (x_border + 5, W - M)]):
        svg.rect(x0, 88, x1 - x0, 26, fill=HZ[n]["fill"], stroke=HZ[n]["c"], sw=0.8, rx=4)
        svg.caps(x0 + 14, 105.5, "HORIZON %d \u2014 %s" % (n, name.upper()), fill=HZ[n]["dark"], spacing=1.5)
    n3, name3, _ = d["horizons"][2]
    svg.rect(M, 119, W - 2 * M, 24, fill=HZ[3]["fill"], stroke=HZ[3]["c"], sw=0.8, rx=4)
    w = svg.caps(M + 14, 135.5, "HORIZON %d \u2014 %s" % (n3, name3.upper()), fill=HZ[3]["dark"], spacing=1.5)
    svg.text(M + 14 + w + 14, 135.5, "tracks of research branch off as soon as the steps that they need are done, and run beside the other two horizons",
             size=11.3, fill=HZ[3]["dark"], check=False)

    # ---- the spine
    last_x = xc[-1] if xc else X[p["spine"][-1]]
    stops = [(X[n], R) for n in p["spine"]] + [(x, RT) for x in xc]
    for (xa, ra), (xb, rb) in zip(stops, stops[1:]):
        svg.line(xa + ra, y_spine, xb - rb, y_spine, stroke=HAIR, sw=3)
        svg.go(xa + ra + 4, y_spine, xb - rb - 6, y_spine)
    svg.go(last_x + RT + 5, y_spine, x_end, y_spine, colour=HZ[4]["c"], sw=1.6, dash="5 4")
    svg.text(x_end - 8, y_spine - 9, "beyond the horizons", size=11, fill=HZ[4]["dark"], anchor="end")
    for n in p["spine"]:
        svg.node(X[n], y_spine, n, HZ[1])
        step_label(svg, X[n], y_spine + R + 14, d, n)
    for x, (tier, name, hz, mark) in zip(xc, c_tiers):
        svg.ring(x, y_spine, HZ[hz]["c"])
        rung_label(svg, x, y_spine + RT + 9, name, "by hand" if "made by hand" in mark else None)
    if xc:
        svg.text((xc[0] + xc[-1]) / 2, y_spine - 15, "the ladder of circuits, tier %d to tier %d" % (c_tiers[0][0], c_tiers[-1][0]),
                 size=11, fill=HZ[2]["dark"], anchor="middle")

    # ---- the line that forks off: the search, and the other rules
    src = p["spine"][-2]
    x_drop = (X[src] + X[p["spine"][-1]]) / 2
    f0 = p["fork"][0]
    svg.circle(x_drop, y_spine, 3.2, fill=EDGE)
    svg.line(x_drop, y_spine, x_drop, y_fork, stroke=EDGE, sw=1.6)
    svg.go(x_drop, y_fork, X[f0] - R - 6, y_fork)
    for who, word in d["soft"].get(f0, []):
        svg.line(X[who] + R + 4, y_fork, x_drop, y_fork, stroke=EDGE, sw=1.6, dash="5 4")
        svg.text((X[who] + R + x_drop) / 2, y_fork - 8, word, size=11, fill=GREY, anchor="middle")
    stops = [(X[n], R) for n in p["fork"]] + [(x, RT) for x in xr]
    for (xa, ra), (xb, rb) in zip(stops, stops[1:]):
        svg.line(xa + ra, y_fork, xb - rb, y_fork, stroke=HAIR, sw=3)
        svg.go(xa + ra + 4, y_fork, xb - rb - 6, y_fork)
    svg.node(X[p["alone"]], y_fork, p["alone"], HZ[1])
    step_label(svg, X[p["alone"]], y_fork + R + 14, d, p["alone"])
    for n in p["fork"]:
        svg.node(X[n], y_fork, n, HZ[2])
        step_label(svg, X[n], y_fork + R + 14, d, n)
    for x, (tier, name, hz, _) in zip(xr, r_tiers):
        svg.ring(x, y_fork, HZ[hz]["c"])
        rung_label(svg, x, y_fork + RT + 9, name, None, width=TIER - 12)
    if xr:
        svg.text((xr[0] + xr[-1]) / 2, y_fork - 15, "the ladder of rules, tier %d to tier %d" % (r_tiers[0][0], r_tiers[-1][0]),
                 size=11, fill=HZ[2]["dark"], anchor="middle")

    # ---- the tracks that branch off the spine, above it
    for s in sorted({t["src"] for t in p["up"]}):
        mine = [t for t in p["up"] if t["src"] == s]
        x_rise = X[s] + 34.0
        top = min(up_y[t["n"]] for t in mine)
        svg.circle(x_rise, y_spine, 3.2, fill=HZ[3]["c"])
        svg.line(x_rise, y_spine, x_rise, top, stroke=HZ[3]["c"], sw=1.6)
        for t in mine:
            svg.line(x_rise, up_y[t["n"]], x_rise + 36 - RL, up_y[t["n"]], stroke=HZ[3]["c"], sw=1.6)
            track_lane(svg, d, t, x_rise + 36, up_y[t["n"]], x_end)

    # ---- the tracks that begin at once, below
    for t in p["down"]:
        y = down_y[t["n"]]
        xs = X[p["spine"][0]]
        track_lane(svg, d, t, xs, y, x_end)
        if t["join"]:
            xj = X[t["join"][0]]
            svg.circle(xj, y, 4.2, fill="#ffffff", stroke=HZ[3]["c"], sw=1.8)
            svg.text(xj + 9, y + 17, t["join"][1], size=11, fill=HZ[3]["dark"])

    # ---- how to read the graph, in the room that the tracks leave at the upper left
    kx, ky = M + 4, y_lane0 - 6
    svg.caps(kx, ky + 4, "HOW TO READ", size=10.5, fill=GREY, spacing=1.2)
    rows = [("steps", "a step: %s if its first version is horizon 1, %s if horizon 2" % (NAME[1], NAME[2])),
            ("ring", "a rung of a ladder of targets"),
            ("needs", "the second needs the first; dashed: the first only orders it"),
            ("track", "a track of research, and the unit in which it is made public"),
            ("join", "where a later step joins a track that began before it")]
    yy = ky + 26
    for kind, words in rows:
        if kind == "steps":
            svg.circle(kx + 8, yy - 4, 7, fill=HZ[1]["fill"], stroke=HZ[1]["c"], sw=1.4)
            svg.circle(kx + 26, yy - 4, 7, fill=HZ[2]["fill"], stroke=HZ[2]["c"], sw=1.4)
        elif kind == "ring":
            svg.circle(kx + 17, yy - 4, 6, fill="#ffffff", stroke=HZ[2]["c"], sw=2)
        elif kind == "needs":
            svg.go(kx, yy - 7, kx + 34, yy - 7)
            svg.line(kx, yy + 1, kx + 34, yy + 1, stroke=EDGE, sw=1.6, dash="5 4")
        elif kind == "track":
            svg.circle(kx + 6, yy - 4, 6, fill=HZ[3]["fill"], stroke=HZ[3]["c"], sw=1.4)
            svg.line(kx + 12.7, yy - 4, kx + 22, yy - 4, stroke=HZ[3]["c"], sw=1.6)
            svg.rect(kx + 23, yy - 10, 12, 12, fill=HZ[3]["fill"], stroke=HZ[3]["c"], sw=1.4, rx=3)
        else:
            svg.line(kx, yy - 4, kx + 34, yy - 4, stroke=HZ[3]["c"], sw=1.6)
            svg.circle(kx + 17, yy - 4, 4.2, fill="#ffffff", stroke=HZ[3]["c"], sw=1.8)
        for l in dd.wrap(words, 11, 262):
            svg.text(kx + 46, yy, l, size=11, fill=GREY)
            yy += 13.2
        yy += 6.5

    # ---- a unit that rests on steps alone: a bracket over them
    for letter, name, rests in d["units"]:
        if numbers(rests, "track"):
            continue
        on = [n for n in numbers(rests, "step") if n in p["spine"]]
        x0, x1 = X[min(on)], X[max(on)]
        yb = y_spine - R - 16
        c = HZ[1]
        for seg in ((x0, yb + 8, x0, yb), (x0, yb, x1, yb), (x1, yb, x1, yb + 8), ((x0 + x1) / 2, yb, (x0 + x1) / 2, yb - 8)):
            svg.line(*seg, stroke=c["c"], sw=1.4)
        label = "unit %s: %s" % (letter, name)
        bw = dd.text_width(label, 12.5, True) + 28
        svg.rect((x0 + x1) / 2 - bw / 2, yb - 8 - 30, bw, 30, fill=c["tint"], stroke=c["c"], sw=1.2, rx=5)
        svg.text((x0 + x1) / 2, yb - 8 - 10.5, label, size=12.5, weight="bold", fill=c["dark"], anchor="middle")

    # ---- the step that runs beside all others
    n = p["last"]
    y = y_wash + 30.0
    name, first, scale, state = d["steps"][n]
    xs = X[p["spine"][0]]
    svg.node(xs, y, n, NEUTRAL)
    svg.go(xs + R + 4, y, x_end, y, colour=NEUTRAL["c"])
    x = xs + R + 10
    w = svg.text(x, y - 9, name, size=12.5, weight="bold", fill=INK)
    w += badge(svg, x + w + 10, y - 9 - 12.3, state, anchor="start") + 10
    w += svg.text(x + w + 9, y - 9, first, size=11, fill=GREY) + 9
    svg.text(x + w + 9, y - 9, "at scale: " + lower_first(scale), size=11, fill=HZ[2]["dark"])
    svg.text(x, y + 18, d["beside"][n], size=11, fill=GREY)

    # ---- the rows under the graph
    y = y + 40.0

    def units(y0):
        cw = (W - M - x_key) / len(d["units"])
        for i, (letter, name, rests) in enumerate(d["units"]):
            x = x_key + i * cw
            c = HZ[3] if numbers(rests, "track") else HZ[1]
            svg.rect(x, y0 + 13, 20, 20, fill=c["fill"], stroke=c["c"], sw=1.4, rx=4)
            svg.text(x + 10, y0 + 27.5, letter, size=12.5, weight="bold", anchor="middle", fill=c["dark"], check=False)
            lines = dd.wrap(name, 11.3, cw - 36)
            yy = y0 + 27 - (len(lines) - 1) * 6.6
            for l in lines:
                svg.text(x + 27, yy, l, size=11.3, fill=INK, max_width=cw - 36)
                yy += 13.2

    def states(y0):
        x = x_key
        for s in STATES:
            state_dot(svg, x + 5, y0 + 23, s, r=5)
            x += 16 + svg.text(x + 16, y0 + 27, s, size=11.3, fill=INK) + 26
        count = {s: sum(1 for v in d["steps"].values() if state_of(v[3]) == s) for s in STATES}
        said = "; ".join("%d %s" % (count[s], s) for s in STATES if count[s])
        svg.text(W - M, y0 + 27, "on %s, of the %d steps: %s" % (d["state_day"], len(d["steps"]), said), size=11, fill=GREY, anchor="end")

    def proof(y0):
        x = x_key
        for i, (level, hz) in enumerate(d["proof"]):
            if i:
                svg.go(x + 6, y0 + 23, x + 30, y0 + 23)
                x += 40
            svg.circle(x + 5, y0 + 23, 5, fill=HZ[hz]["c"])
            x += 16 + svg.text(x + 16, y0 + 27, level, size=11.3, fill=INK)
        svg.text(W - M, y0 + 27, "the colour is the horizon in which a level is first reached; every result names its level", size=11, fill=GREY, anchor="end")

    def directions(y0):
        cw = (W - M - x_key) / len(d["directions"])
        for i, name in enumerate(d["directions"]):
            lines = dd.wrap(name, 11.3, cw - 10)
            yy = y0 + 27 - (len(lines) - 1) * 6.6
            for l in lines:
                svg.text(x_key + i * cw, yy, l, size=11.3, fill=HZ[4]["dark"], max_width=cw - 10)
                yy += 13.2

    for key, draw in (("STATE OF\nTHE STEPS", states), ("UNITS OF\nPUBLICATION", units), ("LEVELS\nOF PROOF", proof),
                      ("DIRECTIONS\nWITHOUT AN END", directions)):
        key_row(svg, y, 44, key, draw)
        y += 44
    svg.line(M, y, W - M, y, stroke=HAIR, sw=1, check=False)

    # ---- the caption
    cap = ("Figure 1 | Filled circles are the steps of the programme, an arrow from one to the next says that the second needs the first, and rings are "
           "rungs of the ladders of targets. The spine is horizon 1 and ends in a proved circuit; under every step stands, in blue, what it becomes at "
           "scale in horizon 2, where the flow climbs to a processor and a computer and the search goes on to other rules. Tracks of research branch "
           "off the spine where the steps that they need are done, two begin at once, and each runs to the unit in which its results are made public, "
           "with its first result beside its name. The badge under a step is its state on the day named below the graph. Every label, edge, lane and "
           "badge is read from the tables of roadmap.md.")
    y += 26
    for l in dd.wrap(cap, 13.2 * 1.07, W - 2 * M):
        svg.serif(M, y, l)
        y += 19.5
    svg.save(OUT, y - 2, title="Roadmap: three horizons of logic synthesis in cellular automata")


if __name__ == "__main__":
    build()
