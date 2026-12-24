"""Second pass of the search: the OpenAlex queries that were throttled, and Crossref and Semantic
Scholar in the place of DBLP, which answers scripts with a bot check (recorded as such, not worked
around). State (candidates.json, search-ledger.json) is loaded and extended.

usage: python -I lr_search2.py OUT_DIR
"""
import datetime
import json
import os
import re
import sys
import time
import urllib.parse
import urllib.request

sys.stdout.reconfigure(encoding="utf-8", errors="replace")
OUT = sys.argv[1]
UA = {"User-Agent": "literature-review-script (generic client)"}
ledger = json.load(open(os.path.join(OUT, "search-ledger.json"), encoding="utf-8"))
cands = json.load(open(os.path.join(OUT, "candidates.json"), encoding="utf-8"))


def norm(title):
    return re.sub(r"[^a-z0-9]+", " ", (title or "").lower()).strip()


records = {}
for r in cands:
    d = (r.get("doi") or "").lower().replace("https://doi.org/", "")
    if d:
        records[d] = r
    records.setdefault("t:" + norm(r.get("title")), r)


def add(rec, theme, query, db):
    d = (rec.get("doi") or "").lower().replace("https://doi.org/", "")
    tkey = "t:" + norm(rec.get("title"))
    if tkey == "t:":
        return
    cur = (records.get(d) if d else None) or records.get(tkey)
    if cur is None:
        rec["found_by"] = []
        cands.append(rec)
        cur = rec
        if d:
            records[d] = rec
        records[tkey] = rec
    cur["found_by"].append([theme[:2], db, query])
    for k in ("abstract", "doi", "cited", "venue"):
        if not cur.get(k) and rec.get(k):
            cur[k] = rec[k]


def fetch(url, tries=5, wait=6):
    err = ""
    for k in range(tries):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=60) as r:
                return r.read().decode("utf-8", "replace")
        except Exception as e:
            err = "%s %s" % (type(e).__name__, e)
            time.sleep(wait * (k + 1))
    return "ERROR " + err


def abstract_of(w):
    inv = w.get("abstract_inverted_index") or {}
    return " ".join(t for _, t in sorted((p, t) for t, ps in inv.items() for p in ps))


stamp = lambda: datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

# 1. OpenAlex queries that failed
failed = [l for l in ledger if l["database"] == "OpenAlex" and "error" in l]
ledger = [l for l in ledger if not (l["database"] == "OpenAlex" and "error" in l)]
for l in failed:
    txt = fetch(l["url"])
    try:
        j = json.loads(txt)
        res = j.get("results", [])
        for w in res:
            add(dict(title=w.get("title"), year=w.get("publication_year"), doi=w.get("doi"),
                     authors=[a["author"]["display_name"] for a in w.get("authorships", [])][:8],
                     venue=((w.get("primary_location") or {}).get("source") or {}).get("display_name"),
                     type=w.get("type"), cited=w.get("cited_by_count"), openalex=w.get("id"), abstract=abstract_of(w)), l["theme"], l["query"], "OpenAlex")
        ledger.append(dict(time=stamp(), database="OpenAlex", theme=l["theme"], query=l["query"], url=l["url"], returned=len(res), total=(j.get("meta") or {}).get("count")))
    except Exception as e:
        ledger.append(dict(time=stamp(), database="OpenAlex", theme=l["theme"], query=l["query"], url=l["url"], error=txt[:120]))
    time.sleep(1.5)

# 2. DBLP: keep one ledger line that says why it is not used
dblp = [l for l in ledger if l["database"] == "DBLP"]
ledger = [l for l in ledger if l["database"] != "DBLP"]
ledger.append(dict(time=stamp(), database="DBLP", note="%d queries sent; every answer was a page that checks for bots, not data. Not used." % len(dblp)))

# 3. Crossref and Semantic Scholar for the queries that were meant for DBLP, and for every query of T6 and T7
qs = [(l["theme"], l["query"]) for l in dblp]
seen = set(qs)
for l in failed:
    if l["theme"][:2] in ("T6", "T7") and (l["theme"], l["query"]) not in seen:
        qs.append((l["theme"], l["query"]))
        seen.add((l["theme"], l["query"]))
for theme, q in qs:
    url = "https://api.crossref.org/works?rows=10&select=DOI,title,author,issued,container-title,type,is-referenced-by-count,abstract&query.bibliographic=" + urllib.parse.quote(q)
    txt = fetch(url, tries=3, wait=4)
    try:
        items = json.loads(txt)["message"]["items"]
        for m in items:
            ab = re.sub(r"<[^>]+>", " ", m.get("abstract") or "")
            add(dict(title=(m.get("title") or [""])[0], year=((m.get("issued") or {}).get("date-parts") or [[None]])[0][0],
                     doi="https://doi.org/" + m["DOI"] if m.get("DOI") else None,
                     authors=[(a.get("given", "") + " " + a.get("family", "")).strip() for a in m.get("author", [])][:8],
                     venue=(m.get("container-title") or [""])[0], type=m.get("type"), cited=m.get("is-referenced-by-count"), abstract=" ".join(ab.split())), theme, q, "Crossref")
        ledger.append(dict(time=stamp(), database="Crossref", theme=theme, query=q, url=url, returned=len(items)))
    except Exception as e:
        ledger.append(dict(time=stamp(), database="Crossref", theme=theme, query=q, url=url, error=txt[:120]))
    time.sleep(0.6)
    url = "https://api.semanticscholar.org/graph/v1/paper/search?limit=10&fields=title,year,venue,externalIds,abstract,citationCount,authors&query=" + urllib.parse.quote(q)
    txt = fetch(url, tries=2, wait=8)
    try:
        data = json.loads(txt).get("data") or []
        for m in data:
            doi = (m.get("externalIds") or {}).get("DOI")
            add(dict(title=m.get("title"), year=m.get("year"), doi="https://doi.org/" + doi if doi else None, arxiv=(m.get("externalIds") or {}).get("ArXiv"),
                     authors=[a.get("name") for a in m.get("authors", [])][:8], venue=m.get("venue"), type="paper", cited=m.get("citationCount"), abstract=" ".join((m.get("abstract") or "").split())), theme, q, "SemanticScholar")
        ledger.append(dict(time=stamp(), database="SemanticScholar", theme=theme, query=q, url=url, returned=len(data)))
    except Exception as e:
        ledger.append(dict(time=stamp(), database="SemanticScholar", theme=theme, query=q, url=url, error=txt[:120]))
    time.sleep(3.2)

json.dump(ledger, open(os.path.join(OUT, "search-ledger.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
json.dump(cands, open(os.path.join(OUT, "candidates.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
for db in ("OpenAlex", "arXiv", "Crossref", "SemanticScholar"):
    ls = [l for l in ledger if l["database"] == db]
    print("  %-16s queries %3d returned %4d errors %d" % (db, len(ls), sum(l.get("returned") or 0 for l in ls), sum(1 for l in ls if "error" in l)))
print("unique candidates:", len(cands))
