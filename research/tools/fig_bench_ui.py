"""bench-ui as a diamond: how far GHL-UI and Golly's bgolly got in the same 60 s, case by case.

    python research/tools/fig_bench_ui.py          (writes research/figures/fig_bench_ui.svg)
    python research/tools/fig_bench_ui.py --run DIR --out FILE     (another batch: bench-ui's runner
                                                   draws each batch's own at its end)

A scatter of bgolly's generations (x) against GHL-UI's (y), both logarithmic, turned 45 degrees
clockwise: the line of equal counts lies flat through the middle, a case's height above it is how
many times further GHL-UI got, and its place from left to right how far the two got together.
The square of the plot becomes a diamond whose right edges are the end of the count (2^62), where
both programs stop. The runs that got there within the 60 s are marked with an infinity sign. GHL-UI
also stops where a live cell reaches its universe's edge, about 2^61 cells from the centre, which
bgolly's universe does not have: those runs are drawn hollow. Every case bgolly ran to the end of
the count would land at the right tip; they are opened beside it in rows by GHL-UI's time to 2^61
(under 0.1 s, 0.1 to 1 s, over 1 s), each along how many times sooner GHL-UI got there, the mark
saying how its run ended (pink: there too; hollow: at its edge; grey: out of time). The notes run
along the diamond's edges, turned with them.

Everything is read from one batch of bench_ui.py (research/logs/2026-12-16/bench-ui/run: its
summary.tsv, each case's JSON and .out, and the batch's machine record); Golly's side comes from the
same summary, which took it from bench_ui.py's runs of bgolly. The marks are Fig. 8's: the colour
is the engine (fig_results.COLOUR), the shape the kind of rule (fig_results.SHAPES, kind_of).
A case that GHL-UI played under another rule than its own (`other_rule`) is left out, and the figure
says which: in that batch c250, Goucher-replicator.mc.gz. Its rule, Codd2, stands on its 70th line,
where the window of the day looked at 64, and so it was played as Life while bgolly ran Codd2.

Text turned by 45 degrees is outside ddfig's audit (it checks upright text and text turned by 90):
this script audits it itself, as oriented boxes against every other text and every audited line,
and research/tools/audit_oriented.py repeats that in a browser with its own fonts.
"""
import csv
import glob
import json
import math
import os
import re
import statistics
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import ddfig as dd  # noqa: E402
import fig_results as fr  # noqa: E402
import sources  # noqa: E402
from ddfig import GREY, INK, MID, Svg  # noqa: E402

RUN = os.path.join(HERE, "..", "logs", "2026-12-16", "bench-ui", "run")
OUT = os.path.join(HERE, "..", "figures", "fig_bench_ui.svg")
HARNESS = os.path.join(HERE, "bench_ui.py")
SQ = math.sqrt(2)


def harness_constant(name):
    """A constant of bench_ui.py, read from its source (bench_ui.py imports this module)."""
    with open(HARNESS, encoding="utf-8") as f:
        m = re.search(rf"^{name} = (\d+)", f.read(), re.M)
    assert m, name
    return int(m.group(1))


CAP_LOG2 = harness_constant("CAP_LOG2")        # a run that reaches 2^62 generations ends there
TIME_LOG2 = harness_constant("TIME_LOG2")      # the last power of two both pass in full flight
CAP = 1 << CAP_LOG2


def per_rule():
    """Patterns a rule at the most in the batch's suite: None where it holds every pattern (a batch
    of the runner keeps its suite as suite.tsv, whose head says so); 8 for the batches before
    2026-12-16, whose suite took at most eight patterns a rule."""
    p = os.path.join(RUN, "suite.tsv")
    if os.path.exists(p):
        with open(p, encoding="utf-8") as f:
            if "every pattern" in f.readline():
                return None
    return 8

# the right tip's rows: spans of GHL-UI's time to the last power of two both reached, in seconds
TIP_ROWS = ((0.0, 0.1), (0.1, 1.0), (1.0, math.inf))


def tip_row_name(lo, hi):
    """A row's span as the figure says it: <0.1 s, 0.1–1 s, >1 s."""
    return f"<{hi:g} s" if lo == 0 else f">{lo:g} s" if hi == math.inf else f"{lo:g}–{hi:g} s"


# GHL-UI's names of its engines, as Fig. 8 names them
HOLDERS = {"host recursion": "recursion", "host cells": "CPU tiles", "shared-tile kernel": "GPU tiles"}
PINK = fr.COLOUR["recursion"]
dd.FILE_COLOUR = dd.BLUE                       # pattern files: monospaced, in a colour of their own
ABOVE, BELOW = "#f6eef3", "#f1f1f1"            # the diamond's halves: GHL-UI further, bgolly further
# the line heights of the prose beside the diamond: 10.5 px text, 11 px text, the head's 16 px bold
LEAD, LEAD_11, LEAD_HEAD = 12.4, 13.0, 19.0
UI = "`GHL-UI`"                                # the program, named as `bgolly` is: monospaced
# the engines as Fig. 8's key explains them (fig_results.EXPLAIN), said shorter for a key along an edge
EXPLAIN = {
    "recursion": "the HashLife recursion: memoized squares of the quadtree",
    "CPU tiles": "plain cells on the CPU: 64×64 tiles, only changed strips stepped",
    "events": "plain cells on the CPU by lookups: only cells whose neighbourhood changed",
    "GPU tiles": "plain cells on the GPU: active tiles, 16 generations a dispatch",
}
assert EXPLAIN.keys() == fr.EXPLAIN.keys()


def read_tsv(path):
    with open(path, encoding="utf-8") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def other_rule(j):
    """The rule the window played a case under where that is not the case's own (from the case's
    JSON); None where it is, however each is written, and where the window opened nothing."""
    ran = j.get("opened_rule")
    return ran if ran and not sources.same_rule(j["rule"], ran) else None


def judged(j):
    """A case's JSON, with a status that says so where the window played it under another rule: bgolly
    had the case's own, and the two runs do not compare. The batches before 2026-12-27 wrote both
    rules down and called such a run `ok`."""
    ran = other_rule(j)
    return {**j, "status": f"played under {ran}, not {j['rule']}"} if ran and j["status"] == "ok" else j


