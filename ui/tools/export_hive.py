"""The console's honeycomb as the main window's drawing has it, as data for the program.

    python ui/tools/export_hive.py            # writes ui/data/hive.json

The drawing (ui/spec.html, The main window, drawn: the console, `vis.lamps`) is made by
ui/tools/mock_main.py from ui/tools/pictos.py. This reads it back from the specification: the
islands' words and their places, every lamp's place, family, action or item and pictogram, the
outline round each island; the program draws the console from it, so that it is the drawing's
(ui/tests/instruments.rs holds the file equal to the specification's).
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
    # what each lamp is called: an overlay by its action's label, a visual by its item's title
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
        head, data = url.split(",", 1)
        svg = urllib.parse.unquote(data)
        key = (act or item).group(1)
        lamps.append({"key": key, "title": titles.get(key, key), "action": bool(act), "family": fam, "x": float(x), "y": float(y), "svg": svg})
    # the outline: each island a closed path of points
    islands = []
    for sub in re.findall(r"M([^MZ]+)Z", path):
        pts = [[float(a), float(b)] for a, b in re.findall(r"(-?[0-9.]+),(-?[0-9.]+)", sub)]
        islands.append(pts)
    return {"w": float(size.group(1)), "h": float(size.group(2)), "tags": tags, "lamps": lamps, "outline": islands}


def main():
    spec = open(os.path.join(UI, "spec.html"), encoding="utf-8").read()
    h = hive(spec)
    out = os.path.join(UI, "data", "hive.json")
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        json.dump(h, f, indent=1, ensure_ascii=False)
        f.write("\n")
    print(f"{out}: {len(h['lamps'])} lamps, {len(h['tags'])} islands")


if __name__ == "__main__":
    main()
