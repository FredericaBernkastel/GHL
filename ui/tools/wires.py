"""The kit's breakers: a blade on the page between two holes, and the wires under it, as SVG (ui/controls/src/wire.rs draws the same).

What is on the page is solid; what runs under it is dashed, as a draughtsman draws what is hidden, and the fainter the deeper it is: strong where it
comes up to a hole, from there down out of sight where it leads to nothing on the page, or to its depth where it goes on to another hole. All of it
hairlines of a pixel, nothing blurred.
"""
import json
import math
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))


def _const(name):
    """A measure of the library's, so that the drawing has the program's."""
    s = open(os.path.join(HERE, "..", "controls", "src", "wire.rs"), encoding="utf-8").read()
    return float(re.search(rf"const {name}: f(?:32|64) = ([\d.]+);", s).group(1))


HOLE, EDGE, STRONG, DEEP, GONE, SINKS, TURN = (_const(n) for n in ("HOLE", "EDGE", "STRONG", "DEEP", "GONE", "SINKS", "TURN"))
SPEED, LONG, EVERY = (_const(n) for n in ("SPEED", "LONG", "EVERY"))
DASH = (3.0, 3.0)
UP, ON, DOWN = "up", "on", "down"       # an end of a wire: up to a hole; on, at its depth; down, out of sight


def length(path):
    return sum(math.dist(a, b) for a, b in zip(path, path[1:]))


class Board:
    """How large a hole is on a board, and with it what goes through it; the hairline is a pixel on all of them. A page is one, the dial's disc a
    smaller."""

    def __init__(self, size=1.0):
        self.hole, self.dot = HOLE * size, 1.5 * size
        self.edge = self.hole + .5                  # from a hole's middle to where its wire begins

    def ring(self, x, y, ink="currentColor", dark="var(--c-bg)"):
        """A hole: its ring, and the dark in it."""
        return f'<circle cx="{f(x)}" cy="{f(y)}" r="{f(self.hole)}" fill="{dark}" stroke="{ink}"/>'

    def point(self, x, y, ink="currentColor"):
        return f'<circle cx="{f(x)}" cy="{f(y)}" r="{f(self.dot)}" fill="{ink}"/>'

    def out_of(self, x, y, tx, ty, dark="var(--c-bg)"):
        """The ring of a hole parted where a wire comes out of it toward a point."""
        n = math.dist((x, y), (tx, ty))
        ux, uy = (tx - x) / n, (ty - y) / n
        a, b = self.edge - 1.5, self.edge + .2
        return f'<path d="M{f(x + a * ux)},{f(y + a * uy)}L{f(x + b * ux)},{f(y + b * uy)}" stroke="{dark}" stroke-width="{f(self.hole)}"/>'

    def breaker(self, x0, y0, x1, y1, lifted=None, ink="currentColor", dark="var(--c-bg)", asked=None, there=True):
        """Two holes and the blade between them: `lifted` off the second by so many degrees, or in both; `there` or not; where it is `asked` for, in that
        colour."""
        s = self.ring(x0, y0, ink, dark) + self.ring(x1, y1, ink, dark)
        n = math.dist((x0, y0), (x1, y1))
        ux, uy = (x1 - x0) / n, (y1 - y0) / n
        e = self.edge
        if asked:
            return s + f'<path d="M{f(x0 + e * ux)},{f(y0 + e * uy)}L{f(x1 - e * ux)},{f(y1 - e * uy)}" stroke="{asked}"/>'
        if not there:
            return s
        if lifted is None:
            tx, ty = x1, y1
            s += self.out_of(x1, y1, x0, y0, dark)
        else:
            t = math.atan2(uy, ux) - math.radians(lifted)
            tx, ty = x0 + (n - 1) * math.cos(t), y0 + (n - 1) * math.sin(t)
        return s + self.out_of(x0, y0, tx, ty, dark) + f'<path d="M{f(x0)},{f(y0)}L{f(tx)},{f(ty)}" stroke="{ink}"/>' + self.point(x0, y0, ink) + self.point(tx, ty, ink)