def case_point(r, j):
    """A case's mark, from its row of summary.tsv and its JSON (bench_ui.py writes both): the
    generations of both programs, the kind of rule (the shape) and the engine (the colour; None where
    the window's logs name no holder), whether either reached the end of the count, and whether the
    window stopped at its universe's edge. The runner's live figure takes it from here as it is, so
    that both figures place and mark a case alike."""
    ui, go = int(r["ui_generations"] or 0), int(r["golly_generations"] or 0)
    kind = fr.kind_of(r["rule"])
    capped = j["ended_by"] == "generations"
    edge = j["ended_by"] == "edge"
    engine = None
    if capped:
        # only the recursion leaps: every run that reached the end of the count ended with it
        engine = "recursion"
    else:
        held = [(h.rsplit(":", 1)[0], int(h.rsplit(":", 1)[1])) for h in r["holders"].split(",") if h]
        if held:
            engine = HOLDERS.get(max(held, key=lambda t: t[1])[0])
        if engine == "CPU tiles" and kind not in ("life-like", "von Neumann") and not fr.cpu_network(r["rule"]):
            engine = "events"
    # bgolly at the end of the count: each one's time to the last power of two both reached
    # (2^TIME_LOG2, or one less where the window's edge came first), by which the right tip is opened
    timed = go == CAP and r.get("common_log2", "") != "" and r.get("ui_time_to_common", "") != ""
    t_ui, t_go = (float(r["ui_time_to_common"]), float(r["golly_time_to_common"])) if timed else (None, None)
    return dict(ui=ui, go=go, kind=kind, engine=engine, capped=capped, edge=edge, golly_capped=go == CAP, t_ui=t_ui, t_go=t_go,
                t_log2=int(r["common_log2"]) if timed else None)


def cases():
    """Every case of the batch, checked against its own logs; and beside them those left out, which
    the window played under another rule than their own."""
    out, left = [], []
    for r in read_tsv(os.path.join(RUN, "summary.tsv")):
        cid = r["id"]
        with open(os.path.join(RUN, "cases", cid + ".json"), encoding="utf-8") as f:
            j = json.load(f)
        if other_rule(j):
            left.append(dict(id=cid, pattern=os.path.basename(r["pattern"]), rule=r["rule"], ran=other_rule(j)))
            continue
        with open(os.path.join(RUN, "cases", cid + ".out"), encoding="utf-8") as f:
            final = re.search(r"\tholder ([a-z -]+?)\t", f.read()).group(1)
        p = case_point(r, j)
        ui, go, kind, engine, capped, edge = p["ui"], p["go"], p["kind"], p["engine"], p["capped"], p["edge"]
        assert ui == j["generations"], cid
        assert r["status"] == "ok" and j["opened_rule"], cid
        assert j["ended_by"] in ("time", "generations", "edge"), (cid, j["ended_by"])
        # bgolly's steps double: its count is a power of two
        assert go > 0 and go & (go - 1) == 0, (cid, go)
        assert ui <= CAP and go <= CAP, cid
        assert capped == (ui == CAP), cid
        if capped or edge:
            # a run that ran out of room: the recursion held the universe at its end
            assert final == "host recursion", (cid, final)
        # a run stopped at the edge before its first frame names no holder: its end's holder is it
        engine = engine or HOLDERS.get(final)
        assert engine, (cid, r["holders"])
        c = dict(id=cid, pattern=os.path.basename(r["pattern"]), rule=r["rule"], kind=kind, engine=engine, ui=ui, go=go,
                 lx=math.log10(go), ly=math.log10(ui), capped=capped, edge=edge, golly_capped=p["golly_capped"], seconds=j["seconds"])
        if c["golly_capped"]:
            # where bgolly reached the end of the count, GHL-UI got there too, or stopped at its
            # universe's edge, or passed 2^TIME_LOG2; each one's time to the last power of two both
            # reached is known
            assert capped or edge or ui >= 1 << TIME_LOG2, f"{cid}: bgolly reached the end of the count and GHL-UI not even 2^{TIME_LOG2}"
            assert p["t_log2"] == min(TIME_LOG2, ui.bit_length() - 1), (cid, p["t_log2"])
            c["t_ui"], c["t_go"], c["t_log2"] = p["t_ui"], p["t_go"], p["t_log2"]
        out.append(c)
    return out, left


def left_out(left):
    """The cases left out, as the figure says it: three by name at the most."""
    if not left:
        return ""
    dd.entities({rule: fr.rule_colour(rule) for c in left for rule in (c["rule"], c["ran"])})
    said = "; ".join(f"`{c['pattern']}`, played under [[{c['ran']}]], not [[{c['rule']}]]" for c in left[:3])
    return f" ({len(left)} left out: {said}" + (f"; and {len(left) - 3} more)" if len(left) > 3 else ")")


def machine():
    """The batch's record: the machine and the settings of the run (every record of the batch agrees)."""
    recs = []
    for p in sorted(glob.glob(os.path.join(RUN, "run-ui-*.json"))):
        with open(p, encoding="utf-8") as f:
            recs.append(json.load(f))
    s = recs[0]["settings"]
    for d in recs[1:]:
        assert all(d["settings"][k] == s[k] for k in ("seconds", "memory_mb", "size"))
    m = recs[0]["machine"]
    cpu = re.sub(r"\(R\)|\(TM\)|( CPU)? @.*", "", m["processor"][0]["name"]).strip()
    gpu = re.sub(r"^NVIDIA GeForce ", "", m["graphics"][0]["name"])
    mem = m["memory"]
    # the display's refresh: GHL-UI's times are those of the frames that showed them (the batch's
    # display as the runner made it; before the runner, the graphics' own)
    hz = m["graphics"][0].get("hz")
    bp = os.path.join(RUN, "batch.json")
    if os.path.exists(bp):
        with open(bp, encoding="utf-8") as f:
            hz = json.load(f).get("display_made", {}).get("refresh_hz", hz)
    return dict(seconds=s["seconds"], memory_gb=s["memory_mb"] / 1024, size=s["size"].replace("x", "×"), day=recs[0]["time"]["local"][:10], hz=hz,
                machine=f"{cpu}, {mem['bytes'] >> 30} GB {mem['kind']}-{mem['run_mhz'][0]} on {mem['channels']} channel{'s' if mem['channels'] > 1 else ''}, {gpu}")


def ratio(v):
    """How many times further: 0.36×, 2.1×, 14×, 2,042×, 3.6·10^16×."""
    return fr.ratio(v) if v < 1e5 else dd.sci(v) + "×"


def at_least(v):
    """A ratio that is a lower bound, cut and never rounded up."""
    return "≥ " + ratio(dd.floor_sig(v, 2))


# ---- text turned with the edges, and its audit -------------------------------------------------------

