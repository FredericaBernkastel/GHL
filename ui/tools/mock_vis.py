"""The visuals' mockups: every visual that shows the run, at its four steps of detail, moving as it would while
the universe runs.

    python ui/tools/mock_vis.py            write ui/mock/vis and the figures of the specification's sections
    python ui/tools/mock_vis.py data       the data only (ui/mock/vis/data)
    python ui/tools/mock_vis.py pages      the pages only
    python ui/tools/mock_vis.py spec       the figures in ui/spec.html only

A visual is one page, ui/mock/vis/<item>.html, drawn in the browser by ui/tools/vis/*.js from the data this script
packs: nothing on a page is typed, and nothing moves that the engine did not report. The pages are made of the kit
(ui/kit/kit.css) and stand in the specification as frames that load when they are scrolled to.

One page more, ui/mock/vis/nodata.html, is what every visual shows when its data are not there: the kit's part for it in the
network, a table, the lanes and four others, for a reason of each kind, at every step (NODATA, below; ui/tools/vis/nodata.js).

The data, and where each comes from:

    research/out/visdump/tiles      plain cells on the CPU's tiles, a generation a frame from 20,479: the cells, every
                                    tile's strips, the signals of the rule's network for the word under the cursor
    research/out/visdump/tree       the recursion in steps of 8 generations: every request of every step with its
                                    place, the nodes' IDs, the floor's table slot by slot, the run's history
    research/out/visdump/memo       the same run through `Universe::trace_step`, for the waves
    research/out/visdump/race       the engines raced at 2^10 to 2^20 generations, with the cells at each
    research/out/visdump/session    a session at full speed, sampled twenty times a second
    research/out/visdump/events     a turmite on the events engine, a generation a frame
    research/out/visdump/machine    a session resting, playing for a minute and resting, with the machine's own
                                    counters beside it: every processor's time, the memory in use, the card's load
                                    and the bytes over its link as the driver counts them
        (all seven: `cargo run --release --manifest-path ui/tools/visdump/Cargo.toml --target-dir target/visdump`)
    research/logs/2026-11-30        the rate of every memory and link of this machine, measured (`gpu-mem.txt`)
    research/out/figdata            the paper's own: one epoch of the GPU's active tiles on `squares.rle`
    research/out/figparts           the paper's own: the strips of every generation of the run, the turmite's events
    research/logs/2026-11-29        each engine alone and the race, by run length

Checked while packing: the rule's network, stepped from the cells of generation 20,480, gives the engine's cells of
every generation written; the strips a tile steps follow from the strips its neighbours changed, by the engine's own
rule, and are as many as it reported; the network's signals for the word are the engine's (`Network::trace`); the
strips of a generation are the sum of its tiles'; the floor windows computed are as many as the universe's own trace
says; the machine recorded is the paper's, by its processors, its memory and the card's. The pages check the first
of these again, in the browser, before they draw."""
import base64
import collections
import json
import os
import re
import struct
import sys
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
sys.path.insert(1, os.path.join(ROOT, "research", "tools"))
OUT = os.path.join(ROOT, "ui", "mock", "vis")
DUMP = os.path.join(ROOT, "research", "out", "visdump")
FIGDATA = os.path.join(ROOT, "research", "out", "figdata")
FIGPARTS = os.path.join(ROOT, "research", "out", "figparts")
NETLIST = os.path.join(ROOT, "ghl", "src", "rule", "generated", "hutton32.netlist")
RULE_ICONS = os.path.join(ROOT, "ghl", "src", "rule", "generated", "Hutton32b.rule")

TILE, STRIP = 64, 4
LOOP_A = 256          # generations a page of plain cells plays before it begins again
# The rectangle Selection is drawn of: x, y, cells across, cells down. One a person might have drawn around the signals of the
# pattern's lower right: on no grid of the engine's, so that it cuts the nine tiles it lies on, and with the cursor's word in it.
SEL = (486, 243, 144, 88)
LOOP_B = 32           # steps of the recursion
OPS = {"NOT": 0, "AND": 1, "OR": 2, "XOR": 3}


def rd(*p):
    return open(os.path.join(*p), "rb").read()


def js(*p):
    return json.load(open(os.path.join(*p), encoding="utf-8"))


def b64z(b):
    return base64.b64encode(zlib.compress(bytes(b), 9)).decode()


def fnv(b):
    h = 0x811C9DC5
    for i in range(0, len(b), 1):
        h = ((h ^ b[i]) * 0x01000193) & 0xFFFFFFFF
    return h


def deltas(raw, n):
    """`n` frames of changes (`count`, then `index << 8 | value`), as lists of (index, value)."""
    out, off = [], 0
    for _ in range(n):
        (c,) = struct.unpack_from("<I", raw, off)
        v = struct.unpack_from(f"<{c}I", raw, off + 4)
        out.append([(x >> 8, x & 255) for x in v])
        off += 4 + 4 * c
    assert off == len(raw), (off, len(raw))
    return out


