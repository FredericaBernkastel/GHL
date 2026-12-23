"""Concept art: zooming past the icons, into the rule's network.

    python ui/tools/concept_zoom.py            the data, the frames and their pictures
    python ui/tools/concept_zoom.py data       the data only
    python ui/tools/concept_zoom.py frames     the frames (HTML) only, from the data written before
    python ui/tools/concept_zoom.py shots      the pictures only, from the frames written before
    python ui/tools/concept_zoom.py anim       the animated preview only, from the data written before

Not a part of the specification: sketches of an idea, drawn from the run the mockups are drawn from, so that the
idea can be judged on real cells. Everything is written to research/out/ui/concept (not kept in git).

    data.json      `squares.rle` under Hutton32 around the cells the frames look at, at generations 20,479 to
                   20,481 (research/out/visdump/tiles, as ui/tools/mock_vis.py reads it), the palette, the icons
                   of the states as `Hutton32b.rule` ships them
    *.html         a frame each, 2560 x 1440: ui/tools/concept_zoom.mjs lays the network out and draws it
    *.png          the frames as Chrome draws them
    anim.json      the cells round the cursor, a generation after another from 20,480: one period of them if they
                   repeat, as they do here; and how bright this machine's display shows paper white while in
                   HDR, which the page needs to light a gate's flash at 1000 nits and cannot read itself
    anim.html      the one graph running, drawn live in the page: ui/tools/concept_anim.mjs packs it, and
                   ui/tools/concept_anim.js is the page's own code and the model of how a shape follows its signals

What the frames show is computed, not typed: a cell's wires are the signals of the rule's network
(ghl/src/rule/generated/hutton32.netlist) for that cell's own five inputs, and concept_zoom.mjs refuses to draw unless
every cell's network gives the state the engine gave it a generation later.

Beside it, the measurements the frames were decided by. They draw nothing, take the network, the cells and the layout
from concept_zoom.mjs, and are run on the data written before:

    node ui/tools/concept_reach.mjs research/out/ui/concept       what of a state can be read off the network: which
                                                                  neighbours it sends to and listens to
    node ui/tools/concept_coupling.mjs research/out/ui/concept    what a cell shows in its neighbours' networks, and
                                                                  what neighbouring networks owe each other
    node ui/tools/concept_morph.mjs research/out/ui/concept       whether the graph's shape can follow its signals: two
                                                                  models, one that does not settle and one that does"""