class Turned:
    """Text along the diamond's edges: drawn turned by ±45 degrees, its ink kept as an oriented box."""

    def __init__(self, svg):
        self.svg, self.boxes = svg, []

    def text(self, x, y, s, angle, size=10.5, anchor="start", weight=None, fill=GREY, halo=None):
        w = dd.text_width(s, size, weight == "bold")
        self.svg.text(x, y, s, size=size, weight=weight, anchor=anchor, fill=fill, halo=halo, rotate=angle, check=False)
        dx = -w if anchor == "end" else -w / 2 if anchor == "middle" else 0.0
        a = math.radians(angle)
        ca, sa = math.cos(a), math.sin(a)
        # the ink: the box without the room above capitals and below the baseline, as ddfig's audit takes
        # it, and up to the top of a superscript where there is one
        top, bottom = (-0.88 if "^{" in s else -0.62) * size, (0.3 if "_{" in s else 0.04) * size
        corners = [(dx + 0.5, top), (dx + w - 0.5, top), (dx + w - 0.5, bottom), (dx + 0.5, bottom)]
        self.boxes.append(dict(poly=[(x + px * ca - py * sa, y + px * sa + py * ca) for px, py in corners], s=s, halo=bool(halo)))
        return w

    def box(self, x, y, s, angle, size, anchor="start", weight=None):
        """The ink of `s` drawn at (x, y) turned by `angle`, as Turned.text records it."""
        w = dd.text_width(s, size, weight == "bold")
        dx = -w if anchor == "end" else -w / 2 if anchor == "middle" else 0.0
        a = math.radians(angle)
        ca, sa = math.cos(a), math.sin(a)
        top, bottom = (-0.88 if "^{" in s else -0.62) * size, (0.3 if "_{" in s else 0.04) * size
        corners = [(dx + 0.5, top), (dx + w - 0.5, top), (dx + w - 0.5, bottom), (dx + 0.5, bottom)]
        return [(x + px * ca - py * sa, y + px * sa + py * ca) for px, py in corners]

    def along(self, a, b, t, gap, s, centre, size=10.5, anchor="middle", weight=None, fill=GREY, halo=None, dry=False):
        """`s` along the edge a -> b (its reading direction), at the fraction t of it, its ink `gap` px
        off the edge on the side away from `centre` (a negative gap: inside). Returns its width, or
        with `dry` its ink's corners without drawing it."""
        ex, ey = (b[0] - a[0]), (b[1] - a[1])
        n = math.hypot(ex, ey)
        ex, ey = ex / n, ey / n
        angle = math.degrees(math.atan2(ey, ex))
        nx, ny = -ey, ex                                  # the text's "down", turned with it
        px, py = a[0] + t * n * ex, a[1] + t * n * ey
        out = ((px - centre[0]) * nx + (py - centre[1]) * ny) < 0   # is "down" towards the centre?
        # the baseline so that the ink keeps `gap` from the edge on the outer (or inner) side
        sign = 1 if gap >= 0 else -1
        towards_down = (sign > 0) != out                  # do we move in the text's down direction?
        # moving down, the top of the ink is nearest the edge; moving up, its bottom
        g = abs(gap)
        d = g + (0.62 * size if towards_down else 0.04 * size)
        k = d if towards_down else -d
        if dry:
            return self.box(px + k * nx, py + k * ny, s, angle, size, anchor=anchor, weight=weight)
        return self.text(px + k * nx, py + k * ny, s, angle, size=size, anchor=anchor, weight=weight, fill=fill, halo=halo)


def _axes(poly):
    out = []
    for i in range(len(poly)):
        x1, y1 = poly[i]
        x2, y2 = poly[(i + 1) % len(poly)]
        n = math.hypot(x2 - x1, y2 - y1) or 1
        out.append((-(y2 - y1) / n, (x2 - x1) / n))
    return out


def _depth(p, q):
    """How deep two convex polygons overlap (separating axes): 0 or less, apart."""
    best = float("inf")
    for ax, ay in _axes(p) + _axes(q):
        a = [x * ax + y * ay for x, y in p]
        b = [x * ax + y * ay for x, y in q]
        best = min(best, min(max(a), max(b)) - max(min(a), min(b)))
        if best <= 0:
            return best
    return best


def _cuts(seg, poly):
    x1, y1, x2, y2 = seg
    line = [(x1, y1), (x2, y2), (x2 + 1e-6, y2 + 1e-6), (x1 + 1e-6, y1 + 1e-6)]
    return _depth(line, poly) > 1e-3


def audit_turned(svg, turned, height):
    """The turned text's problems, as ddfig's: text on text, off the page, a line through text."""
    upright = [dict(poly=[(b[0], b[1] + 0.12 * (b[3] - b[1])), (b[2], b[1] + 0.12 * (b[3] - b[1])), (b[2], b[3] - 0.18 * (b[3] - b[1])),
                          (b[0], b[3] - 0.18 * (b[3] - b[1]))], s=t["s"], halo=t["halo"]) for t in svg._texts if t["check"] for b in [t["box"]]]
    found = []
    tb = turned.boxes
    for i, a in enumerate(tb):
        for b in tb[i + 1:] + upright:
            if _depth(a["poly"], b["poly"]) > 0.5:
                found.append(f"texts overlap: {a['s']!r} and {b['s']!r}")
        if any(x < 0 or y < 0 or x > svg.W or y > height for x, y in a["poly"]):
            found.append(f"text leaves the page: {a['s']!r}")
        if not a["halo"]:
            for seg in svg._lines:
                if _cuts(seg, a["poly"]):
                    found.append(f"a line runs through text: {a['s']!r}")
                    break
    return found


def inscribe(tt, a, b, centre, s, gap, lead, span, size=10.5, fill=GREY, weight=None, inward_first=None):
    """A paragraph along the edge a -> b, outside it, its lines parallel to the edge: `span(gap)` gives
    the stretch (from, to) along the edge, in px from a, that a line at that gap may take. The first
    line is the one a reader meets first in the text's own frame: the farthest from the edge where
    the text's top faces outward. Returns the gap beyond the paragraph."""
    E = math.dist(a, b)

    def lines_for(n):
        gaps = [gap + i * lead for i in range(n)]
        order = gaps[::-1] if not inward_first else gaps
        # (a number and its unit are never parted: "60 s" stays on one line)
        words, out = dd._UNIT.sub(" ", s).split(" "), []
        for g in order:
            lo_, hi_ = span(g)
            line = words.pop(0) if words else ""
            while words and dd.text_width(line + " " + words[0], size, weight == "bold") <= hi_ - lo_:
                line += " " + words.pop(0)
            out.append((g, lo_, line))
            if not words:
                break
        return out, words
    for n in range(1, 40):
        out, rest = lines_for(n)
        if not rest and len(out) == n:
            break
    for g, lo_, line in out:
        tt.along(a, b, lo_ / E, g, line, centre, size=size, anchor="start", fill=fill, weight=weight)
    return gap + n * lead