def median(v):
    s = sorted(v)
    return s[len(s) // 2]


# ---- the rule's network -------------------------------------------------------------------------------
class Net:
    """The netlist the engine embeds: its inputs, its gates in evaluation order as (op, a, b) over signal numbers
    (inputs first), its outputs."""

    def __init__(self, path):
        self.names, self.gates, self.outputs = [], [], {}
        idx = {}
        for line in open(path, encoding="utf-8"):
            t = line.split("#")[0].split()
            if not t:
                continue
            if t[0] == "INPUT":
                for n in t[1:]:
                    idx[n] = len(self.names)
                    self.names.append(n)
                self.n_in = len(self.names)
            elif t[0] == "OUTPUT":
                self.outputs[t[1]] = idx[t[2]]
            else:
                assert t[1] == "=" and t[2] in OPS, line
                a = [idx[x] for x in t[3:]]
                idx[t[0]] = len(self.names)
                self.names.append(t[0])
                self.gates.append((OPS[t[2]], a[0], a[1] if len(a) > 1 else a[0]))
        self.out = [self.outputs[f"o{k}"] for k in range(len(self.outputs))]
        lvl = [0] * len(self.names)
        for j, (_, a, b) in enumerate(self.gates):
            lvl[self.n_in + j] = 1 + max(lvl[a], lvl[b])
        self.level = lvl
        self.depth = max(lvl[o] for o in self.out)

    def evaluate(self, words, mask):
        v = list(words)
        for op, a, b in self.gates:
            v.append((~v[a] & mask) if op == 0 else v[a] & v[b] if op == 1 else v[a] | v[b] if op == 2 else v[a] ^ v[b])
        return v


def planes_of(cells, n=5):
    """Bit k of every cell as one integer per k: bit i belongs to cell i."""
    return [int(bytes(48 + ((c >> k) & 1) for c in reversed(cells)).decode(), 2) for k in range(n)]


def cells_of(planes, n):
    rows = [bin(p)[2:].zfill(n)[::-1] for p in planes]
    return bytes(sum((rows[k][i] == "1") << k for k in range(len(planes))) for i in range(n))


def inputs_of(net, planes, fw, full):
    """The network's inputs from the planes of a grid of width `fw` with nothing around it."""
    shift = {"c": 0, "n": fw, "e": -1, "s": -fw, "w": 1}
    out = []
    for name in net.names[:net.n_in]:
        p, s = planes[int(name[1:])], shift[name[0]]
        out.append((p << s) & full if s >= 0 else p >> -s)
    return out


# ---- pack A: plain cells on the CPU's tiles, a generation a frame --------------------------------------------
def pack_a():
    D = os.path.join(DUMP, "tiles")
    meta = js(D, "tiles.json")
    fx, fy, fw, fh = meta["frame"]
    n = fw * fh
    assert meta["from"] == meta["at"] - 1 and meta["frames"] >= LOOP_A + 2
    lead = bytearray(rd(D, "cells0.bin"))
    ch = deltas(rd(D, "cells_delta.bin"), meta["frames"] - 1)
    frames = [bytes(lead)]
    for d in ch[:LOOP_A + 1]:
        for i, v in d:
            lead[i] = v
        frames.append(bytes(lead))
    # frames[0] is generation at - 1; frames[1 + f] generation at + f
    cells0 = frames[1]
    assert cells0 == rd(os.path.join(DUMP, "tree"), "cells0.bin"), "the two runs agree on generation 20,480"
    # nothing lives in the frame's outer ring, so a grid with nothing around it steps as the universe does
    for c in frames:
        assert not any(c[:fw]) and not any(c[-fw:]) and not any(c[::fw]) and not any(c[fw - 1::fw])

    net = Net(NETLIST)
    assert (len(net.gates), net.n_in, net.depth) == (meta["gates"], meta["inputs"], meta["depth"])
    counts = collections.Counter(g[0] for g in net.gates)
    assert {k: counts[OPS[k.upper()]] for k in ("and", "or", "not", "xor")} == meta["counts"], (counts, meta["counts"])

    # the network steps the frame as the engine did, generation by generation
    full = (1 << n) - 1
    planes = planes_of(cells0)
    wx, wy = meta["word"]
    i0 = (wy - fy) * fw + (wx - fx)
    m32 = (1 << 32) - 1
    trace = struct.unpack(f"<{meta['frames'] * meta['signals']}I", rd(D, "trace.bin"))
    checks = {}
    for f in range(LOOP_A + 1):
        if f in (1, 8, 64, LOOP_A):
            checks[f] = fnv(frames[1 + f])
        ins = inputs_of(net, planes, fw, full)
        if f < 48 or f == LOOP_A:
            assert cells_of(planes, n) == frames[1 + f], f"the network's generation {meta['at'] + f} is the engine's"
            # the word's signals, as the engine's own network traces them
            v = net.evaluate([(p >> i0) & m32 for p in ins], m32)
            want = trace[(1 + f) * meta["signals"]:(2 + f) * meta["signals"]]
            assert tuple(v) == want, f"the word's signals at frame {f} are the engine's"
        if f == LOOP_A:
            break
        v = net.evaluate(ins, full)
        planes = [v[o] for o in net.out]

    # the tiles: where they lie, and per generation the strips each stepped and the strips that changed
    raw = rd(D, "tiles.bin")
    off, per = 0, []
    for _ in range(LOOP_A + 2):
        (c,) = struct.unpack_from("<I", raw, off)
        per.append([struct.unpack_from("<iiII", raw, off + 4 + 16 * i) for i in range(c)])
        off += 4 + 16 * c
    pos = [(t[0], t[1]) for t in per[0]]
    assert all([(t[0], t[1]) for t in p] == pos for p in per), "the same tiles in every generation"
    at = {p: i for i, p in enumerate(pos)}
    tile_bytes = bytearray()
    strips_sum = []
    for f in range(1, LOOP_A + 2):
        prev = [(t[3] & 0xFFFF) if t[2] != 0xFFFFFFFF else 0 for t in per[f - 1]]
        total = 0
        for i, (x, y, cnt, w) in enumerate(per[f]):
            def m(dx, dy):
                j = at.get((x + dx * TILE, y + dy * TILE))
                return prev[j] if j is not None else 0

            def wide(v):
                return (v | v << 1 | v >> 1) & 0xFFFF
            need = wide(m(0, 0)) | wide(m(1, 0)) | wide(m(-1, 0)) | m(0, -1) >> 15 | (m(0, 1) & 1) << 15
            stepped = cnt != 0xFFFFFFFF
            if stepped:
                assert bin(need).count("1") == cnt, ("the strips a tile steps follow from what its neighbours changed", f, x, y, cnt, bin(need))
                total += cnt
            else:
                need = 0
            tile_bytes += struct.pack("<HHB", need, w & 0xFFFF if stepped else 0, stepped | (w >> 16 & 1) << 1)
        strips_sum.append(total)
    # the run so far, from the paper's own record: tiles held and stepped, strips stepped, strips changed
    S = js(FIGPARTS, "figparts.json")["tiles"]["squares"]
    series = struct.unpack(f"<{S['gens'] * 4}I", rd(FIGPARTS, S["series"]))
    g_end = meta["at"] + LOOP_A
    for f, s in enumerate(strips_sum):
        assert series[(meta["at"] + f - 1) * 4 + 2] == s, "a generation's strips are the sum of its tiles'"
    hist = bytearray()
    for g in range(g_end):
        held, stepped, strips, changed = series[g * 4:g * 4 + 4]
        hist += struct.pack("<HBH", strips, stepped, changed)
    held = series[(meta["at"] - 1) * 4]
    rows = meta["rows"][1:LOOP_A + 2]
    cost = {k: median([r["us_" + k] for r in rows]) for k in ("cells", "tiles", "planes", "trace", "step")}
    names = net.names
    # Selection's rectangle: inside the frame, on tiles the engine holds, the cursor's word in it; and the states its cells take
    sx, sy, sw, sh = SEL
    assert fx <= sx and sx + sw <= fx + fw and fy <= sy and sy + sh <= fy + fh and sx <= wx and wx + 32 <= sx + sw and sy <= wy < sy + sh
    on = {(tx, ty) for ty in range(sy // TILE * TILE, sy + sh, TILE) for tx in range(sx // TILE * TILE, sx + sw, TILE)}
    assert on <= set(pos) and len(on) == 9 and sx % TILE and sy % TILE, "the rectangle cuts nine held tiles"
    states = set()
    for c in frames[1:LOOP_A + 2]:
        for y in range(sy - fy, sy - fy + sh):
            states.update(c[y * fw + sx - fx:y * fw + sx - fx + sw])
    states.discard(0)
    # the most of its cells one generation changes, for the scale of that series

    def part(c):
        return b"".join(c[y * fw + sx - fx:y * fw + sx - fx + sw] for y in range(sy - fy, sy - fy + sh))
    cut = [part(c) for c in frames[1:LOOP_A + 2]]
    most = max(sum(1 for p, q in zip(u, v) if p != q) for u, v in zip(cut, cut[1:]))
    j = dict(at=meta["at"], frame=meta["frame"], palette=meta["palette"], word=meta["word"], tile=TILE, strip=STRIP, loop=LOOP_A,
             sel=list(SEL), sel_states=sorted(states), sel_most=most,
             net=dict(n_in=net.n_in, names=names, gates=[list(g) for g in net.gates], out=net.out, level=net.level, depth=net.depth,
                      counts=meta["counts"]),
             tiles=[list(p) for p in pos], held=held, cost=cost, check={str(k): v for k, v in checks.items()},
             pattern=meta["pattern"], rule=meta["rule"])
    return j, dict(cells0=cells0, tiles=tile_bytes, hist=hist), dict(net=net, frames=frames, per=per, cost=cost)


def pack_t():
    """The rule's table as its file writes it: a row a transition, five masks of the states its cells may have and the new
    state (or, negative, the cell whose state it takes), the names the file gives them, and the pairs of cells a variable
    written twice holds to one state."""
    path = os.path.join(ROOT, "ghl", "src", "rule", "generated", "Hutton32.table")
    var, rows, names, bound, sym = {}, [], [], [], ""
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.split("#")[0].strip()
        if line.startswith("symmetries:"):
            sym = line.split(":")[1]
        m = re.match(r"var (\w+)\s*=\s*\{(.*)\}", line)
        if m:
            var[m[1]] = frozenset(int(x) for x in m[2].split(","))
        elif re.fullmatch(r"\w+(,\w+){5}", line.replace(" ", "")):
            f = line.replace(" ", "").split(",")
            sets = [var[x] if x in var else {int(x)} for x in f[:5]]
            rows.append([sum(1 << v for v in s) for s in sets] + [-1 - f.index(f[5]) if f[5] in var else int(f[5])])
            names.append(f)
            bound.append([[a, b] for a in range(5) for b in range(a + 1, 5) if f[a] == f[b] and f[a] in var])
    assert len(rows) == 296 and sym == "none"
    return dict(file=os.path.basename(path), sym=sym, rows=rows, names=names, bound=bound), {}


def write_pack(name, j, bins):
    os.makedirs(os.path.join(OUT, "data"), exist_ok=True)
    body = ("/* Written by ui/tools/mock_vis.py: do not edit. */\nV.pack(" + json.dumps(name) + "," + json.dumps(j, separators=(",", ":"), ensure_ascii=False)
            + ",{" + ",".join(f'{json.dumps(k)}:"{b64z(v)}"' for k, v in bins.items()) + "});\n")
    p = os.path.join(OUT, "data", name + ".js")
    open(p, "w", encoding="utf-8", newline="\n").write(body)
    return len(body)


# ---- the network's drawing: where every gate and wire lies, at the three sizes it is drawn ---------------------
# The drawing is the one of the main window's mockup (mock_main.circuit): the same layout with the same least
# distances, the same shapes, rows and brackets. `u` scales all of it; at 1 it is that drawing, point for point.
LAYOUTS = {  # step: width, height, scale, pixels a cell of the rows of planes, room above, below, left, right
    "2": dict(w=756, h=170, u=0.62, q=3, head=30, foot=10, mx=44, right=10),
    "3": dict(w=1204, h=268, u=1.0, q=4.5, head=46, foot=16, mx=66, right=22),
    "4": dict(w=1780, h=1040, u=1.76, q=9, head=20, foot=44, mx=104, right=44),
}


def pack_net(net):
    from ddgraph import layered
    names = net.names
    ins = names[:net.n_in]
    groups = []
    for n_ in ins:
        if n_[0] not in groups:
            groups.append(n_[0])
    assert groups == list("cnesw") and len(ins) == 25
    preds = {names[net.n_in + j]: sorted({names[a], names[b]}, key=names.index) for j, (_, a, b) in enumerate(net.gates)}
    outs = [names[o] for o in net.out]
    idx = {n_: i for i, n_ in enumerate(names)}
    out = {}
    for key, o in LAYOUTS.items():
        w, h, u, q = o["w"], o["h"], o["u"], o["q"]
        top, bottom = o["head"], h - o["foot"]
        hgt = bottom - top
        in_y = {n_: top + hgt * (i + 0.5 + 0.6 * groups.index(n_[0])) / (len(ins) + 0.6 * (len(groups) - 1)) for i, n_ in enumerate(ins)}
        out_y = {s: top + hgt * (0.5 + 0.13 * (k - 2)) for k, s in enumerate(outs)}
        mat = 32 * q
        mx, ox = o["mx"], w - o["right"] - mat
        gx0, gx1 = mx + mat + 16 * u, ox - 16 * u
        L = layered(preds, gx0, gx1, top, bottom, in_y=in_y, out_y=out_y, node_gap=5.4 * u, wire_gap=2.3 * u)
        pos = [None] * len(names)
        for node, (x, y) in L.pos.items():
            if node in idx and idx[node] >= net.n_in:
                pos[idx[node]] = [round(x, 1), round(y, 1)]
        assert all(p_ is not None for p_ in pos[net.n_in:]), "every gate has a place"
        wires = []
        for sig, (xa, ya), (xb, yb) in L.wires:
            wires += [idx[sig], round(xa, 1), round(ya, 1), round(xb, 1), round(yb, 1)]
        out[key] = dict(w=w, h=h, u=u, q=q, mx=mx, ox=ox, gx0=round(gx0, 1), gx1=round(gx1, 1), top=top, bottom=bottom,
                        in_y=[round(in_y[n_], 1) for n_ in ins], out_y=[round(L.pins[s][1] if s in L.pins else out_y[s], 1) for s in outs],
                        pos=pos, wires=wires, crossings=L.crossings)
    return out


# ---- the icons of the states, as the rule file ships them -----------------------------------------------------
def pack_icons(palette):
    """`Hutton32b.rule` draws its 32 states at 7, 15 and 31 pixels; Hutton32 has the same states and colours and no
    icons of its own. A strip of the 31 icons a size, RGBA."""
    text = open(RULE_ICONS, encoding="utf-8", errors="replace").read()
    strings = re.findall(r'"([^"]*)"', text[text.index("@ICONS"):])
    i, bins = 0, {}
    while i < len(strings):
        w, hh, ncol, cpp = map(int, strings[i].split()[:4])
        assert cpp == 1 and hh % w == 0, strings[i]
        colour = {}
        for line in strings[i + 1:i + 1 + ncol]:
            m = re.search(r"c\s+(#[0-9A-Fa-f]{6}|None)", line[1:])
            colour[line[0]] = None if m[1] == "None" else tuple(int(m[1][k:k + 2], 16) for k in (1, 3, 5))
        rows = strings[i + 1 + ncol:i + 1 + ncol + hh]
        n = hh // w
        assert n == 31, (w, n)
        grey = all(c is None or c[0] == c[1] == c[2] for c in colour.values())
        px = bytearray(w * n * w * 4)                       # a strip: icon k at x = k * w
        for k in range(n):
            for y in range(w):
                for x in range(w):
                    c = colour[rows[k * w + y][x]]
                    if c is None or c == (0, 0, 0):
                        continue
                    if grey:
                        c = tuple(round(v * c[0] / 255) for v in palette[k + 1])
                    o = (y * w * n + k * w + x) * 4
                    px[o:o + 4] = bytes(c) + b"\xff"
        bins["i" + str(w)] = px
        i += 1 + ncol + hh
    assert sorted(bins) == ["i15", "i31", "i7"], sorted(bins)
    return dict(sizes=[7, 15, 31], states=31, file="Hutton32b.rule"), bins


# ---- pack B: the recursion, a step of 8 generations a frame ----------------------------------------------------
def pack_b(ctx):
    D = os.path.join(DUMP, "tree")
    T = js(D, "tree.json")
    fx, fy, fw, fh = T["frame"]
    assert T["at"] == 20480 and T["step"] == 8 and T["frames"] >= LOOP_B and T["levels"] == [4, 14]
    frames = ctx["frames"]                       # frames[1 + g] is generation at + g
    rows = T["rows"][:LOOP_B]
    # the requests: level, outcome | wave << 4, centre
    raw = rd(D, "req.bin")
    off, req, req_n = 0, bytearray(), []
    for f in range(LOOP_B):
        (c,) = struct.unpack_from("<I", raw, off)
        off += 4
        assert c == rows[f]["requests"]
        brute = 0
        for i in range(c):
            l, o, w, _, cx, cy, _id = struct.unpack_from("<BBBBhhI", raw, off + 12 * i)
            req += struct.pack("<BBhh", l, o | w << 4, cx, cy)
            if l == 4 and o == 2:
                brute += 1
                # the window computed holds the page's cells: 16 x 16 around its centre, at the wave's generation
                assert 8 <= cx <= fw - 8 and 8 <= cy <= fh - 8 and w in (1, 2)
        assert brute == rows[f]["tables"][0]["brute"]
        req_n.append(c)
        off += 12 * c
    # the IDs after each step: level 4 on its lattice, levels 5 and 6 with their places
    raw = rd(D, "ids.bin")
    off, ids4, ids56, n4, n5, n6 = 0, bytearray(), bytearray(), [], [], []
    for f in range(LOOP_B):
        for l in (3, 4, 5, 6):
            (c,) = struct.unpack_from("<I", raw, off)
            off += 4
            size = 4 if l < 5 else 8
            blk = raw[off:off + size * c]
            off += size * c
            if l == 4:
                cells = frames[1 + 8 * (f + 1)]
                full = sum(1 for ty in range(0, fh, 16) for tx in range(0, fw, 16)
                           if any(cells[(ty + r) * fw + tx:(ty + r) * fw + tx + 16].strip(b"\0") for r in range(16)))
                assert full == c == rows[f]["tables"][0]["placed"], "the non-empty tiles of 16 x 16 are the lattice's"
                ids4 += blk
                n4.append(c)
            elif l == 5:
                ids56 += blk
                n5.append(c)
            elif l == 6:
                ids56 += blk
                n6.append(c)
    # the table of the floor's level after each step
    slots0 = rd(D, "slots0.bin")
    sd = deltas(rd(D, "slots_delta.bin"), T["frames"] - 1)[:LOOP_B - 1]
    assert len(slots0) == rows[0]["tables"][0]["slots"] and sum(1 for b in slots0 if b) == rows[0]["tables"][0]["nodes"]
    sdelta = bytearray()
    for d in sd:
        sdelta += struct.pack("<I", len(d)) + b"".join(struct.pack("<I", i << 8 | v) for i, v in d)
    # the run's history: per step and level 4..14, hits, descends, brutes. Whole steps before the frames written
    # are summed in spans of equal width on a logarithmic axis; the last ones are kept step by step.
    hs = T["history_steps"]
    H = struct.unpack(f"<{hs * 11 * 3}I", rd(D, "history.bin"))
    first = T["at"] // 8                       # steps before the first frame written
    assert hs == first + T["frames"]
    for f in range(LOOP_B):
        for t in rows[f]["tables"]:
            k = ((first + f) * 11 + t["level"] - 4) * 3
            assert tuple(H[k:k + 3]) == (t["hit"], t["descend"], t["brute"]), "the history's last steps are the steps written"
    KEEP = 256
    spans, s0 = [], 0
    edge = 1
    while s0 < first - KEEP:
        s1 = min(first - KEEP, max(s0 + 1, int(round(edge * 2 ** 0.125))))
        edge = max(edge * 2 ** 0.125, s1)
        acc = [0] * 33
        for s in range(s0, s1):
            for i in range(33):
                acc[i] += H[s * 33 + i]
        spans.append([s0, s1] + acc)
        s0 = s1
    recent = bytearray()
    for s in range(first - KEEP, first + LOOP_B):
        v = H[s * 33:s * 33 + 33]
        assert max(v) < 65536
        recent += struct.pack("<33H", *v)
    for r in rows:
        for t in r["tables"]:
            while t["displacement"] and t["displacement"][-1] == 0:
                t["displacement"].pop()
    M = js(os.path.join(DUMP, "memo"), "memo.json")          # the same steps through the universe's own interface: what each fetch costs
    cost = {k: median([r["us_" + k] for r in M["rows"][:LOOP_B]]) for k in ("step", "outcomes", "ids", "map")}
    cost["engine"] = median([r["us_step"] for r in rows])
    j = dict(at=T["at"], step=8, frame=T["frame"], loop=LOOP_B, cost=cost, follow=T["follow"], kernel=T["kernel"], node_bytes=T["node_bytes"], base=T["base"],
             levels=T["levels"], rows=rows, spans=spans, keep=KEEP, first=first)
    packs = {
        "b": (j, dict(recent=recent)),
        "breq": (dict(n=req_n), dict(req=req)),
        "bids": (dict(n4=n4, n5=n5, n6=n6), dict(ids4=ids4, ids56=ids56)),
        "bslots": (dict(slots=len(slots0)), dict(slots0=slots0, delta=sdelta)),
    }
    return packs


# ---- pack C: one epoch of the GPU's active tiles, a dispatch of 16 generations a frame ------------------------------
def pack_c(ctx):
    G = js(FIGDATA, "figdata.json")
    g = G["gpu"]
    assert G["at"] == 20480 and G["pattern"] == "squares.rle" and (g["tile_w"], g["tile_h"], g["k"]) == (64, 48, 16)
    fr = G["frame"]
    fx, fy, fw, fh = fr["x"], fr["y"], fr["w"], fr["h"]
    ox, oy = g["origin"]
    assert (fx - ox) % 64 == 0 and (fy - oy) % 48 == 0 and fw % 64 == 0 and fh % 48 == 0
    tx0, ty0 = (fx - ox) // 64, (fy - oy) // 48
    frames = ctx["frames"]
    disp = []
    for jx, d in enumerate(g["dispatches"]):
        r = d["rect"]
        if jx < LOOP_A // 16:
            # what the page will find by itself: the tiles whose cells a dispatch changed, the tiles with live cells
            a, b = frames[1 + 16 * jx], frames[1 + 16 * (jx + 1)]
            ch = lv = 0
            for ty in range(fh // 48):
                for tx in range(fw // 64):
                    rows_a = [a[(ty * 48 + y) * fw + tx * 64:(ty * 48 + y) * fw + tx * 64 + 64] for y in range(48)]
                    rows_b = [b[(ty * 48 + y) * fw + tx * 64:(ty * 48 + y) * fw + tx * 64 + 64] for y in range(48)]
                    ch += rows_a != rows_b
                    lv += any(x.strip(b"\0") for x in rows_b)
            assert (ch, lv) == (d["changed"], d["live"]), ("a dispatch's changed and live tiles are the frames'", jx, ch, lv, d["changed"], d["live"])
        for tx, ty in d["stepped"]:
            assert r[0] <= tx < r[2] and r[1] <= ty < r[3]
        disp.append(dict(rect=r, listed=d["listed"], changed=d["changed"], live=d["live"], stepped=[ty * g["ntx"] + tx for tx, ty in d["stepped"]]))
    S = js(os.path.join(DUMP, "session"), "session.json")
    col = {c: i for i, c in enumerate(S["columns"])}
    gpu = [r for r in S["rows"] if r[col["holder"]] == "gpu-tiles" and r[col["rate"]] > 0]
    rate = median([r[col["rate"]] for r in gpu])
    stride = median([r[col["stride_generations"]] for r in gpu])
    j = dict(at=G["at"], tile=[64, 48], k=16, origin=g["origin"], ntx=g["ntx"], nty=g["nty"], live_box=g["live_box"], list_from=g["list_from"],
             frame_tile=[tx0, ty0], dispatches=disp, record=g["record"], sum_changed=g["sum_changed"], sum_live=g["sum_live"],
             rate=rate, stride=stride, lanes_tile=[25, 29])
    return j, {}


# ---- pack W: what is measured in wall time: a session, the races, the film, each engine by run length -----------------
def pack_w():
    S = js(os.path.join(DUMP, "session"), "session.json")
    col = {c: i for i, c in enumerate(S["columns"])}
    keep = ("t", "generation", "rate", "holder", "stride_generations", "stride_seconds", "held", "changed", "frame_rate")
    eng = ["recursion", "cells", "gpu-tiles", "events", "gpu-table"]
    srows = [[(eng.index(r[col[k]]) if k == "holder" else r[col[k]]) for k in keep] for r in S["rows"]]
    R = js(os.path.join(DUMP, "race"), "race.json")
    film, bins = [], {}
    for r in R["rows"]:
        st = rd(os.path.join(DUMP, "race"), f"state_{r['k']}.bin")
        assert len(st) == R["frame"][2] * R["frame"][3]
        bins[f"s{r['k']}"] = st
        film.append(dict(k=r["k"], generation=r["generation"], seconds=r["since_start"], stride=r["generations"], stride_seconds=r["seconds"],
                         holder=r["holder"], population=r["population"]))
    # each engine alone and the race, by run length
    log = os.path.join(ROOT, "research", "logs", "2026-11-29", "ghl-squares-runlength.tsv")
    lines = [l.rstrip("\n").split("\t") for l in open(log, encoding="utf-8") if l.strip()]
    head, body = lines[0], lines[1:]
    lengths = []
    for r in body:
        d = dict(zip(head, r))
        assert d["pattern"].endswith("squares.rle") and d["state"] == "same,same,same,same,same"
        lengths.append(dict(generations=int(d["generations"]), recursion=float(d["ghl_host_s"]), cells=float(d["ghl_tiles_s"]),
                            gpu=float(d["ghl_shared_s"]), race=float(d["ghl_gpu_s"])))
    j = dict(session=dict(seconds=S["seconds"], every=S["every"], gpu_ready=S["gpu_ready_s"], longest_hold_ms=S["longest_hold_ms"], columns=list(keep), rows=srows),
             engines=eng, film=film, frame=R["frame"], lengths=lengths, log="research/logs/2026-11-29/ghl-squares-runlength.tsv")
    return j, bins


# ---- pack E: a turmite on the events, a generation a frame --------------------------------------------------------
def pack_e():
    D = os.path.join(DUMP, "events")
    E = js(D, "events.json")
    P = js(FIGPARTS, "figparts.json")["events"]
    n = int(P["gens"])
    series = struct.unpack(f"<{n * 2}I", rd(FIGPARTS, P["series"]))
    assert P["file"] == E["pattern"]
    for g, ev, _, _ in E["rows"][:64]:
        assert series[(g - 1) * 2] == ev or series[g * 2] == ev, "the evaluated cells are the paper's record"
    # the grid's area whenever it changes: generation, cells
    grid, last = [], None
    for g in range(n):
        if series[g * 2 + 1] != last:
            last = series[g * 2 + 1]
            grid.append([g + 1, last])
    ev = bytes(min(255, series[g * 2]) for g in range(n))
    j = dict(pattern=E["pattern"], rule=E["rule"], states=E["states"], at=E["from"], frames=E["frames"], frame=E["frame"], palette=E["palette"],
             rows=[[r[1], r[3]] for r in E["rows"]], grid=grid, gens=n, evaluated=int(P["evaluated"]), population=int(P["population"]))
    return j, dict(cells0=rd(D, "cells0.bin"), delta=rd(D, "cells_delta.bin"), events=rd(D, "events.bin"), series=ev)


# ---- pack M: the machine while a session plays ------------------------------------------------------------------------
M_COLS = ("t", "core0", "core1", "core2", "core3", "process", "set", "used", "load", "controller", "vram", "power", "temperature", "clock", "memory_clock", "fan",
          "up", "down", "holder", "generation", "rate", "frames", "host", "grids", "woken", "changed", "live", "rect")


def pack_m():
    """A sample every tenth of a second. The system's counters are sums: a load is the busy share of the half second
    before the sample. What is read less often than that (the card, four times a second; its link and the universe,
    once) is held until the next reading. The machine's parts and the rates measured on them are the paper's own
    (research/tools/fig_gpu_tiles.py, from `gpu-mem.txt`)."""
    import fig_gpu_tiles as gt
    M = js(os.path.join(DUMP, "machine"), "machine.json")
    col = {c: i for i, c in enumerate(M["columns"])}
    R, n = M["rows"], M["processors"]
    assert abs(M["every"] - 0.05) < 1e-9 and len(R) == round((M["before"] + M["seconds"] + M["after"]) / M["every"])
    assert M["card_columns"] == "utilization.gpu,utilization.memory,memory.used,memory.total,power.draw,temperature.gpu,clocks.current.graphics,clocks.current.memory,fan.speed"
    eng = ["recursion", "cells", "gpu-tiles", "events", "gpu-table"]
    card = [(t, [float(x) for x in line.split(",")]) for t, line in M["card"]]
    head = [line for _, line in M["link"] if line.lstrip().startswith("#")]
    assert head[0].split() == ["#", "gpu", "rxpci", "txpci"] and head[1].split()[-2:] == ["MB/s", "MB/s"], head
    link = [(t, [float(x) for x in line.split()[1:3]]) for t, line in M["link"] if not line.lstrip().startswith("#")]
    stats = M["stats"]
    # the machine recorded is the paper's
    assert n == gt.HOST["cores"] == 4 and abs(M["memory"] / 2 ** 30 - gt.HOST["ram_gb"]) < 0.5 and abs(card[0][1][3] / 1024 - gt.GPU["vram_gb"]) < 0.5
    m = gt.measured()
    tile = dict(w=64, h=48, k=16, window=[128, 80], read=4 * 80 * 4 * 5, written=2 * 48 * 4 * 5, arrays=2 * 4 * 80 * 4 * 5)
    assert abs((tile["read"] + tile["written"]) / (tile["w"] * tile["h"] * tile["k"]) - m["tile_bytes"]) < 1e-12

    def held(series):
        """The reading in force at each moment asked for, the moments rising."""
        k = 0

        def at(t):
            nonlocal k
            while k + 1 < len(series) and series[k + 1][0] <= t:
                k += 1
            return series[k]
        return at
    c_at, l_at, s_at = held(card), held(link), held([(x[0], x) for x in stats])
    rows = []
    for i in range(0, len(R), 2):
        r = R[i]
        a, b = (max(0, i - 10), i) if i else (0, 2)
        ca, cb = R[a][col["cores"]], R[b][col["cores"]]
        total = sum(cb[2 * k + 1] - ca[2 * k + 1] for k in range(n))
        cores = [round(100 * (cb[2 * k] - ca[2 * k]) / (cb[2 * k + 1] - ca[2 * k + 1]), 1) for k in range(n)]
        process = round(100 * (R[b][col["process_time"]] - R[a][col["process_time"]]) / total, 1)
        cd, lk, st = c_at(r[0])[1], l_at(r[0])[1], s_at(r[0])[1]
        tl = st[7]
        assert tl is None or tl[2:5] == [tile["w"], tile["h"], tile["k"]], tl
        rows.append([round(r[0], 1)] + cores + [process, round(r[col["process_set"]] / 2 ** 20, 1), round((M["memory"] - r[col["memory_free"]]) / 2 ** 20),
                    cd[0], cd[1], cd[2], cd[4], cd[5], cd[6], cd[7], cd[8], lk[0], lk[1], eng.index(r[col["holder"]]), r[col["generation"]],
                    round(r[col["rate"]]), round(r[col["frame_rate"]], 1), round(st[1] / 2 ** 20, 1), round(sum(st[2:6]) / 2 ** 20, 1)]
                    + ([tl[7], tl[5], tl[6], (tl[10] - tl[8]) * (tl[11] - tl[9])] if tl else [0, 0, 0, 0]))
        assert len(rows[-1]) == len(M_COLS) and all(0 <= c <= 100.5 for c in cores), rows[-1]
    assert all(b[M_COLS.index("generation")] >= a[M_COLS.index("generation")] for a, b in zip(rows, rows[1:]))
    grid = next(x[7][:2] for x in stats if x[7])
    asked = [x[9] for x in stats if x[7]]
    up, down = max(m["up"], key=lambda x: x[2]), max(m["down"], key=lambda x: x[2])
    rates = dict(host_read=m["host_read"], host_threads=m["threads"], host_copy=m["host_copy"], host_nominal=round(gt.HOST["ram_nominal"], 1),
                 up=up[2], up_block=up[0], down=down[2], down_block=down[0], link_nominal=round(gt.PCIE3_LANE * gt.HOST["link_width"], 1),
                 vram_read=round(m["vram_read"]), vram_copy=round(m["vram_copy"]), vram_nominal=round(m["nominal"]), l2_read=round(m["l2_read"]),
                 l1_read=round(m["l1_read"]), shared=round(m["shared"]))
    j = dict(pattern=M["pattern"], before=M["before"], seconds=M["seconds"], after=M["after"], every=0.1, columns=list(M_COLS), rows=rows, engines=eng,
             memory=round(M["memory"] / 2 ** 20), vram=card[0][1][3], frame_bytes=M["frame_bytes"], view=M["view"], gpu_ready=M["gpu_ready_s"],
             asked_us=median(asked), grid=grid, host=gt.HOST, gpu=gt.GPU, rates=rates, tile=tile, log="research/logs/2026-11-30/gpu-mem.txt")
    return j, {}


# ---- every network the library embeds, for the Rules window's drawing (mock_rules.py) ----------------------------------
# Read from ghl's own netlists (ghl/src/rule/generated: von Neumann's family beside them, the other tables in tables/),
# the facts from each file's head as ruletable2netlist wrote them, and laid out once by ddgraph in columns by depth;
# a drawing scales the layout. A layout is kept in research/out/gallery under the hash of its netlist, so only a
# network that changed is laid out again (the largest, some 5,000 gates, takes a minute).
GALLERY = os.path.join(ROOT, "ghl", "src", "rule", "generated")
GALLERY_CACHE = os.path.join(ROOT, "research", "out", "gallery")
GW, GH = 1780, 1040                    # the drawing a network is laid out in: step 4's
FAMILY = ("hutton32", "hutton32b", "nobili32", "jvn29")
NBHD = {"vonNeumann": "von Neumann", "Moore": "Moore", "hexagonal": "hexagonal", "oneDimensional": "one-dimensional"}


def netlist_of(path):
    """A netlist file: its head (name, states, neighbourhood, transitions, how it was proven, gates by kind, depth),
    its inputs, its gates in order and its outputs."""
    head, ins, gates, outs = [], [], [], []
    for line in open(path, encoding="utf-8"):
        line = line.rstrip("\n")
        if line.startswith("#"):
            head.append(line[1:].strip())
        elif line.startswith("INPUT"):
            ins += line.split()[1:]
        elif line.startswith("OUTPUT"):
            _, o, sig = line.split()
            outs.append((o, sig))
        elif line.strip():
            m = re.fullmatch(r"(\S+) = (AND|OR|XOR|NOT) (\S+)(?: (\S+))?", line.strip())
            assert m, f"{path}: {line}"
            gates.append((m[1], m[2], [a for a in (m[3], m[4]) if a]))
    m = re.match(r"(\S+) \((\d+) states, (\w+)(?:, (\d+) transitions)?\)", head[0])
    k = re.match(r"(\d+) gates \(AND (\d+), OR (\d+), XOR (\d+), NOT (\d+)\), depth (\d+)", head[2])
    assert m and k, f"{path}: its head"
    names = set(ins) | {g[0] for g in gates}
    assert all(a in names for _, _, args in gates for a in args) and all(sig in names for _, sig in outs), f"{path}: a signal not defined"
    assert int(k[1]) == len(gates), f"{path}: {k[1]} gates in its head, {len(gates)} in it"
    return dict(name=m[1], states=int(m[2]), nbhd=NBHD.get(m[3], m[3]), transitions=int(m[4] or 0), proof=head[1].rstrip("."),
                by=dict(AND=int(k[2]), OR=int(k[3]), XOR=int(k[4]), NOT=int(k[5])), depth=int(k[6])), ins, gates, outs


def apart(ins, gates, outs, h):
    """How far apart the gates of a column stand in a layout `h` high: so far that the fullest column takes nine tenths
    of it, a wire that passes a column having half a gate's room there (compose::circuit::apart)."""
    level = {n_: 0 for n_ in ins}
    for g, _, a in gates:
        level[g] = 1 + max((level.get(x, 0) for x in a), default=0)
    last = dict(level)
    for g, _, a in gates:
        for x in a:
            if x in last:
                last[x] = max(last[x], level[g])
    columns = max(level.values()) + 1
    for _, sig in outs:
        if sig in last:
            last[sig] = columns
    full = [0.0] * (columns + 1)
    for g, _, _ in gates:
        full[level[g]] += 1
    for sig, l_ in level.items():
        for c in range(l_ + 1, last[sig]):
            full[c] += .5
    return min(40.0, max(1.2, .9 * h / max(full + [1.0])))


def gallery_layout(ins, gates, outs, raw):
    """Where every gate and wire lies in GW x GH, kept by the netlist's hash."""
    from ddgraph import layered
    key = "%08x-%d-%d-3" % (fnv(raw), GW, GH)
    os.makedirs(GALLERY_CACHE, exist_ok=True)
    path = os.path.join(GALLERY_CACHE, key + ".json")
    if os.path.exists(path):
        return js(path)
    # the inputs at the left, a group a neighbour (the letters of its name: c, n, ne, e, …), a little apart
    groups = []
    for n_ in ins:
        g_ = re.match(r"[a-z]+", n_)[0]
        if g_ not in groups:
            groups.append(g_)
    gi = {n_: groups.index(re.match(r"[a-z]+", n_)[0]) for n_ in ins}
    top, bottom, x0, x1 = 24, GH - 24, 40, GW - 40
    hgt = bottom - top
    in_y = {n_: top + hgt * (i + 0.5 + 0.6 * gi[n_]) / (len(ins) + 0.6 * (len(groups) - 1)) for i, n_ in enumerate(ins)}
    gate_names = {g[0] for g in gates}
    pins = [sig for _, sig in outs if sig in gate_names]
    pins = list(dict.fromkeys(pins))
    # the outputs spread over the middle three fifths: pinned close together they drew every gate into a narrow band
    out_y = {sig: top + hgt * (0.2 + 0.6 * (k + 0.5) / len(pins)) for k, sig in enumerate(pins)}
    gap = apart(ins, gates, outs, hgt)
    L = layered({g: list(a) for g, _, a in gates}, x0, x1, top, bottom, in_y=in_y, out_y=out_y, node_gap=gap, wire_gap=gap / 2)
    idx = {n_: i for i, n_ in enumerate(ins)}
    for j, g in enumerate(gates):
        idx[g[0]] = len(ins) + j
    out = dict(key=key, in_y=[round(in_y[n_], 1) for n_ in ins], pos=[[round(L.pos[g][0], 1), round(L.pos[g][1], 1)] for g, _, _ in gates],
               out_y=[round(L.pins[sig][1] if sig in L.pins else out_y.get(sig, in_y.get(sig, GH / 2)), 1) for _, sig in outs],
               wires=[[idx[sig], round(xa, 1), round(ya, 1), round(xb, 1), round(yb, 1)] for sig, (xa, ya), (xb, yb) in L.wires],
               crossings=L.crossings)
    json.dump(out, open(path, "w", encoding="utf-8"), separators=(",", ":"))
    return out


# ---- the visuals: a name, the file its drawing is in, the data it needs, its sizes at the first three steps ----------
S1, S2, S3 = (288, 104), (420, 300), (760, 520)
NET2, NET3 = (756 + 36, 170 + 110), (1204 + 36, 268 + 114)     # the network's drawing and the panel's own edge
VIS = (
    # the rule as a circuit
    ("visrule.word", "Network", "rule", ("a", "net", "icons"), (S1, NET2, NET3)),
    ("visrule.rows", "Gate rows", "rule", ("a",), (S1, (420, 344), (760, 514))),
    ("visrule.cells", "Word", "rule", ("a", "icons"), (S1, (420, 262), (760, 308))),
    ("visrule.planes", "Bit-planes", "rule", ("a", "icons"), (S1, (420, 212), (760, 428))),
    ("visrule.gate", "Gate", "rule", ("a",), (S1, (420, 312), S3)),
    ("visrule.share", "Wire share", "rule", ("a", "net"), (S1, NET2, NET3)),
    ("visrule.paths", "Paths", "rule", ("a", "icons"), (S1, (420, 258), (760, 434))),
    ("visrule.table", "Table loads", "rule", ("a", "icons"), (S1, (420, 210), (760, 370))),
    ("visrule.transitions", "Transitions", "rule", ("a", "t", "icons"), (S1, (420, 446), (760, 520))),
    # the recursion's memo
    ("vismemo.tree", "Quadtree", "memo", ("a", "b", "bids"), (S1, (420, 380), (760, 596))),
    ("vismemo.computed", "Computed", "memo", ("a", "b", "breq"), (S1, (456, 420), (760, 580))),
    ("vismemo.node", "Memo entry", "memo", ("a", "b", "icons"), (S1, (420, 324), (760, 440))),
    ("vismemo.table", "Memo table", "memo", ("a", "b", "bslots"), (S1, (420, 366), (760, 650))),
    ("vismemo.learning", "Learning", "memo", ("a", "b"), (S1, (420, 348), (760, 568))),
    ("vismemo.waves", "Waves", "memo", ("a", "b", "breq"), (S1, (420, 356), (760, 572))),
    ("vismemo.floor", "Floor", "memo", ("a", "b", "breq", "icons"), (S1, (456, 400), (760, 564))),
    # the engines at work
    ("viseng.strips", "Strips", "eng", ("a",), (S1, (420, 300), (760, 490))),
    ("viseng.selection", "Selection", "eng", ("a", "icons"), (S1, (448, 318), (900, 504))),
    ("viseng.work", "Tiles", "eng", ("a",), (S1, (420, 300), (760, 520))),
    ("viseng.events", "Events", "eng", ("e",), (S1, (456, 350), S3)),
    ("viseng.epoch", "Epoch", "eng", ("a", "c"), (S1, (420, 316), (760, 480))),
    ("viseng.cone", "Light cone", "eng", ("a", "c"), (S1, (420, 334), (760, 494))),
    ("viseng.lanes", "Lanes", "eng", ("a", "c"), (S1, (420, 296), (840, 440))),
    ("viseng.machine", "Machine", "eng", ("m",), (S1, (460, 292), (980, 600))),
    ("viseng.holder", "Holder", "eng", ("w",), (S1, (420, 260), (760, 420))),
    ("viseng.race", "Races", "eng", ("w",), (S1, (420, 310), (760, 470))),
    ("viseng.film", "Film", "eng", ("w", "a"), (S1, (420, 360), S3)),
    ("viseng.lengths", "Run lengths", "eng", ("w",), (S1, (420, 320), (760, 540))),
)
# what the mockups leave out, and why: these show data that do not move while a universe runs
STATIC = ("visrule.compile", "visrule.cost", "viseng.cost",
          "visres.universes", "visres.floor", "visres.suite", "visres.xl-ratio", "visres.xl-rate", "visres.here", "visres.again")

PAGE = """<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<title>{name} · a GHL visual at its four steps of detail</title>
<meta name="viewport" content="width=device-width,initial-scale=1">
<link rel="stylesheet" href="../../kit/kit.css">
<link rel="stylesheet" href="vis.css">
</head>
<body class="app k-ground">
<!-- Written by ui/tools/mock_vis.py: do not edit. {item}: {title}. -->
<svg width="0" height="0" style="position:absolute" aria-hidden="true">{symbols}</svg>
<div class="v-page"></div>
<script src="vis.js"></script>
<script src="env.js"></script>
<script src="{file}.js"></script>
{packs}
<script>V.conf={conf};V.start();</script>
</body></html>
"""


# ---- a visual with nothing to show ----------------------------------------------------------------------------------------------
# The cases the part is drawn in (ui/tools/vis/nodata.js lays them out; its look is the kit's .k-nodata). What a case says is what
# the program says: `said` are the pieces of it in ui/src/nodata.rs, where every such reason is made, and pages() looks for them there.
TURMITE = "AbsoluteTurmite_1N10S11S30N21W01N11S20E1"        # the rule of Events' drawing (Highway2074575.rle): ten states, a tree
LONGEST = "Turmite_611000000000000000000126000000000000000000142422582612000000313042183223313144245346243124284314000000000143125285315000000000343126286316000000000"
OTHER = ("file.library", "Open another pattern")
NO_NETWORK = dict(visual="visrule.word", kind="never", head="No gate network", act=OTHER, about=TURMITE, why=TURMITE + " is run from its decision tree, one cell at a time.",
                  said=(" is run from its decision tree, one cell at a time.",))
MEMO_RESTS = dict(visual="vismemo.table", kind="later", head="The GPU holds the state", act=("probe.engine", "Switch to the recursion"), why="Only the recursion keeps a memo.",
                  said=("Only the recursion keeps a memo.", "{who} {} the state", '("The GPU", false)'))
BY_EVENTS = dict(visual="viseng.strips", kind="never", head="No strips", act=("vis.find", "Show Events", None), about=TURMITE,
                 why=TURMITE + " has no gate network, so its cells are stepped one at a time.", said=(" has no gate network, so its cells are stepped one at a time.",))
NO_GPU = dict(visual="viseng.lanes", kind="absent", head="No GPU engines here", act=None, why="Only a software adapter: Microsoft Basic Render Driver.", said=("No GPU engines here",))
NOT_SELECTED = dict(visual="viseng.selection", kind="later", head="Nothing selected", act=("view.cursor", "Cell cursor", None), why="Point at live cells to see their tile.",
                    said=("Point at live cells to see their tile.",))
NO_FILE = dict(visual="viseng.events", kind="absent", head="Pattern file missing", act=("vis.paper", "Show it live"), about="Turmites/Highway2074575.rle", file=True,
               why="Turmites/Highway2074575.rle is not in the library.", said=(" is not in the library.",))
MADE_NOW = dict(visual="vismemo.node", kind="coming", head="Computing: 37 %", act=None, why="The paper's own universe is run again for Fig. 1 (3).",
                said=("Computing: {} %", "The paper's own universe is run again for {figure}."))
# the instruments of the visuals that are empty for the same reasons
HOLDS = dict(MEMO_RESTS)
REST = (dict(NO_NETWORK, visual="visrule.rows"), dict(NO_NETWORK, visual="visrule.gate"), dict(NO_NETWORK, visual="visrule.share"),
        dict(NO_NETWORK, visual="visrule.transitions", head="No transition table", why=TURMITE + " is given as a decision tree.", said=(" is given as a decision tree.", "No transition table")),
        dict(HOLDS, visual="vismemo.learning"), dict(HOLDS, visual="vismemo.waves"), dict(HOLDS, visual="vismemo.floor"),
        dict(visual="viseng.film", kind="later", head="No pictures yet", act=("run.play", "Play"), why="One is kept at every power of two, from generation 1,024 on.",
             said=("One is kept at every power of two, from generation {} on.", "No pictures yet")),
        dict(visual="viseng.race", kind="later", head="No race yet", act=("probe.race", "Race now"), why="The engines race in strides of 64 generations or more.", said=("The engines race in strides of 64 generations or more.",)),
        dict(visual="viseng.lengths", kind="later", head="Not timed yet", act=("vis.time", "Time them"), why="Every engine, and the race, can be timed on a copy of this universe.",
             said=("Every engine, and the race, can be timed on a copy of this universe.",)))


NODATA = (NO_NETWORK, MEMO_RESTS, BY_EVENTS, NO_GPU, NOT_SELECTED, NO_FILE, MADE_NOW)
NO_TILES = dict(BY_EVENTS, visual="viseng.work", head="No tiles")
# in what rows a page shows them: every one; for a picture, the network's steps and the other cases; and the figure of the specification
NODATA_VIEWS = {
    "steps": [["visrule.word.1", "least", "visrule.word.2"], ["longest"], ["visrule.word.3"], ["visrule.word.4"]],
    "cases": [["tiles", "strips", "viseng.work.2"], ["vismemo.table.3", "viseng.strips.3"], ["viseng.lanes.3", "viseng.selection.3"], ["viseng.events.3", "vismemo.node.3"],
              ["vismemo.table.2", "viseng.strips.2", "viseng.lanes.2"], ["viseng.selection.2", "viseng.events.2", "vismemo.node.2"],
              ["vismemo.table.1", "viseng.strips.1", "viseng.lanes.1"], ["viseng.selection.1", "viseng.events.1", "vismemo.node.1"]],
    "embed": [["main"], ["vismemo.table.2", "viseng.lanes.2", "vismemo.node.2"], [["visrule.word.1", "least"], "visrule.word.2"], ["visrule.word.4"]],
}
NODATA_VIEWS["rest"] = [[c["visual"] + ".rest" for c in REST[i:i + 2]] for i in range(0, len(REST), 2)]
NODATA_VIEWS["all"] = [["main"]] + NODATA_VIEWS["steps"] + NODATA_VIEWS["cases"] + NODATA_VIEWS["rest"]
# the callouts of the figure: a number and the part of the drawing it is of; NODATA_KEY says what each is
NODATA_MARKS = {"main": [[1, "instrument"], [2, "contact"], [3, "words"], [4, "control"]], "vismemo.table.2": [[5, "contact"]], "viseng.lanes.2": [[6, "contact"]],
                "vismemo.node.2": [[7, "contact"]], "visrule.word.1": [[8, "corner"]], "least": [[9, "corner"]]}


def nodata_cases():
    """Every case the page has, as (key, the case, its step, its size, the words over it): the network at the main window's size and at
    its steps; each of the others at its steps; the smallest panel, and a rule with the longest name of the library's."""
    names, size = {v[0]: v[1] for v in VIS}, {v[0]: dict(zip((1, 2, 3), v[4])) for v in VIS}
    of = {"visrule.word": "under a rule without a network", "vismemo.table": "while the GPU holds the state", "viseng.strips": "under a rule the events step", "viseng.work": "under a rule the events step",
          "viseng.lanes": "on a machine without a GPU", "viseng.selection": "with nothing selected", "viseng.events": "as printed, its pattern's file missing",
          "vismemo.node": "as printed, being made"}
    kind = {"never": "Not with this rule", "later": "Not right now", "absent": "Not available", "coming": "In progress"}
    # the three the main window has open that are of a rule's network or of tiles, at their sizes there (ui/tools/mock_main.py), under a turmite
    out = [("main", dict(NO_NETWORK, name="Circuit", icon="circuit-board"), "main", (1204, 300), kind["never"], f"{names['visrule.word']} {of['visrule.word']}, at the main window's size"),
           ("tiles", dict(NO_TILES, icon="chart-scatter"), 2, (288, 334), kind["never"], "Tiles, at the main window's size"),
           ("strips", dict(BY_EVENTS, icon="rows-3"), 2, (352, 300), kind["never"], "Strips, at the main window's size"),
           ("viseng.work.2", NO_TILES, 2, size["viseng.work"][2], kind["never"], f"{names['viseng.work']} {of['viseng.work']}")]
    for c in NODATA:
        v = c["visual"]
        for n in (3, 2, 1):
            step = v == "visrule.word"
            out.append((f"{v}.{n}", c, n, size[v][n], f"Step {n}" if step else kind[c["kind"]], "" if step else f"{names[v]} {of[v]}"))
    out += [(c["visual"] + ".rest", c, 3, (760, 460), kind[c["kind"]], names[c["visual"]]) for c in REST]
    out.append(("visrule.word.4", NO_NETWORK, 4, (2560, 1372), "Step 4", "maximized"))
    out.append(("least", NO_NETWORK, 1, (200, 60), "Smaller still", ""))
    out.append(("longest", dict(NO_NETWORK, about=LONGEST, why=NO_NETWORK["why"].replace(TURMITE, LONGEST)), 2, size["visrule.word"][2], "Step 2", f"the longest name of a rule in the library, {len(LONGEST)} characters"))
    return out


def nodata_page(keys, drawn, buttons, symbols):
    """ui/mock/vis/nodata.html: the cases, each held to what it is drawn from."""
    import pictos
    said = open(os.path.join(ROOT, "ui", "src", "nodata.rs"), encoding="utf-8").read()
    rules = [os.path.splitext(f)[0] for f in os.listdir(os.path.join(ROOT, "research", "golly", "Rules")) if f.endswith(".rule")]
    assert TURMITE in rules and LONGEST == max(rules, key=len), "the rules named are the library's, and the longest name is"
    assert js(os.path.join(DUMP, "events"), "events.json")["rule"] == TURMITE, "the word is of the run Events plays"
    assert all(len(c["head"]) <= 30 for c in NODATA), "the few words have their room in the smallest panel, 288 x 104, with the line and the control"
    cases = []
    for key, c, step, (w, h_), title, note in nodata_cases():
        for words in c["said"] + ((c["act"][1],) if c["act"] else ()):
            assert words in said, f"{c['visual']}: the program does not say this any more (src/nodata.rs): {words}"
        fam, drawing = drawn[c["visual"]]
        act = c["act"] and dict(id=c["act"][0], label=c["act"][1], name=keys[c["act"][0]]["label"], icon=keys[c["act"][0]]["icon"], key=keys[c["act"][0]].get("key") if len(c["act"]) == 2 else None)
        cases.append(dict(key=key, visual=c["visual"], name=c.get("name", dict((v[0], v[1]) for v in VIS)[c["visual"]]), family=fam, mask=pictos.mask(drawing), step=step, w=w, h=h_,
                          kind=c["kind"], head=c["head"], why=c["why"], about=c.get("about"), file=c.get("file", False), act=act, icon=c.get("icon"), title=title, note=(note + ", " if note else "") + f"{w:,} × {h_:,}"))
    want = sorted({c["act"]["icon"] for c in cases if c["act"]} | {c["icon"] for c in cases if c["icon"]} | {b[0] for b in buttons})
    sym = [l for l in symbols.split("\n") if re.match(r'<symbol id="i-(%s)"' % "|".join(want), l)]
    assert len(sym) == len(want), "every icon has its drawing"
    conf = dict(cases=cases, buttons=buttons, views=NODATA_VIEWS, marks=NODATA_MARKS)
    return NODATA_PAGE.format(symbols="".join(sym), conf=json.dumps(conf, separators=(",", ":"), ensure_ascii=False))


NODATA_PAGE = """<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<title>No data · a GHL visual that has nothing to show</title>
<meta name="viewport" content="width=device-width,initial-scale=1">
<link rel="stylesheet" href="../../kit/kit.css">
<link rel="stylesheet" href="vis.css">
</head>
<body class="app k-ground">
<!-- Written by ui/tools/mock_vis.py: do not edit. The part every visual shows when its data are not there, in its cases. -->
<svg width="0" height="0" style="position:absolute" aria-hidden="true">{symbols}</svg>
<div class="v-page"></div>
<script src="vis.js"></script>
<script src="nodata.js"></script>
<script src="data/e.js"></script>
<script>V.startNodata({conf});</script>
</body></html>
"""


def pages():
    import shutil

    import icons
    import kit
    import pictos
    reg = pictos.registry()
    items = {i["id"]: i for i in reg["items"]}
    keys = {k["action"]: k for k in reg["keys"]}
    drawn = {v[0]: (v[1], v[2]) for v in pictos.VISUALS}
    buttons = [(keys[a]["icon"], keys[a]["label"]) for a in kit.PANEL_BUTTONS]
    pad = (keys["panel.lock"]["icon"], "lock-open")        # the padlock shut, and open
    sym = [l for l in icons.symbols().split("\n") if re.match(r'<symbol id="i-(%s)"' % "|".join([b[0] for b in buttons] + list(pad)), l)]
    assert len(sym) == len(buttons) + 2
    live = [v[0] for v in VIS]
    every = [i for i in items if i.split(".")[0] in ("visrule", "vismemo", "viseng", "visres") and i in drawn]
    merged = {"visrule.network": "visrule.word"}          # the network is drawn by the visual that lights it
    assert sorted(live + list(STATIC) + list(merged)) == sorted(every), sorted(set(live + list(STATIC) + list(merged)) ^ set(every))
    for f in ("vis.css", "vis.js", "env.js", "rule.js", "memo.js", "eng.js", "nodata.js"):
        shutil.copyfile(os.path.join(HERE, "vis", f), os.path.join(OUT, f))
    for item, name, file, packs, sizes in VIS:
        fam, drawing = drawn[item]
        conf = dict(id=item, name=name, family=fam, mask=pictos.mask(drawing), buttons=buttons, sizes=sizes, title=items[item]["title"],
                    where=where_page(item))
        if locks(item):
            # open in every drawing but Selection's, which is locked on its rectangle
            shut = item == "viseng.selection"
            conf["lock"] = dict(shut=shut, label=keys["panel.lock"]["label"], place=f"{SEL[2]} × {SEL[3]} at {SEL[0]}, {SEL[1]}" if shut else "")
        html = PAGE.format(name=name, item=item, title=items[item]["title"], symbols="".join(sym), file=file,
                           packs="\n".join(f'<script src="data/{p}.js"></script>' for p in packs),
                           conf=json.dumps(conf, separators=(",", ":"), ensure_ascii=False))
        open(os.path.join(OUT, item + ".html"), "w", encoding="utf-8", newline="\n").write(html)
    html = nodata_page(keys, drawn, buttons, icons.symbols())
    open(os.path.join(OUT, "nodata.html"), "w", encoding="utf-8", newline="\n").write(html)
    # a page of them all, for looking through
    rows = "".join(f'<a class="k-row k-act" href="{v[0]}.html" style="text-decoration:none"><span></span><span>{v[1]}</span><i class="k-file">{v[0]}</i></a>' for v in VIS)
    rows += '<a class="k-row k-act" href="nodata.html" style="text-decoration:none"><span></span><span>A visual with nothing to show</span><i class="k-file">nodata</i></a>'
    open(os.path.join(OUT, "index.html"), "w", encoding="utf-8", newline="\n").write(
        '<!doctype html><html lang="en"><head><meta charset="utf-8"><title>GHL visuals</title><link rel="stylesheet" href="../../kit/kit.css"></head>'
        f'<body class="app k-ground" style="margin:0;padding:24px"><div class="k-head" style="margin-bottom:16px">The visuals, each at its four steps of detail</div>'
        f'<div class="k-rows" style="max-width:520px">{rows}</div></body></html>\n')
    return len(VIS)


# ---- the figures of the specification ------------------------------------------------------------------------------------------------
SPEC = os.path.join(ROOT, "ui", "spec.html")
SECTIONS = (("rule", "s-visrule", "The rule's visuals, drawn"), ("memo", "s-vismemo", "The memo's visuals, drawn"), ("eng", "s-viseng", "The engines' visuals, drawn"))
# under each figure: what plays in it, and where the drawing is ahead of what the library answers today
SHOWN = {
    "visrule.word": "The rule's network in full, lit by how many of the 32 cells under the cursor give a one at each gate and on each wire, a generation a frame. "
                    "This is <code>visrule.network</code> too: the network is drawn by the visual that lights it.",
    "visrule.rows": "The same evaluation as a row a signal: the inputs, then every gate in the order the network runs them, then the outputs. A square is one of the word's 32 cells.",
    "visrule.cells": "The word and the rows beside it, now and one generation on, with the cells that change framed. A state is drawn with the icons of "
                     "<code>Hutton32b.rule</code>: Hutton32 has the same states and colours and no icons of its own.",
    "visrule.planes": "The same 32 cells as the engine holds them, five words of 32 bits; from step 3 with the words of the rows above and below, which the network reads too.",
    "visrule.gate": "One gate, and the cells in view for which it gives a one: where they lie, how many there are, and of which states. It is the gate picked in Network, "
                    "Gate rows or Wire share, whose cells are then marked over the viewport too (<a href=\"#vis-read\">picking in a visual</a>); with none picked, the gate that is one "
                    "for the most cells of those deep in the network.",
    "visrule.share": "The network again, each wire lit by the share of the cells in view for which it carries a one in this generation.",
    "visrule.paths": "The paths a kernel that branches on the cell's own state would take for the word, as the tree such a kernel is: its branch at the root, "
                     "a line to each of the rule's 32 states, a line from every cell to the state it is in. Places are fixed; only the lines change. "
                     "The page works them out from the cells; in the product they are the library's answer (<code>eng-rule-forms</code>).",
    "visrule.table": "What a LUT (lookup table) of 32&nbsp;MiB would load for the word, a line from each cell to its entry, over the entries the cells in view address. "
                     "Worked out by the page from the cells, as above (<code>eng-rule-forms</code>).",
    "visrule.transitions": "The rule's table as its file writes it, a row a transition, and in it the row that the cell under the cursor takes. A mark is a state the cell "
                           "there may have, in that state's colour. Where the table's symmetries hold the neighbourhood turned, the row taken says so, and its marks name the neighbour "
                           "each stands for. A bar a row counts the cells in view that take it; what no row holds keeps its state.",
    "vismemo.tree": "The universe as tiles of 16&nbsp;×&nbsp;16 cells coloured by ID, a step of 8 generations a frame: equal content is one colour, and an ID that changed in the step is framed.",
    "vismemo.computed": "What the last step did with each part of the live area: computed at the floor, found in the memo, or never asked for because a larger window was found.",
    "vismemo.node": "One node of 32&nbsp;×&nbsp;32 cells followed step by step: its four quarters' IDs, the node they give, and whether the step found its entry or made it.",
    "vismemo.table": "The floor's memo table, a pixel a slot, coloured by how far a node lies from its home slot, with the slots entered in this step lit.",
    "vismemo.learning": "The share of the windows asked for that the memo did not hold, level by level along the run: it falls as the run meets what it has seen before.",
    "vismemo.waves": "One step from the root down, a row a wave: the windows asked for, and those of them that had to be made from their parts or computed at the floor.",
    "vismemo.floor": "The windows the last step computed at the floor, each drawn as it was read.",
    "viseng.strips": "The strips plain cells stepped in each generation of the run, on logarithmic axes, with this generation's count lit.",
    "viseng.selection": "The rectangle selected, whole, as a miniature: its cells, the edges of the tiles it lies on, at each tile's left edge the "
                        "strips the last generation stepped and those that changed, and its place in the universe. The rectangle of the drawing is "
                        f"{SEL[2]} × {SEL[3]} cells of the pattern's lower right, on no grid of the engine's: it cuts nine tiles.",
    "viseng.work": "Every tile plain cells hold as a point, by its live cells and the strips it stepped in the last generation, tied to the tiles stepped or asleep.",
    "viseng.events": "A turmite, <code>Highway2074575.rle</code>, on the events engine: the cells evaluated in the generation are ringed, eight of them, while the grid the engine keeps grows.",
    "viseng.epoch": "The GPU's grid over one epoch of 32 dispatches: each tile shaded by the dispatches that stepped it, the tiles of this dispatch framed. "
                    "The foot gives the dispatch's size and the session's rate; what a fetch of this map costs waits for <code>eng-gpu-epoch-map</code>.",
    "viseng.cone": "The rectangle of tiles each dispatch must cover, growing from the live cells' box by 16 cells a side with every dispatch of 16 generations. "
                   "The same record and the same foot as the epoch's.",
    "viseng.lanes": "One workgroup's window of 128&nbsp;×&nbsp;80 cells through the 16 generations of a dispatch, lane by lane: ran, skipped, or outside the band that still matters. "
                    "Computed for the visual on the host, as the section's rules say it will be.",
    "viseng.machine": "The paper's block diagram of this machine (Fig.&nbsp;1, <i>Where the cells travel</i>) with every part lit by what it is doing, while a session of "
                      "<code>squares.rle</code> rests for 5&nbsp;s, plays at full speed for a minute and rests again. <b>Measured:</b> each core's busy time, the memory in use "
                      "and this program's own, by the system's counters; the card's load, its memory controller's, its memory in use, its power, temperature and clocks, and the "
                      "bytes over its link each way, by its driver's. <b>Computed, and marked so:</b> the bytes the tile kernel moves over the card's memory bus (dispatches a "
                      "second × tiles awake × the 8,320 bytes a tile's workgroup loads and stores), and the frames' part of the link. <b>Counted by nothing:</b> the bytes over "
                      "the host's memory bus, and the drawing says so. A pipe's outline is the rate measured on the link at start-up, its lit core the bytes a second now, both on "
                      "one logarithmic scale. Every SM is lit alike, because the driver counts one load for the whole chip. In the product the counters are the interface's to "
                      "read (<code>sys-counters</code>) and the bytes are the engines' to count (<code>eng-traffic</code>).",
    "viseng.holder": "Who held the state over the last minute, with the rate under it. It plays a recorded session of 90&nbsp;s from its twentieth second.",
    "viseng.race": "Each race of that session as a row, newest first. The bars of the contenders are each engine timed alone on the same run length: "
                   "a race's own times wait for <code>eng-race-record</code>, and the visual says so in place.",
    "viseng.film": "The universe kept at each power of two of the run, each raster appearing at the time the session reached that generation.",
    "viseng.lengths": "The time of each engine alone and of the race, by run length. The marks appear as they are measured, in real time: the whole measurement takes a minute and a half, on a copy of the universe.",
}
# ---- where a visual is drawn, the part of the universe its data are of, and what changes that part ----------------------------------
# Two kinds. A panel has axes of its own and is placed on the board. An overlay has the universe's axes: it is drawn over the
# cells in the viewport, and its drawing stands in a frame here only because a page has no viewport to lie on.
# A visual: its kind, the parts it is about (PARTS), its data in words, what a person does to change them; and of an overlay,
# where it lies. Written in the specification's markup; a page takes the same words in the kit's.
CUR = "Move the cursor: the pointer over live cells, or the cell cursor (<kbd>C</kbd>, then the arrows, or a click on the cells)"
# a panel that follows the cursor or the selection has a padlock (vis.lock): what it holds, said after what changes its part
KEEP = "Its padlock (<kbd>P</kbd> <kbd>K</kbd>) holds it on the cells it shows, whatever the cursor does then."
KEEPS = {
    "visrule.table": "Its padlock (<kbd>P</kbd> <kbd>K</kbd>) holds the lines on their word; the entries go on with the view.",
    "visrule.transitions": "Its padlock (<kbd>P</kbd> <kbd>K</kbd>) holds the row taken to its cell; the counts go on with the view.",
    "viseng.selection": "Its padlock (<kbd>P</kbd> <kbd>K</kbd>) holds it on its rectangle while another is selected, or none: in the drawing it is shut.",
}
LOCKS = ("word", "cell", "tile", "selection")       # the parts a padlock holds
# what a visual lights on a display in HDR (the section's Light): the line Lit over its drawing
LIT = {
    "visrule.word": "The light is spent on the wires that move: a wire whose shade changed in the last three generations glows white at 1000&nbsp;nits, its gate at the peak in its own colour, and every other wire is drawn at under half its shade's strength, unlit; each cell that changes glows at the peak. The rows of bits are not lit.",
    "visrule.rows": "The ones of the outputs are lit; a square that turns on flashes at the peak and falls back, as a cell does; a spark sits on each bit of the next state the network sets and, at the smallest, on the bar of each cell that changes.",
    "visrule.cells": "A cell that changes glows at the peak in the colour it takes, and falls back; with rows around the word, the word itself is lit.",
    "visrule.planes": "The word's bits that are one are lit, and so are those that come in from the words beside it; a bit that turns on flashes at the peak and falls back.",
    "visrule.gate": "The word under the cursor glows at the peak; a cell that changes, or where the gate turns on or off, flashes and falls back. At the smallest, a reading alone, nothing is lit.",
    "visrule.share": "The light is spent on the wires that move: a wire whose shade changed at the last count glows white at 1000&nbsp;nits until the next, its gate at the peak in its own colour, and every other wire is drawn at under half its shade's strength, unlit. The bars are not lit; at the smallest, the top band's bar stands at the peak.",
    "visrule.paths": "The paths taken are lit, lines and joints, and a path not taken in the last generation glows at the peak; a cell that changes flashes, with a spark on its leaf as it took another path; in the history the newest column is at the peak.",
    "visrule.table": "The word's loads are fibres, hairlines in the colour of each cell's state, lit in it, and the entries they load are sparks; in the map of one megabyte the entries loaded in this generation glow at the peak; a cell of the word that changes flashes; at the smallest, the newest bar of the cache lines is a spark.",
    "visrule.transitions": "The row taken is lit, its marks in their states' colours, and flashes at the peak in the generation the cell came to it.",
    "viseng.strips": "The lines of strips stepped, of tiles stepped and of every strip held are lit, and the line of strips that changed glows at the peak; a spark sits in the ring of each newest sample and on the newest bar.",
    "viseng.selection": "The cells that change glow; the strips stepped are lit and those that changed glow at the peak; the frames of the selection and of the cursor's word are lit, each with a spark, and so are the bar of states and the lines of the largest step, each line ending in a spark.",
    "viseng.work": "The points of the tiles stepped are lit and their root glows at the peak; their fibres are hairlines, a kind stroked at once, unlit; the tile under the cursor is ringed in light with a spark at its point; the newest bar is a spark.",
    "viseng.events": "The cells that change glow; the frames of the cells evaluated glow at the peak, with a spark on the turmite's head; the two series are lit, a spark in the ring of each newest sample.",
    "viseng.epoch": "The cells that changed in the dispatch flash; the frames of the tiles it stepped are lit and those that changed glow at the peak; its rectangle is lit with a spark at each corner; the newest bar is a spark.",
    "viseng.cone": "The cells that changed flash; the dispatch's rectangle is lit with a spark at each corner; in the largest step its band of columns is lit, a spark at each end of its newest row; the newest bar is a spark.",
    "viseng.lanes": "The cells that change glow; the lanes that ran and the tile's frame are lit; two sparks beside the window mark the edges of the band, and the newest bar is a spark.",
    "viseng.machine": "The loads, the cores of the pipes, the memory this program and the engine use and the chip's SMs are lit; the packets on the link are sparks, and the packets on the card, the SM at work and the holder's mark glow at the peak; a spark tips each core's gauge and ends each line of the largest step.",
    "viseng.holder": "The rate line is lit, a spark in the ring of its newest sample, and the band's part for the engine that holds the state now glows at the peak; at the smallest, the holder's swatch does.",
    "viseng.race": "The ticks where the state changed hands and the line of now are lit, and a spark tops the newest race's tick.",
    "viseng.film": "A picture flashes as it is kept, and the newest carries a spark in its corner.",
    "viseng.lengths": "The lines and marks of the timings are lit; the ring of the timing being taken is lit with a spark in it, or, with none being taken, the spark sits on the newest mark; the bar of time spent is lit, a spark at its end.",
    "vismemo.tree": "Nothing: the IDs are a map, and the frames of the tiles whose ID changed, white at paper white, are enough to find them.",
    "vismemo.computed": "In the drawing the end of the share bar is a spark, and what the step computed at the floor glows at the peak. Over the cells in the program nothing is lit: the cells under it have the light, and the warm frames of the windows computed are enough to find them.",
    "vismemo.node": "The bar of this step glows at the peak, a spark in its middle; the lines between the four quarters are lit; the cells that changed glow in their own colour.",
    "vismemo.table": "The end of the share bar is a spark a pixel wide; the slot of each entry made in this step is a spark, a pixel at the peak in the middle of its white mark.",
    "vismemo.learning": "The line of each level is lit and a spark rides its newest point; the newest bar of the history is a spark.",
    "vismemo.waves": "The bars of what was not found are lit; a spark rides the tip of the last wave's bar, where the step ended; the newest bar of the windows asked for, step by step, is a spark.",
    "vismemo.floor": "The first window, the one shown large, has its live cells at the peak and a spark in its middle; the live cells each window gave are lit; the newest bar of the windows computed, step by step, is a spark.",
}
PAN = "Pan and zoom the viewport: a drag and the wheel, or the arrows, <kbd>=</kbd> and <kbd>-</kbd>"
RUN = "Nothing to point at: it follows the run"
WORD = "The word under the cursor: the 32 cells of one row that the engine holds as one word, the cursor's cell among them"
TRACED = ("Nothing to point at: it follows the run. A step is recorded as the recursion takes it, one a few times a second; while the universe stands, the step it would "
          "take from there is, and is said to be to come.")
LEVEL = "The level, one setting for all the memo's visuals: <kbd>F</kbd> <kbd>=</kbd> and <kbd>F</kbd> <kbd>-</kbd>, or a click on a level's row or its lane (<code>vismemo.level</code>)"
FRAME = " The frame of the drawing stands for the viewport."
ON_GPU = "over the cells in the viewport, on the grid that <code>overlay.gpu</code> (<kbd>O</kbd> <kbd>G</kbd>) draws." + FRAME
PLACE = {
    "visrule.word": ("panel", ("word",), WORD + ", in this generation.", CUR + ".", None),
    "visrule.rows": ("panel", ("word",), WORD + ", in this generation: the word the network is lit by.", CUR + ".", None),
    "visrule.cells": ("panel", ("word",), "The word under the cursor with the row of cells above it and the row below, 32&nbsp;×&nbsp;3 cells, now and one generation on.",
                      CUR + ".", None),
    "visrule.planes": ("panel", ("word",), "The word under the cursor as the engine holds it, five words of 32 bits; from step 3 with the words of the rows above and below.",
                       CUR + ".", None),
    "visrule.gate": ("panel", ("view",), "The cells in view, in this generation, counted together, and in its picture each where it lies.",
                     PAN + ". Another gate: a click on it, or <kbd>Enter</kbd>, in Network, Gate rows or Wire share.",
                     "The cells of a gate picked are marked over the viewport as well, with this panel closed too."),
    "visrule.share": ("panel", ("view",), "The cells in view, counted together, in this generation: a share says how many of them, not which.", PAN + ".", None),
    "visrule.paths": ("panel", ("word",), WORD + ", in this generation; under it, the count of its paths in the generations before.", CUR + ".", None),
    "visrule.table": ("panel", ("word", "view"), "Two parts. The lines are the loads of the word under the cursor; the entries lit under them are those the cells in view address.",
                      "Move the cursor for the lines (the pointer, or <kbd>C</kbd> and the arrows); pan and zoom the viewport for the entries.", None),
    "visrule.transitions": ("panel", ("cell", "view"), "Two parts. The row marked is the one the cell under the cursor takes in this generation, with those of the other cells of its word; "
                            "the bars count the cells in view by the row they take.",
                            "Move the cursor for the row (the pointer, or <kbd>C</kbd> and the arrows); pan and zoom the viewport for the counts.", None),
    "vismemo.tree": ("overlay", ("view",), "The tiles of the level chosen that lie in view, 16&nbsp;×&nbsp;16 cells each in the drawing, at the generation the last step reached.",
                     PAN + ". " + LEVEL + " makes the tiles larger or smaller.",
                     "over the cells in the viewport. It is the picture of <code>overlay.nodes</code> (<kbd>O</kbd> <kbd>N</kbd>)." + FRAME),
    "vismemo.computed": ("overlay", ("view",), "The live area in view, window by window, as the last step of the recursion left it.",
                         PAN + ". Every step of the run draws it anew.",
                         "over the cells in the viewport. It is the picture of <code>overlay.outcomes</code> (<kbd>O</kbd> <kbd>H</kbd>)." + FRAME),
    "vismemo.node": ("panel", ("node",), "One node of the quadtree, step after step: the window of the level chosen that the last step asked for over the cell looked at, 32&nbsp;×&nbsp;32 cells in the drawing, with the tiles around it. "
                     "Where a larger window over it was found, the step asked for none of that side: the tile there is drawn, and which window it was is said.",
                     "Put the cell cursor on another cell: a click, or <kbd>C</kbd> and the arrows. The pointer alone does not move it. Or pick a node by its ID: a slot of Memo table, a window of Floor, "
                     "a quarter or the result here; <kbd>Esc</kbd> lets it go. The level sets its size.", None),
    "vismemo.table": ("panel", ("level",), "No part of the cells: the memo table of one level, in the drawing that of the windows of 16 cells, whatever part of the universe its nodes came from.",
                      LEVEL + ". The cursor and the viewport do not move it.", None),
    "vismemo.learning": ("panel", ("all",), "The whole universe over the whole run, a line a level of the quadtree.", RUN + ".", None),
    "vismemo.waves": ("panel", ("all",), "The whole universe from the root down, in one step: the last one.", TRACED, None),
    "vismemo.floor": ("panel", ("all",), "The whole universe: every window the last step computed at the floor, wherever it lay. Where each lay is what Computed marks.", TRACED, None),
    "viseng.strips": ("panel", ("all",), "The whole universe: all the tiles plain cells hold, counted together, along the run.", RUN + ".", None),
    "viseng.selection": ("panel", ("selection",), f"The rectangle selected, in this generation: any part of the universe, of any size. In the drawing, {SEL[2]}&nbsp;×&nbsp;{SEL[3]} "
                         f"cells from x {SEL[0]}, y {SEL[1]}. With nothing selected, the tile under the cursor.",
                         "Select another rectangle: <kbd>S</kbd>, then a drag from corner to corner. With nothing selected, move the cursor.", None),
    "viseng.work": ("panel", ("all",), "The whole universe: every tile plain cells hold, a point each, in this generation. The tile under the cursor is only marked among them.",
                    "Nothing to point at for the points; moving the cursor moves the mark.", None),
    "viseng.events": ("panel", ("all",), "The whole universe: the cells the events evaluated in this generation and the grid the engine keeps, along the run. "
                      "Its small picture of the cells is the viewport's own, where <code>overlay.events</code> (<kbd>O</kbd> <kbd>E</kbd>) marks the cells the next generation evaluates.",
                      RUN + ".", None),
    "viseng.epoch": ("overlay", ("view",), "The GPU's grid in view, a square a tile of 64&nbsp;×&nbsp;48 cells, over the last epoch of 32 dispatches.", PAN + ".", ON_GPU),
    "viseng.cone": ("overlay", ("view",), "The GPU's grid in view: the rectangle of tiles each dispatch of the last epoch had to cover, around the box the live cells had at the epoch's start.",
                    PAN + ".", ON_GPU),
    "viseng.lanes": ("panel", ("tile",), "The GPU tile under the cursor: its workgroup's window of 128&nbsp;×&nbsp;80 cells, through the 16 generations of one dispatch.",
                     CUR + ". It is computed on asking, for that tile.", None),
    "viseng.machine": ("panel", ("machine",), "No part of the cells: the machine they travel through, its processor, its memories, the card and the links between them, "
                       "at this moment and, maximized, over the last minute.",
                       "Nothing to point at: it follows the session. The speed asked for, and the engine that holds the state, change what the machine does.", None),
    "viseng.holder": ("panel", ("all",), "The whole universe: who held its state, and at what rate, over the last minute.", "Nothing to point at: it follows the session.", None),
    "viseng.race": ("panel", ("all",), "The whole universe: each race of the session, every engine running the same generations of it.",
                    "Nothing to point at. <kbd>X</kbd> holds a race now.", None),
    "viseng.film": ("panel", ("all",), "The whole universe, fitted into one raster at each power of two of the run.",
                    "Nothing to point at: a raster is added as the run passes each power of two, and <i>Back to the start</i> (<kbd>Home</kbd>) begins the strip afresh.", None),
    "viseng.lengths": ("panel", ("copy",), "A copy of the whole universe, as it was when the timing began; the universe on screen runs on beside it.",
                       "Nothing to point at. The timing is started by a person and can be stopped; started again, it times the universe as it then is.", None),
}
# the parts of the universe a visual can be about: what each is, and what a person does to change it
PARTS = (
    ("word", "The word under the cursor", "The 32 cells of one row that the engine holds as one word, the cursor's cell among them. With no cell cursor placed: "
     "the word under the pointer, where something lives in it; else the one followed last, for as long as its cells change; and once it has stood still for a "
     "second of the run, or has left the view, the busiest in view: of the cells in view read twice, a generation or more apart, the word whose cells changed "
     "most (while the universe stands, the word with the most live cells)",
     "Moving the cursor. The pointer over live cells is one: over empty cells, or gone to a panel, it leaves the visuals on what it was on last. The cell cursor "
     "(<kbd>C</kbd>, then the arrows, or a click on the cells) replaces it and stays on any cell, an empty one too, until <kbd>Esc</kbd>; "
     "<i>Go to a cell…</i> puts it on a cell named by its coordinates. A panel's padlock holds it on the word it shows (<span data-badge=\"vis.lock\"></span>)"),
    ("cell", "The cell under the cursor", "The cursor's cell, with the cells its rule reads round it. With no cell cursor placed, the cell under the pointer; "
     "while the pointer is elsewhere the one it was on last, or of a word followed, as above, the first of its cells that changes",
     "Moving the cursor, as above; the padlock holds a panel on its cell"),
    ("tile", "The tile under the cursor", "The tile the cursor's cell lies in: 64&nbsp;×&nbsp;64 cells of plain cells' grid, 64&nbsp;×&nbsp;48 of the GPU's. "
     "With no cell cursor placed, the tile under the pointer, where something lives in it, and that one still when the pointer has gone on; until there is one, "
     "and once a whole epoch of the run has not stepped it, the tile the last epoch stepped most",
     "Moving the cursor, as above; the padlock holds a panel on its tile"),
    ("selection", "The selection", "The rectangle selected, of any size and anywhere in the universe; with nothing selected, the tile of 64&nbsp;×&nbsp;64 cells "
     "under the cursor, and with no cell cursor placed, a tile followed as a word is",
     "Selecting another rectangle: <kbd>S</kbd>, then a drag from corner to corner. The padlock holds a panel on its rectangle while another is selected"),
    ("view", "The cells in view", "Every cell the viewport shows: counted together by a panel, each marked where it lies by an overlay",
     "Panning and zooming: a drag and the wheel, or the arrows (the cell cursor off), <kbd>=</kbd> and <kbd>-</kbd>; <kbd>0</kbd> fits the whole pattern"),
    ("node", "The node over a cell", "One node of the quadtree, at the level chosen: the window the last step asked for over the cell cursor's cell; with none placed, over a cell of a word that "
     "moves, kept until another is named; or a node picked by its ID, wherever it lies",
     "Putting the cell cursor elsewhere, or picking a node in another of the memo's visuals; the pointer alone does not. The level sets its size"),
    ("level", "A level's table", "No part of the cells: the memo table of the level chosen",
     "Changing the level, one setting for all the memo's visuals (<span data-badge=\"vismemo.level\"></span>)"),
    ("all", "The whole universe", "Everything the engine holds, counted or drawn together",
     "Nothing in the viewport: it follows the run, and a step, a race or a return to the start changes what it shows"),
    ("copy", "A copy of the universe", "The cells as they were when a measurement began", "Starting the measurement again"),
    ("machine", "The machine", "No part of the cells: the processor, the memories, the card and the links the cells travel over",
     "Nothing in the viewport: it follows the session, and the speed and the engine that holds the state change its load"),
)
GLYPH = {
    "panel": '<svg viewBox="0 0 12 12" aria-hidden="true"><rect x="1.5" y="2.5" width="9" height="7" rx="1" fill="none" stroke="currentColor"/>'
             '<path d="M1.5 5.5h9" stroke="currentColor"/></svg>',
    "overlay": '<svg viewBox="0 0 12 12" aria-hidden="true"><rect x="1.5" y="1.5" width="9" height="9" fill="none" stroke="currentColor" stroke-dasharray="1.5 1.5"/>'
               '<rect x="4" y="4" width="4" height="4" fill="currentColor"/></svg>',
}


def locks(item):
    """Whether the visual has a padlock: a panel about the word, the cell or the tile under the cursor, or about the selection."""
    return PLACE[item][0] == "panel" and any(p in LOCKS for p in PLACE[item][1])


def where(item):
    """The three lines over a drawing, as (label, words) in the specification's markup."""
    kind, parts, of, change, over = PLACE[item]
    assert (kind == "panel" or over) and all(p in [x[0] for x in PARTS] for p in parts), item
    if locks(item):
        change += " " + KEEPS.get(item, KEEP)
    mark = f'<b class="vis-kind" data-kind="{kind}">{GLYPH[kind]}{kind.capitalize()}</b>'
    return (("Drawn as", mark + (": opened by name and placed on the board." + (" " + over if over else "") if kind == "panel" else ": " + over)),
            ("Its data are of", of), ("Changed by", change), ("Lit", LIT[item]))


def where_page(item):
    """The same lines for a page of ui/mock/vis, a key and a name in the kit's pieces."""
    out = "".join(f'<span class="k-tag">{a}</span><div>{b}</div>' for a, b in where(item))
    out = re.sub(r"<kbd>(.*?)</kbd>", r'<span class="k-key">\1</span>', out)
    return re.sub(r"<code>(.*?)</code>", r'<span class="k-file">\1</span>', out)


def where_all():
    """For the section of all visuals: the two kinds, the parts, and which visual is about which."""
    assert set(PLACE) == {v[0] for v in VIS}, set(PLACE) ^ {v[0] for v in VIS}
    assert set(LIT) == set(PLACE), set(LIT) ^ set(PLACE)
    link = lambda v: f'<a href="#fig-{v[0].replace(".", "-")}">{v[1]}</a>'
    over = [v for v in VIS if PLACE[v[0]][0] == "overlay"]
    held = [v for v in VIS if locks(v[0])]
    called = {v[0]: v[1] for v in VIS}
    rows = "\n".join(f"<tr><td>{name}</td><td>{what}</td><td>{how}</td><td>{', '.join(link(v) for v in VIS if key in PLACE[v[0]][1])}</td></tr>"
                     for key, name, what, how in PARTS)
    return f"""<h3 id="vis-parts">Panel or overlay, and the cells a visual is about</h3>
<p>A visual is drawn in one of two places. A <b>panel</b> has axes of its own: a network, a chart, a table, an enlargement. It is
opened by name and placed on the board. An <b>overlay</b> has the universe's axes: its marks belong on the cells they are about, so
it is drawn over the universe itself, at the viewport's place and scale and by the rules of <a href="#s-overlay">Overlays</a>, and
it has no panel. Of the {len(VIS)} drawn, {len(over)} are overlays: {", ".join(link(v) for v in over)}; Gate is a panel, and marks the cells of the
gate picked over the viewport besides. A page of a drawing has no
viewport to lie on, so an overlay's drawing stands in a frame like the others, over a copy of the cells: the frame stands for the
viewport, and what it holds beside the picture, a count and a legend, belongs to the overlay's line of the legend
(<span data-badge="overlay.legend"></span>).</p>
<p>And every visual is about some part of the universe, which a person changes in the viewport and not in the visual. Over each
drawing stand four lines: where it is drawn, the part its data are of, what changes that part, and what in it is lit
(<a href="#vis-light">Light</a>).</p>
<div class="tw"><table>
<tr><th>The part</th><th>What it is</th><th>A person changes it by</th><th>The visuals about it</th></tr>
{rows}
</table></div>
<p>Of what moment the data are stands in a visual's corner, as before: this generation, the last step of the recursion, the last
epoch of the GPU, the run so far. Running, stepping and going back change it; <kbd>F</kbd> <kbd>H</kbd> holds it
(<span data-badge="vis.freeze"></span>).</p>
<h3 id="vis-read">Reading a visual, and picking in it</h3>
<p>Whatever a visual draws is a mark: a cell, a bar, a wire, a gate, a row of a table, a point of a series, a word of its foot. The mark
under the pointer is framed and read in a tip beside it, and so is the one the visual's own cursor is on
(<span data-badge="vis.hover"></span>): its value with its unit, what it is a mark of, and what the value is measured against. A reading
costs the engines nothing, being worked out from the data the drawing has, and goes on with them: while the universe runs the tip says
the newest value of the same mark. A mark smaller than a pointer can hold is read from a little beside it, and the smallest one there first.
A visual, live or as the paper printed it, cannot be written with a point that does not read: <a href="#building">it would not compile</a>.</p>
<div class="tw"><table>
<tr><th>To</th><th>By the pointer</th><th>By keys, the visual focused</th><th>What follows</th></tr>
<tr><td>Read a mark</td><td>Move onto it</td><td>The arrows, to the nearest that way; with <kbd>Shift</kbd>, to the very next of all</td><td>Its tip; the probe says the same, and <kbd>Ctrl</kbd> <kbd>C</kbd> copies it. The cells it stands for are marked in the viewport and in every visual that has them</td></tr>
<tr><td>Pick what it stands for</td><td>A click</td><td><kbd>Enter</kbd></td><td>A cell has the viewport's cursor, a tile is selected, a gate is the one every visual of the network marks (<span data-badge="vis.cross"></span>)</td></tr>
<tr><td>Go to what is picked</td><td>A click on it again</td><td><kbd>Enter</kbd> on it again</td><td>The viewport centres on it. What lies out of view has a mark at the window's edge, on the way to it</td></tr>
<tr><td>Let go of it</td><td>A gate: a click on it again</td><td><kbd>Esc</kbd>, the visual's cursor first</td><td>Nothing is marked for it any more</td></tr>
<tr><td>Read a term</td><td>Move onto a dotted word</td><td>The arrows, to the word</td><td>Its definition, in the paper's words (<span data-badge="vis.terms"></span>); of an overlay's legend in its section of the settings too</td></tr>
</table></div>
{shot("vis_read_word", 1920, 1080, "A mark read, in the program.", "The pointer is on a cell of Word: the cell framed, its reading in the tip.", "vis.hover")}
<p><b>A gate picked is marked in the universe.</b> Wherever it was picked, the cells in view for which it gives a one are marked over them,
at the frame's generation (<span data-badge="visrule.gate"></span>): tinted in the warm colour, never hidden, and from six pixels a cell
with one line round those that lie together; where a pixel covers many cells it is tinted by the share of them. At full speed the cells
are counted beside the run, and until those of the newest generation are, the last counted stand at half their strength. Panning brings
in the cells it uncovers. The panel Gate shows the same cells counted, by state, and need not be open.</p>
{shot("vis_gate_viewport", 1920, 1080, "A gate in the universe, in the program.", "A gate of the network, picked in Circuit at the foot of the window, and the cells it is one for; Gate counts them.", "visrule.gate")}
<h3 id="vis-lock">Holding a panel on its cells</h3>
<p>A panel about the word, the cell or the tile under the cursor shows something else as soon as the cursor moves, and while no cell cursor
is placed the pointer moves it whenever it crosses live cells: on its way to another panel, to a tool, to the panel itself. So such a
panel can be locked on the cells it shows. Of the {len(VIS)} drawn, {len(held)} follow the cursor or the selection and have a <b>padlock</b> in their
head, before the five buttons: {", ".join(link(v) for v in held)}. {called["viseng.work"]} only marks the cursor's tile among its
points, and {called["vismemo.node"]} keeps the cell it looks at until the cell cursor names another: neither needs one.</p>
<div class="tw"><table>
<tr><th>To</th><th>By the pointer</th><th>By keys</th><th>What follows</th></tr>
<tr><td>Lock a panel on what it shows <span data-badge="vis.lock"></span></td><td>A click on its padlock</td><td><kbd>P</kbd> <kbd>K</kbd>, the panel focused</td>
<td>The panel keeps that word, tile or rectangle, and goes on with the run. Its padlock is shut and warm and stays in the head, the
place named before it. In the viewport the place is framed, with the same padlock at its corner, and the lines that join the panel
to its cells go there</td></tr>
<tr><td>Lock every such panel at once <span data-badge="vis.lock-all"></span></td><td>None: the pointer stays on the cells</td><td><kbd>F</kbd> <kbd>K</kbd></td>
<td>Each open panel that follows the cursor or the selection is locked on what it shows. This is how to keep what the pointer is
on: on its way to a padlock it would cross other cells</td></tr>
<tr><td>Lock a panel on another place <span data-badge="vis.lock-aim"></span></td><td>A drag from its padlock onto the cells</td>
<td><kbd>C</kbd> and the arrows to the place, then <kbd>P</kbd> <kbd>K</kbd> or <kbd>F</kbd> <kbd>K</kbd></td>
<td>While the padlock is dragged a line joins it to the pointer and the word, the cell or the tile under the pointer is framed; let go, the
panel is locked there. The other panels do not follow the pointer meanwhile</td></tr>
<tr><td>Go to the cells a panel holds <span data-badge="vis.lock-find"></span></td><td>A click on the place named before the padlock</td>
<td><kbd>P</kbd> <kbd>G</kbd></td><td>The viewport centres on them; the cursor and the lock stay as they were</td></tr>
<tr><td>Let a panel follow the cursor again</td><td>A click on its shut padlock</td><td><kbd>P</kbd> <kbd>K</kbd>; <kbd>F</kbd> <kbd>K</kbd> while all are shut</td>
<td>The panel shows what is under the cursor in the next frame</td></tr>
</table></div>
<p>A lock is of cells, by their coordinates: the panel shows whatever the pattern does there, and a pattern that moves away leaves
it empty. It holds the place and not the moment: the panel goes on with the run (<a href="#vis-still">holding the visuals still</a>
holds the moment, and every visual's place with it). {called["viseng.selection"]}, locked, keeps its rectangle while another is selected, so one part can be
watched while another is edited. {called["visrule.table"]} has two parts: its padlock holds the lines on their word, and its entries go
on with the view. {called["viseng.lanes"]}, locked where the GPU's grid does not reach, says that nothing lives there: no other tile stands in for the
one it holds. A board keeps its panels' locks, and another pattern opens them all; the screensaver leaves them to the pattern it
comes back to. An open padlock is in a panel only while the pointer is over it, as the five buttons are: the drawings below show it
so, and {called["viseng.selection"]}'s shut, on the rectangle of its drawing.</p>
{shot("vis_locked", 2560, 1440, "Locked, in the program.", "Word, Paths and Selection are locked, each on a place of its own: the padlock in their heads is shut and warm, and each "
      "place is framed over the cells with the same padlock at its corner. Bit-planes is not, and follows the cell cursor.", "vis.lock")}
<h3 id="vis-still">Holding the visuals still</h3>
<p><kbd>F</kbd> <kbd>H</kbd> holds every open visual as it is (<span data-badge="vis.freeze"></span>): the generation it is of, its
cells, its series and the part of the universe it shows, whatever the run, the cursor, the selection and the view do then. The
universe runs on. Each held visual says so where its generation stands, and by how much it is behind: <q>generation 2,048 · held
still</q>, and at the right <q>12,348 generations behind</q>, or ahead, where the run was taken back to its start. A snowflake,
warm, stands in its head at the left of the padlock and stays there with the pointer elsewhere. <kbd>F</kbd> <kbd>H</kbd> again, or a
click on any of the snowflakes, lets them all go on: in the next frame each is of the current generation, and with all of the
history it would have had, because what a visual keeps of the run is kept on underneath.</p>
<ul>
<li>What is drawn over the cells (Epoch, Light cone and every other overlay) belongs to the cells and goes on with them.</li>
<li>A visual opened while they are held shows the moment they are held at, where a held one has the same data; else it takes the
first data that come and stays on those.</li>
<li>The padlock of a held visual still locks and opens; dragged onto other cells it moves its own panel and no other: the panel keeps
what it shows until the data of the new cells come, and is held on them.</li>
<li>Sized, minimized, closed or undocked, a held visual has what it had when it comes back, laid out for the size it then has.</li>
<li>Another pattern ends the hold; the run taken back to its start does not. It is not kept when the program closes. With no visual
open there is nothing to hold, and the key says so.</li>
</ul>
{shot("vis_held", 2560, 1440, "Held still, in the program.", "The visuals stand at the generation they were held at, each with a snowflake in its head and, in its corner, how "
      "far the universe behind them has gone on.", "vis.freeze")}
<h3 id="vis-middle">A visual in the middle of the window</h3>
<p><kbd>F</kbd> <kbd>M</kbd> gives the focused visual the middle (<span data-badge="vis.middle"></span>): it is laid out in the
window as it would be maximized, and the universe goes on as a small view in its corner. That view is the viewport: it pans, zooms
and follows, takes the pointer, the cell cursor and the padlocks dragged onto it, and shows the overlays, all by the keys and the
gestures it has in the window. What the window showed between its panels is what the corner shows, at the scale that fits it there;
what is done to the view in the corner is done to the window's, and left alone the window's comes back as it was.</p>
<ul>
<li><b>Where the corner is.</b> At the last step of detail it has the foot of the visual's left column, under the numbers, as wide as
they are and at most as high as it is wide. Where the window is too low for that, or too small for the last step, it has a column of
its own at the left, and the visual is laid out in what is left, at the largest step that fits.</li>
<li><b>How both are put back.</b> <kbd>F</kbd> <kbd>M</kbd> again, the button at the right end of the corner's heading, or any of the
visual's own five: maximized, minimized, undocked and closed act from the middle as from its place. <kbd>F</kbd> <kbd>M</kbd> with
another visual focused gives the middle to that one. An undocked visual comes into the main window for it and goes back to its own.</li>
<li><b>What the visual covers is not lost.</b> A panel under it, called by its key or its lamp, is shown, the visual put back first; it
is never closed unseen.</li>
<li>With no visual focused nothing changes, and the refusal says how to get to one. The clean view, the card of the last session and
the screensaver have the whole window, and the middle is as it was after them. Another pattern is fitted in the corner, and in the
window when both are put back; a board kept so opens so.</li>
</ul>
{shot("vis_middle_1920x1080", 1920, 1080, "In the middle, in the program.", "Network at its last step of detail in a window of 1920&nbsp;×&nbsp;1080, the universe running on at the foot of its "
      "left column.", "vis.middle")}
<h3 id="vis-paper">As the paper printed it</h3>
<p><kbd>F</kbd> <kbd>P</kbd> draws the focused visual as the paper has it
(<span data-badge="vis.paper"></span>): the same drawing, of the paper's own universe at the paper's own moment, or of its logs. The 24
visuals that stand in a figure of the paper have such a view; of any other the key says that it is not in the paper.</p>
<ul>
<li><b>It is made, not copied.</b> The universe is opened and run to its moment on a thread beside the run on screen, and read as the
live visual reads its own; what the engines would take minutes to come to again is shipped with the program. A test holds the numbers
to those the figures were built with.</li>
<li><b>It says what it is of.</b> Its head wears a mark as long as it is printed, and its foot names the figure, the pattern and its moment, or when
and on what machine a log was measured. Nothing of the run on screen is in it.</li>
<li><b>Its marks read as any visual's do,</b> every point of the data has its value under the pointer and for the arrows, and a case of the
logs is picked and opened.</li>
<li><b>The same key brings the live one back,</b> and so does a click on the mark. A board keeps which of its visuals are printed.</li>
</ul>
{shot("paper_memo_step3", 760, 650, "The memo's table, printed.", "Fig. 1 (3)'s table of level 4, from the numbers the figure was drawn with.", "vis.paper")}

<h3 id="vis-light">Light</h3>
<p>On a display in HDR a visual spends the range above paper white on what is happening, as the universe does
(<a href="#s-light">Light</a>), at three levels. A <b>spark</b> is a point of white at the peak, 1000 nits at a paper white of
200: it stands where something happens now, at the newest sample, the end of a series that grows, the window or the gate being
looked at. Every step of every visual has something at the peak, a spark or cells that changed, but a step that is a reading
alone. The <b>peak</b> in a mark's own colour, five times its
light at paper white, is for what changed in the generation shown: a cell that changed glows so in its state's colour and falls
back over a tenth of a second, as it does in the viewport, and so does a slot just filled or a bar of this step. <b>Lit</b>,
three times, is for what carries: a series' line, a wire that carries a one, a leader, the frame of what a panel follows.
Everything else, a grid, an axis, a word, stays at paper white or under, so that what is lit stands out; a spark and a peak spread
a little light around them, a cell spreads none. The line <i>Lit</i> over each drawing says what is lit in it. Without HDR nothing
is lit and nothing is lost: each lit thing is also the newest, the warmest or the one marked.</p>
<p>In the program the light is the renderer's own. On these pages it is made two ways, both only on a display in HDR: cells go to
the screen through the GPU, into a canvas of half floats whose tone mapping is extended, every pixel lit by its own factor; and a
mark of a drawing is covered by its own colour as a picture with a gain map, cut to the mark and moving with it
(<code>ui/tools/vis/vis.js</code>). The page that holds the drawings passes its own switch of light on to them.</p>"""


def shot(name, w, h, head, words, item):
    """A picture of the program itself, as a test of ui/tests keeps it: the build and the drawing are one file."""
    return (f'<figure class="shot" data-item="{item}"><a href="tests/snapshots/{name}.webp"><img loading="lazy" width="{w}" height="{h}" alt="" src="tests/snapshots/{name}.webp"></a>\n'
            f'<figcaption><b>{head}</b> {words} The picture is the build\'s own, kept by its test: <code>tests/snapshots/{name}.webp</code>.</figcaption></figure>')


VIS_STYLE = """<style>
/* a visual at its steps of detail: a page of ui/mock/vis in a frame as tall as that page needs */
figure.visfig{margin:22px 0 34px}
figure.visfig>iframe{display:block;width:100%;height:920px;border:1px solid var(--rule);border-radius:8px;background:#04070B}
/* over a drawing: where the visual is drawn, the part of the universe its data are of, what changes that part */
figure.visfig>dl.vis-where{display:grid;grid-template-columns:max-content minmax(0,1fr);gap:4px 16px;margin:0 0 10px;font-size:12.5px;line-height:1.45;color:var(--ink2)}
figure.visfig>dl.vis-where>dt{color:var(--ink3);font-size:10px;line-height:1.82;letter-spacing:.09em;text-transform:uppercase;font-weight:600;white-space:nowrap}
figure.visfig>dl.vis-where>dd{margin:0}
b.vis-kind{color:var(--ink);font-weight:600} b.vis-kind[data-kind="overlay"]{color:var(--accent)}
b.vis-kind>svg{width:12px;height:12px;vertical-align:-1.5px;margin-right:5px}
@media (max-width:640px){figure.visfig>dl.vis-where{grid-template-columns:minmax(0,1fr);gap:0 0} figure.visfig>dl.vis-where>dd{margin-bottom:5px}}
/* a picture of the program itself, kept by one of its tests */
figure.shot{margin:18px 0 30px}
figure.shot img{display:block;width:100%;height:auto;border:1px solid var(--rule);border-radius:8px;background:#000}
</style>"""
VIS_SCRIPT = """<script>
/* The visuals' frames. A frame's height is known before its page loads, from the sizes of the panels (as
   ui/tools/vis/vis.js lays them out: in rows, a panel wider than the frame drawn smaller), and the page says it again.
   A frame's page is loaded when the scroll comes to rest by it and put away when it is left three screens behind. All
   the pages run on the one thread of this page, and starting one takes a tenth of a second: loaded together as this
   page opens they held it for seconds, and `loading="lazy"` did not keep them from it. Of a loaded page, only the
   panels on screen play (vis.js). */
(() => {
  const frames = () => [...document.querySelectorAll("figure.visfig > iframe")];
  const need = (f) => {
    const W = f.clientWidth - 40; let x = 0, row = 0, sum = 0;
    for (const s of f.dataset.sizes.split(" ")) {
      const [w, h] = s.split("x").map(Number), k = Math.min(1, W / w), bw = Math.floor(w * k), bh = Math.floor(h * k) + __NOTE__;
      if (x && x + 24 + bw > W) { sum += row + 26; x = 0; row = 0; }
      x += (x ? 24 : 0) + bw; row = Math.max(row, bh);
    }
    return sum + row + 42 + 2;
  };
  const size = () => { for (const f of frames()) if (f.clientWidth) { f.style.height = need(f) + "px"; if (f.dataset.on) f.contentWindow.postMessage({ ghlFit: 1 }, "*"); } };
  addEventListener("message", (e) => {
    if (!e.data || !e.data.ghlVisual) return;
    const f = frames().find((x) => x.contentWindow === e.source);
    if (f) f.style.height = e.data.height + 2 + "px";
  });
  const go = (f, on) => {
    if (!!f.dataset.on === on) return;
    if (on) f.dataset.on = "1"; else delete f.dataset.on;
    const url = on ? new URL(f.dataset.src, document.baseURI).href : "about:blank";
    try { f.contentWindow.location.replace(url); } catch (e) { f.src = url; }      // replaced: a frame leaves no entry in the history
  };
  /* the page's switch of light (its HDR: full, soft or off, and off in the light theme) goes to the drawings, which light
     their marks and cells by it: when a frame's page has loaded, and when the switch moves */
  const root = document.documentElement;
  const mode = () => root.classList.contains("no-hdr") || !root.classList.contains("hdr-on") ? "off" : root.classList.contains("hdr-soft") ? "soft" : "full";
  const tell = (f) => { if (f.dataset.on) try { f.contentWindow.postMessage({ ghlLight: mode() }, "*"); } catch (e) {} };
  new MutationObserver(() => frames().forEach(tell)).observe(root, { attributes: true, attributeFilter: ["class"] });
  const due = new Map();
  const reach = new IntersectionObserver((es) => {
    for (const e of es) {
      const f = e.target;
      clearTimeout(due.get(f)); due.delete(f);
      if (e.isIntersecting && !f.dataset.on) due.set(f, setTimeout(() => go(f, true), 150));    // not the frames a fast scroll flies over
    }
  }, { rootMargin: "25% 0px" });
  const far = new IntersectionObserver((es) => { for (const e of es) if (!e.isIntersecting) go(e.target, false); }, { rootMargin: "300% 0px" });
  const begin = () => { size(); for (const f of frames()) { reach.observe(f); far.observe(f); f.addEventListener("load", () => tell(f)); } };
  addEventListener("resize", size);
  if (document.readyState === "loading") addEventListener("DOMContentLoaded", begin); else begin();
})();
</script>"""
NOTE_H = 23          # a step's note and the gap under it, in pixels: ui/tools/vis/vis.css


def figure(item, name, sizes, title):
    szs = " ".join(f"{w}x{h}" for w, h in list(sizes) + [(2560, 1372)])
    dl = "".join(f"<dt>{a}</dt><dd>{b}</dd>" for a, b in where(item))
    return (f'<figure class="visfig" id="fig-{item.replace(".", "-")}">\n<dl class="vis-where">{dl}</dl>\n'
            f'<iframe data-src="mock/vis/{item}.html#embed" title="{name}: the visual at its four steps of detail, playing" data-sizes="{szs}"></iframe>\n'
            f'<figcaption><b>{name}.</b> <span data-badge="{item}"></span> <code>{item}</code>: {title[0].lower() + title[1:]}. {SHOWN[item]} '
            f'<a href="mock/vis/{item}.html">Open it alone</a>.</figcaption>\n</figure>')


def nodata_section():
    """What a visual shows when it has nothing to show: the rules of the part, the kinds of reason, and the figure."""
    size = {key: (w, h) for key, _, _, (w, h), _, _ in nodata_cases()}
    rows = []                                     # a row of the figure as one box, for the frame's height before its page is there
    for row in NODATA_VIEWS["embed"]:
        cols = [k if isinstance(k, list) else [k] for k in row]
        w = sum(max(size[k][0] for k in c) for c in cols) + 24 * (len(cols) - 1)
        rows.append((max(w, 0), max(size[c[0]][1] for c in cols)))
    full = max(w for w, _ in rows if w < 2000)
    boxes = " ".join(f"{max(w, full)}x{h}" for w, h in rows)
    key = (
        "The instrument, unlit: here the rows of the word's planes, the cell's and those of the four neighbours the rule reads, and at the right the rows "
        "of the next generation. The bits at the left are the word's own, at generation 60,000 of <code>Highway2074575.rle</code>: they are known whatever computes the cells",
        "The line, open between two contacts. Two rings: not with this rule",
        "Of what kind the reason is, what is missing in a few words, and why in one sentence",
        "What would fill the picture, by the icon of its action, with its key where a key does just the same. This one lists the library's patterns",
        "Not right now: a switch that stands open. The table's slots leave the words their room, whole ones and never a part of one",
        "Not available: the contacts warm, their leads dashed. No control, since no action of the program brings a GPU",
        "In progress: the kit's spinner in the place of the first contact, the one thing that moves",
        "At a panel's smallest the sentence has given way, and what is left still says which instrument it is, why it is empty and what would fill it",
        "Smaller than any panel goes: the line and the few words",
    )
    assert len(key) == max(n for m in NODATA_MARKS.values() for n, _ in m), "every callout has its words"
    keys = "".join(f'<li><span class="cl">{n}</span><span>{words}</span></li>' for n, words in enumerate(key, 1))
    return f"""<h3 id="vis-nodata">A visual with nothing to show</h3>
<p>A visual whose data are not there is an instrument without a signal, not an error. One part of the kit stands in its room then, the same
for every visual and every reason (<a href="kit/index.html#nodata">No data</a>). It says which instrument this is, why it is empty and what
would fill it <span data-badge="vis.nodata"></span>, by three things:</p>
<ul>
<li><b>The instrument, unlit.</b> The visual's own drawing without its data, at the kit's low strengths: the rows of the network and the ends of
its wires, the slots of a table, the lanes of a workgroup, the axes of a series, or no more than the corners of a frame. What the visual
still knows is drawn in it. There is no legend, no list of numbers and no dash in the place of one, and the panel's foot is empty, since
there are no data to be of a generation or to have cost anything. The lamp in its head is out.</li>
<li><b>A line that is open.</b> It runs from where the data would come in to where they would go out, and is open in the middle between two
contacts, which say of what kind the reason is.</li>
<li><b>The words, between the contacts.</b> The kind; what is missing, in at most 30 characters, on the line; why, in one sentence that never says the
same again; and the one control that would fill the picture, with its key, where the program has such an action. All of them are written in one
place, <code>ui/src/nodata.rs</code>: a visual cannot be empty without a reason made there.</li>
</ul>
<div class="tw"><table>
<tr><th>The kind</th><th>The contacts</th><th>For example</th><th>What it offers</th></tr>
<tr><td>Not with this rule</td><td>Two rings</td><td>The rule has no gate network, or no table; its cells are stepped one at a time, with no tiles</td><td>Another pattern, or the visual that shows what this rule has in its place</td></tr>
<tr><td>Not right now</td><td>A switch that stands open</td><td>Another engine holds the state; no live cell is in view; nothing is selected; no race has begun</td><td>What closes it: the run switched to the engine, the pattern fitted, the cell cursor on live cells, a race</td></tr>
<tr><td>Not available</td><td>Warm, their leads dashed</td><td>The machine has no GPU, or its engines did not come up; the pattern of a printed figure is not in the library</td><td>For a printed figure the live visual; for the GPU nothing</td></tr>
<tr><td>In progress</td><td>The spinner in place of the first</td><td>A printed visual is being made; the first data have not come after a quarter of a second</td><td>Nothing: it comes by itself</td></tr>
</table></div>
<p>The part stands in the middle of the visual's room, and its words keep the kit's sizes however large the room is. As the room gets less the
words are set smaller first, then the instrument gives way, then the sentence, whole, then the control; the line and the few words, 30
characters at the most, stay to the last. A screen reader has all of it at every size, the kind first. A name longer than its line loses its middle, and nothing else is cut. Nothing in the part is lit, and nothing in it moves but the spinner: a universe that stands draws no frame for it. A visual that
has the data of an earlier moment, or of the run so far, shows those, with their generation, and not this; and one that lacks only a part (Word its next generation,
Bit-planes its outputs, Floor the windows of a step that found them all, the costs this universe's mark) draws the rest, and says it in that part's place.</p>
<p>A control that would do nothing where the visual stands is not offered: none to play a run that goes on, by play or by a long step, or one
that has come to the universe's edge or to the end of the count; none to open a visual that is seen; none to switch to an engine the rule or
the machine leaves out; and while the visuals are held still, none that they would not show. Where something has to come first, that is what is
offered: a universe that stands is played before it is raced, one held on an engine let go, one at a speed whose strides are too short for a
race set to full speed; and a run switched to an engine while it stands has its state there with the next stride, so the control is then to
play it. A panel locked on a place offers its padlock where it would offer the cursor. The cursor is put on the live cells nearest the middle
of what no panel covers, not under the pointer, which is on the control. A key is shown only where it works with the focus as it is.</p>
<figure class="visfig" id="fig-nodata">
<iframe data-src="mock/vis/nodata.html#embed" title="A visual with nothing to show: the network, a table, the lanes and an entry of the memo, and the network at its steps" data-sizes="{boxes}"></iframe>
<figcaption><b>A visual with nothing to show.</b> The network under a rule that has none, <code>{TURMITE}</code>, a turmite of ten
states given as a tree, at the size it has in the main window; a visual for each of the other kinds of reason, at the second step of detail; and the network at its
steps, all but the last at one scale. The words are the program's own.
<a href="mock/vis/nodata.html">Open it alone</a>, with every other visual that can be empty, and every step at its own size.
<ul class="clkey">{keys}</ul></figcaption>
</figure>"""


def settings_table():
    """Each visual's settings as the program declares them (vis_settings.py), a row a visual."""
    import vis_settings
    own, every = vis_settings.declared(), vis_settings.shared()
    same = {x.ident for x in every} | {"RATE", "RATE_SESSION"}

    def one(x):
        if x.kind == "switch":
            return x.name if x.shipped else f"{x.name} <small>(shipped off)</small>"
        if x.kind == "number":
            return f"{x.name} <small>{x.options[0]} to {x.options[1]} {x.options[2]}; shipped {x.shipped}</small>"
        return f"{x.name} <small>" + " · ".join(f"<b>{o}</b>" if k == x.shipped else o for k, o in enumerate(x.options)) + "</small>"

    def cell(l, *groups):
        t = [one(x) for x in l if x.group in groups and x.ident not in same]
        return "<br>".join(t) if t else "–"

    rows = "\n".join(
        f'<tr><td><span data-badge="{i}"></span> <code>{i}</code></td><td>{cell(l, "What it shows")}</td><td>{cell(l, "Scales")}</td>'
        f'<td>{cell(l, "Labels")}</td><td>{cell(l, "Colours", "Rate")}</td></tr>' for i, l in own.items())
    rates = next(x for l in own.values() for x in l if x.ident == "RATE_SESSION")
    whole = "\n".join(f"<li><b>{x.name}</b> ({x.group}). {x.about} <small>" + (" · ".join(f"<b>{o}</b>" if k == x.shipped else o for k, o in enumerate(x.options)) if x.kind == "choice" else "shipped on")
                      + "</small></li>" for x in every)
    return f"""<h3 id="vis-settings">Each visual's settings</h3>
<p>A visual in a panel has a section in <a href="#s-own">the settings window</a>, under Visuals, whether it is open or not; its gear
goes there (<span data-badge="vis.settings"></span>). What is changed is in force in the next frame, in the visual's panel wherever and on
whatever board it is, and is kept with the person's settings, only what was changed. A changed setting has the warm bar, what the
program ships beside it and <i>Put back</i>; <kbd>Delete</kbd> puts back the one the keys are on. A visual drawn over
the cells has its settings in the section of its overlay. What a colour or a line means is no setting: an engine's colour, a state's,
the focus's. A drawing whose part is put away takes the room it had, or leaves it empty, and says nothing false: an axis stays
on its scale, a legend names only what is drawn.</p>
<p>Every visual has these:</p>
<ul>
{whole}
</ul>
<p>The visuals of the session itself, Holder, Races and Film, read its status instead: {", ".join(rates.options)}. Lanes reads a dispatch once it
has played the last, and Run lengths times its own runs: they have no such setting. What each has besides, in bold what is shipped:</p>
<div class="tw"><table>
<tr><th>Visual</th><th>What it shows, each on or off</th><th>Scales</th><th>Labels</th><th>Colours that mean nothing, and rates</th></tr>
{rows}
</table></div>
<p class="note">Read by <code>ui/tools/vis_settings.py</code> from what the program declares, <code>ui/src/vis_set.rs</code>.</p>"""


def spec():
    """The figures in the specification: a block in the section of all visuals, and one in each of the three sections
    whose visuals show the run. A block stands between two marks and is written again whole."""
    import pictos
    items = {i["id"]: i for i in pictos.registry()["items"]}
    s = open(SPEC, encoding="utf-8", newline="").read()
    crlf = "\r\n" in s
    if crlf:
        s = s.replace("\r\n", "\n")

    def put(section, name, html):
        nonlocal s
        a, z = f"<!-- visuals:{name}, written by ui/tools/mock_vis.py -->", f"<!-- /visuals:{name} -->"
        block = f"{a}\n{html}\n{z}\n"
        m = re.search(re.escape(a) + r".*?" + re.escape(z) + r"\n", s, flags=re.S)
        if m:
            s = s[:m.start()] + block + s[m.end():]
            return
        sec = re.search(r'<section id="%s"[^>]*>.*?</section>' % section, s, flags=re.S)
        at = s.index("<h3>The rules for the hard cases</h3>", sec.start(), sec.end())
        s = s[:at] + block + "\n" + s[at:]

    assert set(SHOWN) == {v[0] for v in VIS}, set(SHOWN) ^ {v[0] for v in VIS}
    put("s-vis", "settings", settings_table())
    out = ", ".join(f'<span data-badge="{i}"></span> <code>{i}</code>' for i in STATIC)
    general = f"""<h3>The visuals, drawn</h3>
<p>Every visual that shows the run is drawn in the three sections after this one, {len(VIS)} of them, each at its four
steps of detail (<span data-badge="vis.detail"></span>) and each moving as it will while the universe runs. A drawing is one page of
<code>ui/mock/vis</code>, made of the kit's pieces by <code>ui/tools/mock_vis.py</code> from what the engines wrote on
<code>squares.rle</code> from generation 20,480 on, the universe of <a href="#main">the main window's drawing</a>. Nothing on a page is
typed, and nothing moves that an engine did not report. A drawing is loaded when the scroll comes to rest by it and put away
when it is left three screens behind; of a loaded one the panels on screen play and the others rest. Where reduced motion is
asked for it stands still.</p>
<div class="tw"><table>
<tr><th>Step</th><th>The panel</th><th>What it holds</th></tr>
<tr><td>1</td><td>288 × 104, the smallest a panel goes</td><td>Its one reading: a number with its words, or the line of its series</td></tr>
<tr><td>2</td><td>About 420 × 300</td><td>Its picture, with axes and a legend</td></tr>
<tr><td>3</td><td>About 760 × 520; the network's, 1,240 wide</td><td>Every mark named, a tick at every step of its scale</td></tr>
<tr><td>4</td><td>Maximized on a display of 2560 × 1440: 2,560 × 1,372, drawn smaller here to fit the column</td><td>The numbers it is drawn from, its terms defined, the series the smaller steps left out</td></tr>
</table></div>
<p>In every panel's foot stand the generation its data are of and, as they play, how many frames a second the page draws and what
its data took: the drawings' own, where the program writes what <i>What every visual has</i> asks.</p>
<p><b>Nothing in a playing panel moves but what the data move.</b> A mark, a word and a number keep their place from one generation to
the next: a list or a legend shows every item it can have and dims the absent ones, a table keeps the room of its rows, and a
digit is set in a place of one width, because the face has no figures of one width and a number that changes would push the
words after it about. A picture whose size follows the data cannot be read while it plays: <code>visrule.paths</code> is drawn as
a tree of fixed places for this reason. And a panel that was off screen, or closed, shows on its return what it would show had it
never left: what a visual keeps of the run, a history or a sum since the run began, is kept with the run and not by the panel.
<code>ui/tools/vis_audit.js</code> plays every drawing and reports what leaves its panel, what moves, and what a panel shows
otherwise after frames it was not drawn in.</p>
<div class="tw"><table>
<tr><th>What plays</th><th>Its data</th><th>Begins again after</th></tr>
<tr><td>The rule's visuals; plain cells: <code>viseng.strips</code>, <code>viseng.selection</code>, <code>viseng.work</code></td><td>The cells as the engine held them at generation 20,480, with every tile's strips and the network's signals for the word under the cursor. The page steps the cells on with the rule's network, a generation a frame; the packing checks each generation against the engine's cells</td><td>{LOOP_A} generations</td></tr>
<tr><td>The memo's visuals</td><td>The recursion in steps of 8 generations, as the engine reported them: every request with its place, the nodes' IDs, the floor's table slot by slot, the run's history</td><td>{LOOP_B} steps</td></tr>
<tr><td><code>viseng.epoch</code>, <code>viseng.cone</code></td><td>One epoch of the GPU's active tiles, 32 dispatches of 16 generations: the paper's own record</td><td>32 dispatches</td></tr>
<tr><td><code>viseng.lanes</code></td><td>One tile's window from that record, stepped by the page with the rule's network</td><td>16 generations</td></tr>
<tr><td><code>viseng.events</code></td><td>A turmite on the events engine, a generation a frame, over the series of the paper's whole run</td><td>its recorded generations</td></tr>
<tr><td><code>viseng.holder</code>, <code>viseng.race</code>, <code>viseng.film</code></td><td>A session at full speed, sampled twenty times a second: generation, rate, holder, stride, races; and the cells at each power of two of the run</td><td>90 s; the film, 8 s</td></tr>
<tr><td><code>viseng.machine</code></td><td>A session resting for 5 s, at full speed for a minute and resting again, with the machine's own counters ten times a second: every core's busy time, the memory in use, the card's load, memory, power and clocks, the bytes over its link; and the rate of every memory and link as the paper measured them, from <code>research/logs/2026-11-30</code></td><td>70 s</td></tr>
<tr><td><code>viseng.lengths</code></td><td>Each engine alone and the race at 2<sup>10</sup> to 2<sup>20</sup> generations, from <code>research/logs/2026-11-29</code></td><td>96 s</td></tr>
</table></div>
<p>Left out are the visuals whose data do not move while a universe runs, the paper's measurements and the things a rule
is made of: {out}. Pictures of them stand in their own sections, made by the program itself.</p>
{where_all()}
{VIS_STYLE}
{VIS_SCRIPT.replace("__NOTE__", str(NOTE_H))}"""
    put("s-vis", "all", general)
    put("s-vis", "nodata", nodata_section())
    for fam, section, head in SECTIONS:
        figs = "\n".join(figure(item, name, sizes, items[item]["title"]) for item, name, file, packs, sizes in VIS if file == fam)
        n = sum(1 for v in VIS if v[2] == fam)
        put(section, fam, f'<h3>{head}</h3>\n<p>The {n} of this section that show the run, each at its four steps of detail and playing '
                          f'(<a href="#s-vis">how they are drawn, and from what</a>).</p>\n{figs}')
    if crlf:
        s = s.replace("\n", "\r\n")
    open(SPEC, "w", encoding="utf-8", newline="").write(s)
    return len(s)


def main():
    what = sys.argv[1:] or ["data", "pages", "spec"]
    if "data" in what:
        ja, ba, ctx = pack_a()
        print("a", write_pack("a", ja, ba))
        print("net", write_pack("net", pack_net(ctx["net"]), {}))
        print("t", write_pack("t", *pack_t()))
        ji, bi = pack_icons(ja["palette"])
        print("icons", write_pack("icons", ji, bi))
        for name, (j, b) in pack_b(ctx).items():
            print(name, write_pack(name, j, b))
        jc, bc = pack_c(ctx)
        print("c", write_pack("c", jc, bc))
        jw, bw = pack_w()
        print("w", write_pack("w", jw, bw))
        je, be = pack_e()
        print("e", write_pack("e", je, be))
        jm, bm = pack_m()
        print("m", write_pack("m", jm, bm))
    if "pages" in what:
        print("pages", pages())
    if "spec" in what:
        print("spec.html", spec(), "bytes")


if __name__ == "__main__":
    main()