PAGE = Board()


def laid(path):
    """The dashes of a wire through `path`, laid from its first point: (x0, y0, x1, y1, how far along the dash begins, and how far this piece of it)."""
    out, along, nxt = [], 0.0, 0.0
    on, off = DASH
    for (x0, y0), (x1, y1) in zip(path, path[1:]):
        n = math.dist((x0, y0), (x1, y1))
        if n <= 0:
            continue
        ux, uy = (x1 - x0) / n, (y1 - y0) / n
        while nxt < along + n - 1e-3:
            p, q = max(nxt, along) - along, min(nxt + on, along + n) - along
            if q > p:
                out.append((x0 + ux * p, y0 + uy * p, x0 + ux * q, y0 + uy * q, nxt, along + p))
            if nxt + on > along + n:
                break
            nxt += on + off
        along += n
    return out


def dashes(path, a, b):
    """The dashes of a wire through `path` from its end `a` to its end `b`: (x0, y0, x1, y1, how strong). They are laid from a hole, whichever end that
    is at."""
    whole, on = length(path), DASH[0]

    def sunk(other, d):
        return STRONG + (GONE - STRONG) * min(d / max(whole - on, 1), 1) if other == DOWN else STRONG + (DEEP - STRONG) * min(d / SINKS, 1)

    def strong(d):
        return max(sunk(b, d), sunk(a, whole - d - on)) if a == b == UP else sunk(b, d) if a == UP else sunk(a, d) if b == UP else DEEP
    return [(x0, y0, x1, y1, strong(d)) for x0, y0, x1, y1, d, _ in laid(path[::-1] if a != UP and b == UP else path)]


def f(v):
    return f"{v:.2f}".rstrip("0").rstrip(".")


def hidden(path, a, b, ink="currentColor"):
    """A wire under the page."""
    return "".join(f'<path d="M{f(x0)},{f(y0)}L{f(x1)},{f(y1)}" stroke="{ink}" stroke-opacity="{k:.2f}"/>' for x0, y0, x1, y1, k in dashes(path, a, b))


def hole(x, y, ink="currentColor", dark="var(--c-bg)"):
    return PAGE.ring(x, y, ink, dark)


def breaker(*a, **k):
    return PAGE.breaker(*a, **k)


# ---- the switch: masks, so that `.k-switch` is an element with no markup of its own ----------------------------------------------
SWITCH = (67.0, 20.0)
A, B, Y = 21.5, 45.5, 10.5
OVER = 6                    # the room over it a lifted blade takes
LIFTED = {"off": 28, "over": 16, "down": 6, "on": None}      # by how many degrees its blade is, in each state


def switch_mask(lifted):
    """All that is drawn of a switch in its own colour, as a mask: the rings parted where the blade comes out of them, by a mask of their own."""
    w, h = SWITCH
    t = math.radians(lifted or 0)
    n = B - A - (0 if lifted is None else 1)
    to = (A + n * math.cos(t), Y - n * math.sin(t))
    line = f'<path d="M{f(A)},{f(Y)}L{f(to[0])},{f(to[1])}" stroke="#fff"/>'
    cuts = PAGE.out_of(A, Y, *to, "#000") + (PAGE.out_of(B, Y, A, Y, "#000") if lifted is None else "")
    box = f'x="0" y="-{OVER}" width="{f(w)}" height="{f(h + OVER)}"'
    svg = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 -{OVER} {f(w)} {f(h + OVER)}" fill="none"><mask id="m" maskUnits="userSpaceOnUse" {box}><rect {box} fill="#fff"/>{cuts}</mask>'
           + hidden([(A - EDGE, Y), (0, Y)], UP, DOWN, "#fff") + hidden([(B + EDGE, Y), (w, Y)], UP, DOWN, "#fff")
           + f'<g mask="url(#m)">{hole(A, Y, "#fff", "none")}{hole(B, Y, "#fff", "none")}</g>{line}{PAGE.point(A, Y, "#fff")}{PAGE.point(*to, "#fff")}</svg>')
    return "url(\"data:image/svg+xml," + svg.replace("%", "%25").replace("#", "%23").replace('"', "'").replace("<", "%3C").replace(">", "%3E") + "\")"