def inscribe_blocks(tt, a, b, centre, blocks, g_min, span, outward_first=True, mark=None, keep_spans=False):
    """Paragraphs along the edge a -> b, outside it, lines parallel to the edge. `blocks` are
    (text, size, lead, weight, fill), set one after another, or with a sixth item, a key that
    `mark(x, y, key)` draws before the block's first line (its lines are indented for it).
    `span(gap, size)` gives the stretch (from, to) along the edge, in px from a, that a line of that
    size whose ink begins `gap` px off the edge may take. The first line is the one a reader meets
    first in the text's own frame: where the text's top faces outward (`outward_first`) the farthest
    from the edge, put as near as lets the last line end no nearer than `g_min`; else the nearest,
    at `g_min`. `keep_spans`: a file name, an entity or a term is never broken across lines.
    Returns the lines' gaps, in reading order."""
    E = math.dist(a, b)
    ex, ey = (b[0] - a[0]) / E, (b[1] - a[1]) / E
    nx, ny = -ey, ex                              # square to the edge, away from the centre
    mx, my = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2
    if (mx - centre[0]) * nx + (my - centre[1]) * ny < 0:
        nx, ny = -nx, -ny
    INDENT = 15.0

    def words_of(text):
        if not keep_spans:
            return dd._UNIT.sub(" ", text).split(" ")
        return dd._UNIT.sub(" ", dd._SPAN.sub(lambda m: m.group(0).replace(" ", " "), text)).split(" ")

    def lay(g0, step):
        g, out = g0, []
        for blk in blocks:
            text, size, lead, weight, fill = blk[:5]
            key = blk[5] if len(blk) > 5 else None
            words, first = words_of(text), True
            while words:
                lo_, hi_ = span(g, size)
                if key is not None:
                    lo_ += INDENT
                if hi_ - lo_ < 60:
                    return None, g
                line = words.pop(0)
                while words and dd.text_width(line + " " + words[0], size, weight == "bold") <= hi_ - lo_:
                    line += " " + words.pop(0)
                out.append((g, lo_, line, size, weight, fill, key if first else None))
                first = False
                g += step * lead
        return out, g
    if outward_first:
        g_out = g_min
        while True:
            out, g_end = lay(g_out, -1)
            assert g_out < 2000, "the paragraphs do not fit beside the edge"
            if out is not None and g_end + (blocks[-1][2]) >= g_min:
                break
            g_out += 2
    else:
        out, g_end = lay(g_min, +1)
        assert out is not None, "the paragraphs do not fit beside the edge"
    for g, lo_, line, size, weight, fill, key in out:
        tt.along(a, b, lo_ / E, g, line, centre, size=size, anchor="start", weight=weight, fill=fill)
        if key is not None:
            # the key's mark beside the line's start, at the middle of its ink
            s, d = lo_ - INDENT + 5.5, g + 0.33 * size
            mark(a[0] + s * ex + d * nx, a[1] + s * ey + d * ny, key)
    return [o[0] for o in out]


def fit_para(svg, x, y, s, width_at, size=11, lead=None, fill=GREY, weight=None):
    """`s` wrapped line by line to the width there is at each baseline (`width_at(y)`), for text that
    fills a corner beside the diamond. Returns the baseline below the last line."""
    lead = lead or round(size * 1.27, 1)
    words = s.split(" ")
    while words:
        w = width_at(y)
        assert w > 40, f"no room left at y = {y:.0f} for: {' '.join(words)[:60]!r}"
        line = words.pop(0)
        while words and dd.text_width(line + " " + words[0], size, weight == "bold") <= w:
            line += " " + words.pop(0)
        svg.text(x, y, line, size=size, fill=fill, weight=weight, max_width=w)
        y += lead
    return y


