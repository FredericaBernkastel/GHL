"""The console's honeycomb as the main window's drawing has it, as data for the program.

    python ui/tools/export_hive.py            # writes ui/data/hive.json and ui/data/circuit.json

The drawing (ui/spec.html, The main window, drawn: the console, `vis.lamps`) is made by
ui/tools/mock_main.py from ui/tools/pictos.py. This reads it back from the specification: the
islands' words and their places, every lamp's place, family, action or item, what it is of and its pictogram, the
outline round each island; the program draws the console from it, so that it is the drawing's
(ui/tests/instruments.rs holds the file equal to the specification's).

The dial's circuit (`probe.circuit`) draws its engines and its two sources as pictograms: ui/data/circuit.json has
each as an SVG at the size the drawing gives it (the engines 14, the sources 11), its stroke a pixel at that size,
from ui/tools/pictos.py (the engines) and the icons (the race's lambda, the pin), as ui/tools/mock_main.py draws them.
"""
import json
import os
import re
import sys
import urllib.parse

UI = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")


def hive(spec_text):
    i = spec_text.find('data-item="vis.lamps"', spec_text.find('data-item="probe.frames"'))
    if i < 0:
        sys.exit("no console in the main window's drawing")
    j = spec_text.find('class="k-hive"', i)
    end = spec_text.find("</div>", j)
    seg = spec_text[j:end]
    # what each lamp is called: an overlay by its action's label, a visual by its item's title, a panel by either
    reg = json.loads(re.search(r'<script[^>]*id="spec-registry"[^>]*>(.*?)</script>', spec_text, re.S).group(1))
    titles = {k["action"]: k["label"] for k in reg["keys"]}
    titles.update({it["id"]: it["title"] for it in reg["items"] if it["id"] not in titles})
    size = re.search(r'style="width:([0-9.]+)px;height:([0-9.]+)px"', seg)
    path = re.search(r'<path d="([^"]+)"', seg).group(1)
    tags = [{"word": w, "x": float(x), "y": float(y), "w": float(wd)} for x, y, wd, w in re.findall(r'<span class="k-tag" style="left:([0-9.]+)px;top:([0-9.]+)px;width:([0-9.]+)px">([^<]+)</span>', seg)]
    lamps = []
    for cls, attrs, x, y, url in re.findall(r'<i class="k-lamp([^"]*)"([^>]*)style="left:([0-9.]+)px;top:([0-9.]+)px;--p:url\(\'(data:[^\']+)\'\)', seg):
        fam = [c for c in cls.split() if c.startswith("is-") and c not in ("is-on", "is-disabled")][0][3:]
        act = re.search(r'data-act="([^"]+)"', attrs)
        item = re.search(r'data-item="([^"]+)"', attrs)
        panel = re.search(r'data-panel="([^"]+)"', attrs)
        head, data = url.split(",", 1)
        svg = urllib.parse.unquote(data)
        key = (act or item).group(1)
        of = {"panel": panel.group(1)} if panel else "overlay" if act else "visual"
        lamps.append({"key": key, "title": titles.get(key, key), "of": of, "family": fam, "x": float(x), "y": float(y), "svg": svg})
    # the outline: each island a closed path of points
    islands = []
    for sub in re.findall(r"M([^MZ]+)Z", path):
        pts = [[float(a), float(b)] for a, b in re.findall(r"(-?[0-9.]+),(-?[0-9.]+)", sub)]
        islands.append(pts)
    return {"w": float(size.group(1)), "h": float(size.group(2)), "tags": tags, "lamps": lamps, "outline": islands}


def circuit():
    """The circuit's pictograms, white on a 24-unit grid with a stroke of a pixel at their size."""
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import icons
    import pictos

    def doc(body, side):
        body = body.replace("#fff", "#ffffff")
        return (f'<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#ffffff" '
                f'stroke-width="{24 / side:.4f}" stroke-linecap="round" stroke-linejoin="round">{body}</svg>')
    out = {n: doc(d, 14) for n, _, d, _ in pictos.CORE if d is not None and n != "race"}
    out["race"] = doc(icons.shapes("lambda", icons.L), 11)
    out["pin"] = doc(icons.shapes("pin", icons.L), 11)
    return out


def main():
    c = circuit()
    out = os.path.join(UI, "data", "circuit.json")
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        json.dump(c, f, indent=1, ensure_ascii=False)
        f.write("\n")
    print(f"{out}: {len(c)} pictograms")
    spec = open(os.path.join(UI, "spec.html"), encoding="utf-8").read()
    h = hive(spec)
    out = os.path.join(UI, "data", "hive.json")
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        json.dump(h, f, indent=1, ensure_ascii=False)
        f.write("\n")
    print(f"{out}: {len(h['lamps'])} lamps, {len(h['tags'])} islands")


if __name__ == "__main__":
    main()
