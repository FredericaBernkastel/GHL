"""Records and abstracts of the papers behind the algorithms of the framework fiction
(https://github.com/cda-tum/fiction), which the review reads as a source of methods.

The DOIs are those of the framework's own bibliography (docs/references.bib). Records come from
Crossref; abstracts from Crossref, OpenAlex or Semantic Scholar, whichever holds one. Writes the
entries into sources/litreview/refs-final.json with via = "fiction", and the abstracts into
sources/litreview/fiction-abstracts.txt.

Usage: python -I -X utf8 tools/lr_fiction.py
"""
import io
import json
import os
import re
import time
import urllib.error
import urllib.parse
import urllib.request

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
D = os.path.join(HERE, "sources", "litreview")
UA = {"User-Agent": "literature-review-script (generic client)"}

WORKS = [
    ("VOL06", "10.1109/NANO.2006.1717097"),            # the clocking scheme 2DDWave
    ("CCH07", "10.1109/TCAD.2007.906467"),             # crossings removed by duplicating nodes
    ("STW18", "10.1109/NANO.2018.8626294"),            # synchronization of clocked field-coupled circuits
    ("STS20", "10.1016/j.micpro.2020.103109"),         # the cost of the synchronization constraint
    ("WWS20b", "10.1109/DAC18072.2020.9218641"),       # verification with timing
    ("WW22", "10.1145/3565478.3572539"),               # multi-path routing
    ("HWW23", "10.1145/3611315.3633247"),              # post-layout optimization
    ("HWW24c", "10.1145/3649329.3663491"),             # wiring reduction
    ("WDW24", "10.1109/NANO61778.2024.10628908"),      # clock number assignment by SAT
    ("HWW25b", "10.1109/TCAD.2025.3549354"),           # scalable post-layout optimization
    ("HWW25c", "10.1109/LASCAS64004.2025.10966234"),   # layout design with discretionary cost objectives
    ("HWHW25", "10.1109/NANO63165.2025.11113822"),     # planar placement and routing
    ("HWW26", "10.1109/NANO67986.2026.11667543"),      # hybrid crossing elimination
]


# What Crossref holds wrongly or not at all, from the papers' own front matter as the framework's bibliography gives it.
FIX = {"VOL06": dict(year=2006), "STW18": dict(authors=["F. Sill Torres", "M. Walter", "R. Wille", "D. Große", "R. Drechsler"]),
       "WWS20b": dict(authors=["M. Walter", "R. Wille", "F. Sill Torres", "D. Große", "R. Drechsler"])}


def fetch(url, tries=3, wait=5):
    for i in range(tries):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=40) as r:
                return r.read().decode("utf-8", "replace")
        except urllib.error.HTTPError as e:
            if e.code in (404, 400):
                return "ERROR %d" % e.code
            time.sleep(wait * (i + 1))
        except Exception:
            time.sleep(wait)
    return "ERROR"


def initials(given):
    out = []
    for p in re.split(r"\s+", (given or "").strip()):
        if p:
            out.append("-".join(q[0] + "." for q in p.split("-") if q))
    return " ".join(out)


def clean(s):
    s = re.sub(r"<[^>]+>", " ", s or "")
    return re.sub(r"\s+", " ", s.replace("&amp;", "&")).strip()


def crossref(doi):
    t = fetch("https://api.crossref.org/works/" + urllib.parse.quote(doi, safe="/"))
    if t.startswith("ERROR"):
        return None, None
    m = json.loads(t)["message"]
    year = None
    for f in ("published-print", "issued", "published-online"):
        dp = (m.get(f) or {}).get("date-parts") or [[None]]
        if dp[0][0]:
            year = dp[0][0]
            break
    rec = dict(authors=[(initials(a.get("given")) + " " + a.get("family", "")).strip() for a in m.get("author", []) if a.get("family")],
               title=clean((m.get("title") or [""])[0]), container=clean((m.get("container-title") or [""])[0]), volume=m.get("volume"),
               issue=m.get("issue"), pages=m.get("page"), article=m.get("article-number"), year=year, publisher=m.get("publisher"),
               type=m.get("type"), doi=(m.get("DOI") or doi).lower(), editors=[])
    return rec, clean(m.get("abstract")) or None


def openalex(doi):
    t = fetch("https://api.openalex.org/works/doi:" + urllib.parse.quote(doi, safe="/") + "?select=abstract_inverted_index", tries=1)
    if t.startswith("ERROR"):
        return None
    inv = (json.loads(t) or {}).get("abstract_inverted_index") or {}
    pos = sorted((p, w) for w, ps in inv.items() for p in ps)
    return " ".join(w for _, w in pos) or None


def s2(doi):
    t = fetch("https://api.semanticscholar.org/graph/v1/paper/DOI:" + urllib.parse.quote(doi, safe="/") + "?fields=abstract", tries=4, wait=8)
    if t.startswith("ERROR"):
        return None
    return clean((json.loads(t) or {}).get("abstract")) or None


refs = json.load(io.open(os.path.join(D, "refs-final.json"), encoding="utf-8"))
out = []
for key, doi in WORKS:
    if key in refs and refs[key].get("via") != "fiction":
        raise SystemExit("key in use: " + key)
    rec, ab = crossref(doi)
    if rec is None:
        print(key, "no Crossref record for", doi)
        continue
    src = "Crossref" if ab else None
    if not ab:
        ab = openalex(doi)
        src = "OpenAlex" if ab else None
    if not ab:
        time.sleep(3)
        ab = s2(doi)
        src = "Semantic Scholar" if ab else None
    rec.update(key=key, read="A" if ab else "R", via="fiction", abstract_from=src)
    rec.update(FIX.get(key, {}))
    refs[key] = rec
    print("%-7s %s | %s | %s | %s | %s | abstract: %s" % (key, ", ".join(rec["authors"])[:60], rec["title"][:70], rec["container"][:50], rec["year"], rec["pages"], src))
    out.append("## %s  %s\n%s\n%s\nabstract (%s): %s\n" % (key, doi, ", ".join(rec["authors"]), rec["title"], src, ab or "none on file"))
    time.sleep(1)
json.dump(refs, io.open(os.path.join(D, "refs-final.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
io.open(os.path.join(D, "fiction-abstracts.txt"), "w", encoding="utf-8", newline="\n").write("\n".join(out))
print("written:", len(out), "records")