def build():
    C, left = cases()
    M = machine()
    SECS = f"{M['seconds']} s"                  # a run's time, as the batch's settings give it
    n = len(C)
    rules, known = len({c["rule"] for c in C}), len({c["rule"] for c in C + left})
    further = [c for c in C if c["ui"] > c["go"]]
    # the right tip: every case bgolly ran to the end of the count, by how GHL-UI's run ended
    tip = [c for c in C if c["golly_capped"]]
    both = [c for c in tip if c["capped"]]
    walled = [c for c in tip if c["edge"]]
    short = [c for c in tip if not c["capped"] and not c["edge"]]
    level = [c for c in C if c["ui"] == c["go"] and not c["golly_capped"]]
    behind = [c for c in C if c["ui"] < c["go"]]
    assert len(further) + len(both) + len(level) + len(behind) == n
    assert len(both) + len(walled) + len(short) == len(tip)
    edged = [c for c in C if c["edge"]]
    ghl_only = sorted((c for c in C if (c["capped"] or c["edge"]) and not c["golly_capped"]), key=lambda c: c["lx"])
    worst = min(behind, key=lambda c: c["ui"] / c["go"], default=None)

    svg = Svg(1200)
    W, Mg = svg.W, svg.M
    tt = Turned(svg)

    # ---- the diamond's place -----------------------------------------------------------------------
    lo, hi = 2.0, CAP_LOG2 * math.log10(2)
    assert min(min(c["lx"], c["ly"]) for c in C) >= lo
    S = hi - lo
    DW = 980.0
    X0 = (W - DW) / 2
    TY = 96.0                                   # the top tip
    CY = TY + DW / 2
    k = DW / (SQ * S)                           # px per decade along either axis
    h = k / SQ

    def P(lx, ly):
        return X0 + ((lx - lo) + (ly - lo)) * h, CY - (ly - lx) * h

    L, T, R, B = P(lo, lo), P(lo, hi), P(hi, hi), P(hi, lo)
    CTR = (X0 + DW / 2, CY)
    band = 52.0                                 # the ruler beside each left edge: its numbers and its name

    # ---- the diamond ------------------------------------------------------------------------------
    poly = lambda pts: "M" + "L".join(f"{x:.1f},{yy:.1f}" for x, yy in pts) + "Z"
    svg.path(poly([L, T, R]), stroke=None, fill=ABOVE)
    svg.path(poly([L, B, R]), stroke=None, fill=BELOW)
    # the grid of both logarithmic axes: a solid line at every power of ten, dashed at 2..9 times it
    solid, dashed = [], []
    for e in range(math.floor(lo), math.ceil(hi) + 1):
        for m in range(1, 10):
            t = e + math.log10(m)
            if not lo < t < hi:
                continue
            a1, a2, b1, b2 = P(t, lo), P(t, hi), P(lo, t), P(hi, t)
            (solid if m == 1 else dashed).append(f"M{a1[0]:.1f},{a1[1]:.1f}L{a2[0]:.1f},{a2[1]:.1f}M{b1[0]:.1f},{b1[1]:.1f}L{b2[0]:.1f},{b2[1]:.1f}")
    svg.path("".join(dashed), stroke="#cfcfcf", sw=0.5, dash="2 2")
    svg.path("".join(solid), stroke="#ffffff", sw=1.1)
    svg.path(poly([L, T, R, B]), stroke=MID, sw=1.0)
    svg.line(*T, *R, stroke=PINK, sw=2.2, check=False)
    svg.line(*R, *B, stroke=INK, sw=2.2, check=False)

    # the lines of equal ratio, flat: 1× plain, 10× faint, 100× fainter; named where no case lies
    pts = [P(c["lx"], c["ly"]) for c in C if not c["golly_capped"]]
    for e, colour, dash, sw, label in ((0, INK, None, 1.4, "1×: as far in both"), (1, "#9a9a9a", "6 4", 1.0, f"10× as far in {UI}"),
                                        (2, "#c4c4c4", "6 4", 1.0, "100×")):
        a, b = P(lo, lo + e), P(hi - e, hi)
        svg.line(*a, *b, stroke=colour, sw=sw, dash=dash, check=False)
        xe = b[0] - 120 + 40 * e
        assert not any(abs(py - a[1]) < 9 and xe - dd.text_width(label, 10.5) - 6 < px < xe + 6 for px, py in pts), label
        svg.text(xe, a[1] - 4, label, size=10.5, anchor="end", fill=INK if e == 0 else colour, halo=ABOVE)
    svg.text(R[0] - 120, R[1] + 14, "`bgolly` got further", size=10.5, anchor="end", fill=GREY, halo=BELOW)

    # the rulers of the left edges: numbers and names along the edges, outside
    for a, b, name in ((L, B, f"`bgolly`: generation reached in {SECS} (a power of two: steps double) →"),
                       (L, T, f"{UI}: generation its last frame showed in {SECS} →")):
        for e in range(int(lo) + 2, math.floor(hi) - 1, 2):
            t = (e - lo) / S
            px, py = a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])
            ox, oy = (px - CTR[0]), (py - CTR[1])
            nrm = math.hypot(ox, oy)
            # a tick, outward and square to the edge
            ux, uy = (-(b[1] - a[1]), b[0] - a[0])
            un = math.hypot(ux, uy)
            ux, uy = ux / un, uy / un
            if ux * ox + uy * oy < 0:
                ux, uy = -ux, -uy
            svg.line(px, py, px + 4 * ux, py + 4 * uy, stroke=MID, sw=1)
            tt.along(a, b, t, 7, dd.pow10(e), CTR, size=10, fill=GREY)
        tt.along(a, b, 0.5, 26, name, CTR, size=11, weight="bold", fill=INK)
    # the head: the claim, what was measured and how to read it, along the upper left edge, outside its ruler
    same = f", as far in {len(level)}" if level else ""
    at_edge = sum(c["edge"] for c in behind)
    why = f" ({at_edge} of them stopped at its universe's edge)" if at_edge else ""
    head = (f"bench-ui, {n} cases of {SECS}: {UI} got further than `bgolly` in {len(further)}{same}, less far in {len(behind)}{why}; "
            f"both reached the end of the count (∞) in {len(both)}")
    cap = per_rule()
    each = "every pattern of each" if cap is None else f"at most {cap} patterns each"
    shown = f"all {rules}" if rules == known else f"{rules} of the {known}"
    intro = (f"A case: one pattern under its own rule; {shown} rules of the patterns known here, {each}. "
             f"{UI} at {M['size']} played it at full speed for {SECS} with {M['memory_gb']:.0f} GB for its memo, counting the generation "
             f"its last frame showed. `bgolly` (Golly 5.1's command line) had the same time and memory, with every algorithm that runs the rule, "
             f"steps doubling as in hyperspeed; the furthest is shown. **Turned by 45°**: `bgolly`'s generations rise along the lower left edge, "
             f"{UI}'s along the upper left; a case's height above the middle line is how many times further {UI} got, its place from left to "
             f"right how far both got. {M['machine']}" + (f"; a {M['hz']:g} Hz display" if M["hz"] else "") + f"; {M['day']}.")
    checked = (f"Checked while drawing: every count matches its case's record; {UI} played every case under its own rule{left_out(left)}; "
               "every `bgolly` count is a power of two; every run to the end of "
               f"the count{' or the edge' if edged else ''} ended with the recursion holding the universe; where `bgolly` got to the end, "
               f"{UI} did too{', stopped at its edge,' if edged else ''} or passed 2^{{{TIME_LOG2}}}.")
    Eu = math.dist(L, T)

    def span_tl(g, size):
        far = g + 1.1 * size                    # the outer side of a line's ink
        s_from = max(14.0, far + SQ * (Mg - L[0]))
        s_to = min(Eu - 14, SQ * (L[1] - Mg) - far)
        return s_from, s_to
    inscribe_blocks(tt, L, T, CTR, [(head, 16, LEAD_HEAD, "bold", INK), (intro, 11, LEAD_11, None, GREY), (checked, 10.5, LEAD, None, GREY)],
                    band + 12, span_tl)
    svg.text(L[0] - 6, L[1] + 3.5, dd.pow10(int(lo)), size=10, anchor="end", fill=GREY)
    svg.text(T[0], T[1] - 7, f"2^{{{CAP_LOG2}}}", size=10, anchor="middle", fill=GREY)
    svg.text(B[0], B[1] + 17, f"2^{{{CAP_LOG2}}}", size=10, anchor="middle", fill=GREY)
    # the right edges, named inside along them
    tt.along(B, R, 0.30, -6, f"`bgolly` at the end of the count: {len(tip)} cases, opened beyond the tip", CTR, size=10.5, weight="bold",
             fill=INK, halo=BELOW)

    # ---- the cases ----------------------------------------------------------------------------------
    for c in sorted(C, key=lambda c: (c["engine"] == "recursion", c["ly"] - c["lx"])):
        if not c["golly_capped"]:
            x, yy = P(c["lx"], c["ly"])
            fr.mark(svg, x, yy, fr.SHAPES[c["kind"]], fr.COLOUR[c["engine"]], r=3.6, hollow=c["edge"])
    # the cases above 100× that ended by the clock, by name: right of the mark, else left, else above or
    # below it, or further, with a leader; never nearer the upper right edge than CLEAR nor on another
    # name or mark; the leftmost first, so that the crowd near the edge gives way. A name with no such
    # place is left out
    CLEAR = 12.0
    marks_off = {id(c): [(x + 5 * math.cos(i * math.pi / 4), y_ + 5 * math.sin(i * math.pi / 4)) for i in range(8)]
                 for c in C if not c["golly_capped"] for x, y_ in [P(c["lx"], c["ly"])]}

    def rect(b, by=0.0):
        return [(b[0] - by, b[1] - by), (b[2] + by, b[1] - by), (b[2] + by, b[3] + by), (b[0] - by, b[3] + by)]

    def seg(a_, b_):
        return [a_, b_, (b_[0] + 1e-6, b_[1] + 1e-6), (a_[0] + 1e-6, a_[1] + 1e-6)]
    named, named_leads, unnamed = [], [], []
    PLACES = [(8, 3.5), (-8, 3.5), (-6, -12.5), (-6, 19.5), (6, -12.5), (6, 19.5), (-6, -24.5), (-6, 31.5), (-18, 3.5),
              (-14, -18.5), (-14, 25.5), (-6, 43.5), (-26, 15.5), (-26, 31.5)]
    for c in sorted((c for c in C if not c["capped"] and not c["edge"] and c["ui"] > 100 * c["go"]), key=lambda c: c["lx"] + c["ly"]):
        x, yy = P(c["lx"], c["ly"])
        label = f"`{c['pattern']}` {ratio(c['ui'] / c['go'])}"
        w = dd.text_width(label, 10)
        others = [q for k_, q in marks_off.items() if k_ != id(c)]
        for dx, dy in PLACES:
            x0 = x + dx if dx > 0 else x + dx - w
            box = (x0, yy + dy - 8, x0 + w, yy + dy + 2.5)
            if (T[0] + (box[1] - T[1]) - box[2]) / SQ < CLEAR:
                continue
            if any(box[0] < b[2] + 4 and b[0] < box[2] + 4 and box[1] < b[3] and b[1] < box[3] for b in named):
                continue
            if any(_depth(rect(box, 1), q) > 0 for q in others):
                continue
            lead = None
            if (dx, dy) != (8, 3.5) and (dx, dy) != (-8, 3.5):
                # a leader from the mark's rim to the nearest point of the name's box
                qx, qy = min(max(x, box[0] - 1), box[2] + 1), min(max(yy, box[1] - 1), box[3] + 1)
                d_ = math.hypot(qx - x, qy - yy)
                lead = ((x + 4.5 * (qx - x) / d_, yy + 4.5 * (qy - yy) / d_), (qx, qy))
                if any(_depth(seg(*lead), rect(b, 1)) > 0 for b in named) or any(_depth(seg(*lead), q) > 0 for q in others):
                    continue
            break
        else:
            unnamed.append(c)
            continue
        named.append(box)
        if lead:
            svg.line(*lead[0], *lead[1], stroke=INK, sw=0.7, check=False)
            named_leads.append(seg(*lead))
        svg.text(x + dx, yy + dy, label, size=10, anchor="start" if dx > 0 else "end", fill=INK, halo=ABOVE)
    if unnamed:
        print(f"left unnamed, no room {CLEAR:g} px off the edge: {', '.join(c['pattern'] for c in unnamed)}", file=sys.stderr)

    # of the cases only GHL-UI ran to the end of the count, on its edge: the highest and the lowest lower
    # bound, and those stopped at the edge, by name below the mark, upright with a leader, as near as
    # keeps CLEAR off both upper edges and off every name, mark and leader
    bound = lambda c: c["ui"] / c["go"]  # noqa: E731
    picked = {id(c) for c in ghl_only if c["edge"]}
    if ghl_only:
        picked |= {id(max(ghl_only, key=bound)), id(min(ghl_only, key=bound))}
    centres = [(P(c["lx"], c["ly"]), 5.0) for c in C if not c["golly_capped"] and c not in ghl_only]
    centres += [(P(c["lx"], hi), 4.5) for c in ghl_only]

    def off_marks(poly, own):
        b = (min(q[0] for q in poly), min(q[1] for q in poly), max(q[0] for q in poly), max(q[1] for q in poly))
        return not any((m_ != own) and b[0] - r_ < m_[0] < b[2] + r_ and b[1] - r_ < m_[1] < b[3] + r_ and
                       _depth(poly, [(m_[0] + r_ * math.cos(i * math.pi / 4), m_[1] + r_ * math.sin(i * math.pi / 4)) for i in range(8)]) > 0
                       for m_, r_ in centres)
    for c in sorted((c for c in ghl_only if id(c) in picked), key=lambda c: c["lx"]):
        x, yy = P(c["lx"], hi)
        label = f"`{c['pattern']}` {at_least(bound(c))}" + (" at the edge" if c["edge"] else "")
        w = dd.text_width(label, 10)
        best = None
        for dy in range(10, 240, 3):
            box_top, box_bot = yy + dy - 8, yy + dy + 2.5
            xr_hi = T[0] + (box_top - T[1]) - CLEAR * SQ       # the top right corner CLEAR off the upper right edge
            xl_lo = T[0] - (box_top - T[1]) + CLEAR * SQ       # the top left corner off the upper left one
            for xr in range(int(xr_hi), int(xl_lo + w), -3):
                box = (xr - w, box_top, xr, box_bot)
                qx, qy = min(max(x, box[0] - 1), box[2] + 1), min(max(yy, box[1] - 1), box[3] + 1)
                d_ = math.hypot(qx - x, qy - yy)
                if best and d_ >= best[0]:
                    continue
                lead = ((x + 4.5 * (qx - x) / d_, yy + 4.5 * (qy - yy) / d_), (qx, qy))
                if any(box[0] < b[2] + 4 and b[0] < box[2] + 4 and box[1] < b[3] + 2 and b[1] < box[3] + 2 for b in named):
                    continue
                if not off_marks(rect(box, 1), (x, yy)) or not off_marks(seg(*lead), (x, yy)):
                    continue
                if any(_depth(seg(*lead), rect(b, 1)) > 0 for b in named) or any(_depth(rect(box, 2), q) > 0 or _depth(seg(*lead), q) > 0
                                                                                  for q in named_leads):
                    continue
                best = (d_, xr, dy, box, lead)
        if not best:
            raise dd.LayoutError(f"no room for the name of {c['pattern']}")
        d_, xr, dy, box, lead = best
        named.append(box)
        svg.line(*lead[0], *lead[1], stroke=INK, sw=0.7, check=False)
        named_leads.append(seg(*lead))
        svg.text(xr, yy + dy, label, size=10, anchor="end", fill=INK, halo=ABOVE)

    # the cases only GHL-UI ran to the end of the count: on its edge (some named above); the text beyond
    # the edge gives their number and the span of their ratios
    E = math.dist(T, R)
    for c in ghl_only:
        x, yy = P(c["lx"], hi)
        fr.mark(svg, x, yy, fr.SHAPES[c["kind"]], PINK, r=3.6, hollow=c["edge"])

    # GHL-UI's end edge, named inside along it: as near two thirds along as no mark or name lies under it,
    # in the lane nearest the edge with such a stretch (the marks on the edge itself, GHL-UI's runs to
    # its end, stay clear of a name 6 px inside it)
    up = f"{UI} at the end of the count, 2^{{{CAP_LOG2}}}"
    Eup, wup = math.dist(T, R), dd.text_width(up, 10.5, True)
    under = [[(x + 5 * math.cos(i * math.pi / 4), y_ + 5 * math.sin(i * math.pi / 4)) for i in range(8)]
             for c in C if not c["golly_capped"] and c not in ghl_only for x, y_ in [P(c["lx"], c["ly"])]]
    under += [[(b[0], b[1]), (b[2], b[1]), (b[2], b[3]), (b[0], b[3])] for b in named]
    under += named_leads
    LANE = 17.0

    def clear(t, g):
        if t * Eup - wup / 2 < 14 or t * Eup + wup / 2 > Eup - 18:
            return False
        ink = tt.along(T, R, t, g, up, CTR, size=10.5, weight="bold", dry=True)
        return not any(_depth(ink, q) > 0 for q in under)
    spot = min(((i / 200, -6 - LANE * j) for j in range(4) for i in range(201) if clear(i / 200, -6 - LANE * j)),
               key=lambda o: (-o[1], abs(o[0] - 0.66)), default=None)
    if spot is None:
        # no stretch inside is free (the names' leaders leave the edge at their marks): just outside
        # it, in the middle, heading the text beyond
        spot = (0.5, 6.0)
        assert clear(*spot)
    tt.along(T, R, spot[0], spot[1], up, CTR, size=10.5, weight="bold", fill=PINK, halo=ABOVE)

    # what ∞ means, along the same edge outside
    capped = [c for c in C if c["capped"]]
    tmin, tmax = min(c["seconds"] for c in capped), max(c["seconds"] for c in capped)
    define = (f"**∞, the end of the count.** A run ends at 2^{{{CAP_LOG2}}} generations ({UI}'s counter has 64 bits; `bgolly` is stopped "
              f"there too). {len(capped)} {UI} runs got there within {SECS}, after {fr.duration(tmin)} to {fr.duration(tmax)}, each by the "
              f"HashLife recursion: once a pattern settles into a motion the recursion has memoized whole, a step twice as long needs only "
              f"squares it already holds, so steps double until the count runs out. Where only {UI} got there, its ratio is a lower bound (≥)"
              + (f": {len(ghl_only)} cases, {at_least(min(c['ui'] / c['go'] for c in ghl_only))} to "
                 f"{at_least(max(c['ui'] / c['go'] for c in ghl_only))}." if ghl_only else "."))
    if edged:
        # the edge: those that spread at the speed of light meet it just short of 2^61 generations,
        # the rest within 2^near of 2^62
        early = [c for c in edged if c["ui"] < 1 << (CAP_LOG2 - 1)]
        late = [c for c in edged if c["ui"] >= 1 << (CAP_LOG2 - 1)]
        near = max(CAP - c["ui"] for c in late).bit_length() if late else 0
        assert all((1 << (CAP_LOG2 - 1)) - c["ui"] < 1 << 12 for c in early)
        emin, emax = min(c["seconds"] for c in edged), max(c["seconds"] for c in edged)
        define += (f" **The edge.** {UI}'s universe ends about 2^{{{CAP_LOG2 - 1}}} cells from its centre, and a run stops where a live cell "
                   f"reaches it; `bgolly`'s universe has no edge. {len(edged)} runs stopped there (drawn hollow), after {fr.duration(emin)} "
                   f"to {fr.duration(emax)}: {len(early)} whose cells spread one cell a generation, just short of 2^{{{CAP_LOG2 - 1}}} generations, "
                   f"and {len(late)} within 2^{{{near}}} generations of 2^{{{CAP_LOG2}}}.")
    top = Mg + 12.0

    def span_tr(g):
        s_from = max(12.0, g + 12 - SQ * (T[1] - top))
        s_to = min(E - 12, SQ * (W - Mg - T[0]) - g)
        return s_from, s_to
    inscribe(tt, T, R, CTR, define, 16 if spot[1] < 0 else spot[1] + 0.88 * 10.5 + 10, LEAD, span_tr, size=10.5)

    # ---- the right tip, opened: a ribbon along the lower right edge ---------------------------------
    svg.circle(R[0], R[1], 10.5, fill="#ffffff", stroke=PINK, sw=1.8)
    svg.text(R[0], R[1] + 5.4, "∞", size=16, weight="bold", anchor="middle", fill=PINK, check=False)
    E2 = math.dist(B, R)
    ux, uy = (R[0] - B[0]) / E2, (R[1] - B[1]) / E2        # along the edge, towards the tip
    vx, vy = -uy, ux                                         # square to it, outward (down and right)
    if (B[0] + vx - CTR[0]) * vx + (B[1] + vy - CTR[1]) * vy < 0:
        vx, vy = -vx, -vy
    Lr = 470.0                                               # the ribbon's length along the edge
    TIP_R = 2.5                                              # its marks' size (the diamond's are 3.6)
    place = {}                                               # where it begins along the edge: set below

    def Q(x, y):                                             # the ribbon's own frame -> the page
        return B[0] + (place["s"] + x) * ux + y * vx, B[1] + (place["s"] + x) * uy + y * vy
    # a row for each span of GHL-UI's time to the last power of two both reached (TIP_ROWS), each a
    # swarm by how many times sooner it got there; how its run ended is in the mark: pink there too,
    # hollow at its edge, grey out of time
    rows = [(f"{tip_row_name(lo_, hi_)} ({len(cs)})", cs) for lo_, hi_ in TIP_ROWS for cs in [[c for c in tip if lo_ <= c["t_ui"] < hi_]] if cs]
    assert sum(len(r_[1]) for r_ in rows) == len(tip)
    sooner = lambda c: c["t_go"] / c["t_ui"]  # noqa: E731
    vals = [sooner(c) for c in tip]
    vlo, vhi = 10 ** (math.log10(min(vals)) - 0.2), 10 ** (math.log10(max(vals)) + 0.2)
    LBL = max(dd.text_width(r_[0], 10.5) for r_ in rows) + 14   # the rows' names, left of the axis
    xs = dd.Log(vlo, vhi, LBL + 8, Lr - 8)
    ang = math.degrees(math.atan2(uy, ux))
    ends = [f"Pink: {UI} got to the end too ({len(both)})"]
    if walled:
        ends.append(f"hollow: it stopped at its edge ({len(walled)})")
    if short:
        ends.append(f"grey: its {SECS} ran out ({len(short)})")
    heading = (f"**∞, the right tip opened**: the {len(tip)} cases `bgolly` ran to the end of the count, in rows by {UI}'s time to "
               f"2^{{{TIME_LOG2}}}, along how many times sooner it got there (`bgolly`'s time ÷ {UI}'s"
               + (f"; 2^{{{TIME_LOG2 - 1}}} where its edge came first" if any(c["t_log2"] < TIME_LOG2 for c in tip) else "") + "). "
               + "; ".join(ends) + ".")
    HX = 34.0                                                # (the heading clears the bottom tip's number)
    hl = dd.wrap(heading, 10.5, Lr - HX)
    f0 = 16 + LEAD * len(hl) + 4
    # the swarms first, to know each row's depth
    scratch = Svg(10)
    bands, y0 = [], f0
    for name, cs in rows:
        raw = dd.swarm(scratch, [sooner(c) for c in cs], xs, 0.0, r=TIP_R, gap=0.4)
        offs = [p_[1] for p_ in raw]
        dep = max(max(offs) - min(offs) + 2 * TIP_R + 5, 22)
        bands.append((name, cs, raw, y0, dep, y0 + dep / 2 - (max(offs) + min(offs)) / 2))
        y0 += dep
    fh = y0 - f0
    per_row = ", ".join(f"{sum(sooner(c) > 1 for c in cs)} of {len(cs)} at {name.split(' (')[0]} (median {ratio(statistics.median(sooner(c) for c in cs))})"
                        for name, cs, *_ in bands)
    frames = (f" Its times are its frames', {M['hz']:g} a second here: below 0.1 s a few frames, so that row shows how soon a run takes off."
              if M["hz"] else "")
    note = f"← `bgolly` sooner · {UI} sooner →. {UI} sooner in {per_row}.{frames}"
    nl = dd.wrap(note, 10.5, Lr)
    yy0 = f0 + fh + 4 + 0.62 * 10 + 16
    depth = yy0 + LEAD * len(nl)
    # as near the tip as keeps its far corner on the page
    place["s"] = min(E2 - 118, (W - Mg - 4 - B[0] - depth * vx) / ux - Lr)
    for i, line in enumerate(hl):
        x, y = Q(HX, 16 + LEAD * i)
        tt.text(x, y, line, ang, size=10.5, fill=GREY)
    frame = [Q(0, f0), Q(Lr, f0), Q(Lr, f0 + fh), Q(0, f0 + fh)]
    svg.cone((R[0] - 10.5 * ux, R[1] - 10.5 * uy), (R[0] + 10.5 * vx, R[1] + 10.5 * vy), frame[1], frame[2])
    svg.path(poly(frame), stroke=MID, sw=1, fill="#fbf7f9")
    solid, dashed = [], []
    for e in range(math.floor(math.log10(vlo)), math.ceil(math.log10(vhi)) + 1):
        for m in range(1, 10):
            v = m * 10.0 ** e
            if vlo <= v <= vhi:
                a1, a2 = Q(xs(v), f0), Q(xs(v), f0 + fh)
                (solid if m == 1 else dashed).append(f"M{a1[0]:.1f},{a1[1]:.1f}L{a2[0]:.1f},{a2[1]:.1f}")
    svg.path("".join(dashed), stroke="#d9d9d9", sw=0.6, dash="2 2")
    svg.path("".join(solid), stroke="#e3d3dc", sw=1.0)
    # the rows' borders, and the column of their names
    for name, cs, raw, yb, dep, yc in bands[1:]:
        a1, a2 = Q(0, yb), Q(Lr, yb)
        svg.line(*a1, *a2, stroke="#b8a2af", sw=0.9, check=False)
    a1, a2 = Q(LBL, f0), Q(LBL, f0 + fh)
    svg.line(*a1, *a2, stroke="#b8a2af", sw=0.9, check=False)
    a1, a2 = Q(xs(1.0), f0), Q(xs(1.0), f0 + fh)
    svg.line(*a1, *a2, stroke=INK, sw=1.2, check=False)
    for name, cs, raw, yb, dep, yc in bands:
        x, y = Q(8, yb + dep / 2 + 0.33 * 10.5)
        tt.text(x, y, name, ang, size=10.5, fill=INK)
        for c, (px_, off) in zip(cs, raw):
            x, y = Q(px_, yc + off)
            fr.mark(svg, x, y, fr.SHAPES[c["kind"]], PINK if c["capped"] or c["edge"] else MID, r=TIP_R, hollow=c["edge"])
    for e in range(math.ceil(math.log10(vlo)), math.floor(math.log10(vhi)) + 1):
        x, y = Q(xs(10.0 ** e), f0 + fh + 4 + 0.62 * 10)
        tt.text(x, y, f"{10.0 ** e:g}×", ang, size=10, anchor="middle", fill=GREY)
    for i, line in enumerate(nl):
        x, y = Q(0, yy0 + LEAD * i)
        tt.text(x, y, line, ang, size=10.5, fill=GREY)
    ribbon_bottom = max(Q(0, depth)[1], Q(Lr, yy0)[1])

    # ---- the key, along the lower left edge beyond its ruler ----------------------------------------
    height = max(B[1] + 34, ribbon_bottom + 16)
    counts_e = {e: sum(c["engine"] == e for c in C) for e in fr.COLOUR}
    counts_k = {k_: sum(c["kind"] == k_ for c in C) for k_ in fr.SHAPES}
    blocks = [(f"**Colour**: the engine that held the universe for most of the {SECS}, or took it to the end of the count{' or the edge' if edged else ''}; "
               "**shape**: the kind of rule.", 10.5, LEAD, None, GREY)]
    blocks += [(f"[[{e}]] ({counts_e[e]}): {EXPLAIN[e]}", 10.5, LEAD, None, GREY, ("circle", fr.COLOUR[e])) for e in fr.COLOUR if counts_e[e]]
    blocks += [(f"{fr.KIND_TEXT[k_].split(':')[0]} ({counts_k[k_]})", 10.5, LEAD, None, GREY, (fr.SHAPES[k_], MID)) for k_ in fr.SHAPES if counts_k[k_]]
    if edged:
        blocks += [(f"hollow ({len(edged)}): stopped at the universe's edge", 10.5, LEAD, None, GREY, ("circle", MID, True))]
    blocks += [(f"Pink above the middle line: {UI} got further; grey below: `bgolly` did.", 10.5, LEAD, None, GREY)]
    Ed = math.dist(L, B)

    def span_bl(g, size):
        far = g + 1.1 * size                    # the outer side of a line's ink
        s_from = max(14.0, far + SQ * (Mg - L[0]))
        s_to = min(Ed - 14, SQ * (height - Mg - L[1]) - far)
        return s_from, s_to
    inscribe_blocks(tt, L, B, CTR, blocks, band + 12, span_bl, outward_first=False, keep_spans=True,
                    mark=lambda x, y, key: fr.mark(svg, x, y, key[0], key[1], r=3.6, hollow=len(key) > 2 and key[2]))

    found = audit_turned(svg, tt, height)
    if found:
        msg = f"{len(found)} problem(s) of turned text:\n  " + "\n  ".join(found[:40])
        if os.environ.get("DDFIG_DEBUG") != "1":
            raise dd.LayoutError(msg)
        print(msg, file=sys.stderr)
    svg.save(OUT, height, title=f"bench-ui: GHL-UI against bgolly, {SECS} a case, as a turned scatter")
    return dict(n=n, further=len(further), both=len(both), level=len(level), behind=len(behind), worst=(worst["pattern"], worst["ui"] / worst["go"]) if worst else None,
                left_out=[f"{c['id']} {c['pattern']}: {c['ran']}, not {c['rule']}" for c in left])


if __name__ == "__main__":
    import argparse
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--run", default=RUN, help="the batch: a folder of bench_ui.py's logs (default: v8-8g)")
    ap.add_argument("--out", default=OUT, help="the SVG to write (default: research/figures/fig_bench_ui.svg)")
    args = ap.parse_args()
    RUN, OUT = args.run, args.out
    print(build())