import base64
import json
import os
import struct
import subprocess
import sys
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
sys.path.insert(1, os.path.join(ROOT, "research", "tools"))
OUT = os.path.join(ROOT, "research", "out", "ui", "concept")
WINDOW = (24, 366, 96, 54)      # x, y, cells across, cells down: every frame's cells and a ring around them
PATCH = (62, 388, 19, 11)        # the cells the animated preview draws; it reads two cells further out on every side
RUN = 48                        # generations of them, when they do not repeat sooner
CHROME = [p for p in (r"C:\Program Files\Google\Chrome\Application\chrome.exe", r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
                      r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe") if os.path.exists(p)]


def png(w, h, rgba):
    def chunk(tag, body):
        return struct.pack(">I", len(body)) + tag + body + struct.pack(">I", zlib.crc32(tag + body))
    rows = b"".join(b"\0" + bytes(rgba[y * w * 4:(y + 1) * w * 4]) for y in range(h))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")


def data():
    import mock_vis as mv
    D = os.path.join(mv.DUMP, "tiles")
    meta = mv.js(D, "tiles.json")
    fx, fy, fw, fh = meta["frame"]
    lead = bytearray(mv.rd(D, "cells0.bin"))
    ch = mv.deltas(mv.rd(D, "cells_delta.bin"), meta["frames"] - 1)
    frames = [bytes(lead)]                                  # generation at - 1, then at, at + 1
    for d in ch[:2]:
        for i, v in d:
            lead[i] = v
        frames.append(bytes(lead))
    x0, y0, w, h = WINDOW
    assert fx <= x0 and x0 + w <= fx + fw and fy <= y0 and y0 + h <= fy + fh
    cut = [[list(c[(y - fy) * fw + x0 - fx:(y - fy) * fw + x0 - fx + w]) for y in range(y0, y0 + h)] for c in frames]
    palette = json.loads(meta["palette"]) if isinstance(meta["palette"], str) else meta["palette"]
    info, bins = mv.pack_icons(palette)
    icons = {}
    for size in info["sizes"]:
        strip = bins["i%d" % size]
        icons[str(size)] = "data:image/png;base64," + base64.b64encode(png(size * info["states"], size, strip)).decode()
    net = mv.Net(mv.NETLIST)
    head = [line[1:].strip() for line in open(mv.NETLIST, encoding="utf-8") if line.startswith("#")]
    os.makedirs(OUT, exist_ok=True)
    j = dict(pattern=meta["pattern"], rule=meta["rule"], at=meta["at"], window=list(WINDOW), cells=cut, palette=palette, icons=icons,
             icon_states=info["states"], netlist=os.path.relpath(mv.NETLIST, ROOT).replace("\\", "/"), head=head,
             gates=len(net.gates), depth=net.depth, word=32)
    json.dump(j, open(os.path.join(OUT, "data.json"), "w", encoding="utf-8"), separators=(",", ":"))
    print("data: %s at generation %d, %d x %d cells from %d, %d" % (meta["pattern"], meta["at"], w, h, x0, y0))


def paper_white():
    """How bright this machine's display shows paper white while in HDR, in nits, as Windows has it set (Settings,
    Display, HDR, the brightness of SDR content); None where no display is in HDR or Windows will not say. A page
    cannot read it, so the page that is made here is told it."""
    import ctypes
    if not hasattr(ctypes, "windll"):
        return None
    u = ctypes.windll.user32
    n, m = ctypes.c_uint32(), ctypes.c_uint32()
    if u.GetDisplayConfigBufferSizes(2, ctypes.byref(n), ctypes.byref(m)):       # 2: the paths in use
        return None
    paths, modes = (ctypes.c_ubyte * (72 * n.value))(), (ctypes.c_ubyte * (64 * m.value))()
    if u.QueryDisplayConfig(2, ctypes.byref(n), paths, ctypes.byref(m), modes, None):
        return None

    def ask(kind, i):
        # the header (what is asked, the answer's size, the path's adapter and target), then a word of answer
        q = (ctypes.c_uint32 * 8)(kind, 32 if kind == 9 else 24)
        ctypes.memmove(ctypes.byref(q, 8), ctypes.byref(paths, 72 * i + 20), 12)
        return None if u.DisplayConfigGetDeviceInfo(q) else q[5]

    for i in range(n.value):
        colour, level = ask(9, i), ask(11, i)        # 9: advanced colour, on in bit 1; 11: SDR white, in thousandths of 80 nits
        if colour is not None and colour & 2 and level:
            return level * 80 / 1000
    return None


def anim():
    import mock_vis as mv
    D = os.path.join(mv.DUMP, "tiles")
    meta = mv.js(D, "tiles.json")
    fx, fy, fw, fh = meta["frame"]
    x0, y0, w, h = PATCH[0] - 2, PATCH[1] - 2, PATCH[2] + 4, PATCH[3] + 4
    assert fx <= x0 and x0 + w <= fx + fw and fy <= y0 and y0 + h <= fy + fh

    def cut(c):
        return b"".join(bytes(c[(y - fy) * fw + x0 - fx:(y - fy) * fw + x0 - fx + w]) for y in range(y0, y0 + h))
    lead = bytearray(mv.rd(D, "cells0.bin"))
    run = []                                                # from generation `at`: the dump starts a generation before it
    for d in mv.deltas(mv.rd(D, "cells_delta.bin"), meta["frames"] - 1):
        for i, v in d:
            lead[i] = v
        run.append(cut(lead))
    # the cells repeat every `period` generations if they did so for as long as the dump saw them
    period = next((p for p in range(1, RUN + 1) if all(run[i] == run[i + p] for i in range(len(run) - p))), 0)
    gens = period or RUN
    j = dict(at=meta["at"], window=[x0, y0, w, h], patch=list(PATCH), gens=gens, period=period, seen=len(run),
             cells=base64.b64encode(b"".join(run[:gens + 1])).decode())
    j["white"] = paper_white()
    json.dump(j, open(os.path.join(OUT, "anim.json"), "w", encoding="utf-8"), separators=(",", ":"))
    print("anim: paper white is %s" % ("%g nits on this machine's display, as Windows has it" % j["white"] if j["white"] else "not to be read here: the page takes 200 nits, the kit's"))
    print("anim: %d generations from %d, %d x %d cells from %d, %d; %s" % (gens, meta["at"], w, h, x0, y0,
          "they repeat every %d for the %d generations seen" % (period, len(run)) if period else "no period up to %d" % RUN))
    subprocess.run(["node", os.path.join(HERE, "concept_anim.mjs"), OUT], check=True)


def frames():
    subprocess.run(["node", os.path.join(HERE, "concept_zoom.mjs"), OUT] + sys.argv[2:], check=True)


def shots():
    assert CHROME, "no Chrome or Edge found"
    for name in sorted(os.listdir(OUT)):
        if not name.endswith(".html") or name == "anim.html" or (len(sys.argv) > 2 and name[:-5] not in sys.argv[2:]):
            continue
        out = os.path.join(OUT, name[:-5] + ".png")
        if os.path.exists(out):
            os.remove(out)
        subprocess.run([CHROME[0], "--headless", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1", "--window-size=2560,1440",
                        "--virtual-time-budget=4000", "--screenshot=" + out, "file:///" + os.path.join(OUT, name).replace("\\", "/")],
                       check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        assert os.path.exists(out), name
        print("shot:", os.path.relpath(out, ROOT))


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else "all"
    if what in ("all", "data"):
        data()
    if what in ("all", "frames"):
        frames()
    if what in ("all", "shots"):
        shots()
    if what in ("all", "anim"):
        anim()