def switch_css():
    """`.k-switch`: its colour over the mask of what is drawn of it (`--is`), and the dark of its two holes; and the light that runs along a wire."""
    w, h = SWITCH
    holes = ",".join(f"radial-gradient(circle at {f(x)}px {f(Y)}px,var(--c-bg) 2.6px,transparent 3.1px)" for x in (A, B))
    masks = ";".join(f"--{n}:{switch_mask(v)}" for n, v in LIFTED.items())
    at = lambda share: f"{100 * share * LONG / SPEED / EVERY:.2f}%"  # noqa: E731
    return (f".k-switch{{position:relative;display:inline-block;flex:none;box-sizing:border-box;width:{f(w)}px;height:{f(h)}px;vertical-align:middle;--w:color-mix(in srgb,var(--k-chrome2) 90%,transparent);background:{holes};\n"
            f"  {masks};--is:var(--off)}}\n"
            f'.k-switch::after,.k-switch.k-focus::after{{content:"";position:absolute;inset:-{OVER}px 0 0;padding:0;background:var(--w);-webkit-mask:var(--is) 0 0/100% 100% no-repeat;mask:var(--is) 0 0/100% 100% no-repeat}}\n'
            ".k-switch.is-on{--w:var(--c-hot);--is:var(--on)} .k-switch.is-off{opacity:.4}\n"
            "/* one that another setting's wire comes up at, or whose own goes on to others, has not that end of its own: whoever draws the wire draws it */\n"
            f".k-switch.is-fed::after{{clip-path:inset(0 0 0 {f(A - EDGE)}px)}} .k-switch.is-feeding::after{{clip-path:inset(0 {f(w - B - EDGE)}px 0 0)}}\n"
            "/* the wires under a page of settings, over its rows as they are drawn: they end at the holes, and none is over anything of a row's */\n"
            "[data-wires]{position:relative} .k-wires{position:absolute;left:0;top:0;width:100%;height:100%;overflow:visible;pointer-events:none}\n"
            "/* light that runs along one, dash by dash (tools/wires.js): out of the hole it begins at, as far as it has come by now */\n"
            f".k-charge{{stroke:color-mix(in srgb,var(--c-hot),#fff 50%);opacity:0;animation:k-charge {f(EVERY)}s linear infinite both;animation-delay:var(--at)}}\n"
            f"@keyframes k-charge{{0%,{at(1)},100%{{opacity:0}}{at(.25)},{at(.75)}{{opacity:calc(.5*var(--k))}}{at(.5)}{{opacity:var(--k)}}}}\n"
            "@media (prefers-reduced-motion:reduce){.k-charge{animation:none}}")


SWITCH_OVER = (".k-switch:is(:hover,.is-over):not(.is-off,.is-on){--w:var(--c-glow);--is:var(--over)} .k-switch:is(:active,.is-down):not(.is-off){--w:var(--c-glow);--is:var(--down)}\n"
               ".k-switch.is-on:is(:hover,.is-over,:active,.is-down):not(.is-off){--w:color-mix(in srgb,var(--c-hot),#fff 35%)}")


# ---- the wires from a switch to what hangs on it --------------------------------------------------------------------------------
def script():
    """What lays them on every page of settings that asks for it, `[data-wires]`, where the browser has its rows (tools/wires.js)."""
    of = {n: globals()[n] for n in ("EDGE", "STRONG", "DEEP", "SINKS", "TURN", "SPEED", "A", "B", "Y")}
    return "<script>\n" + open(os.path.join(HERE, "wires.js"), encoding="utf-8").read().replace("__MEASURES__", json.dumps(of)) + "</script>"
