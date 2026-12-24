"""Third pass of the search: HAL (api.archives-ouvertes.fr) and zbMATH Open (api.zbmath.org), two
open databases that cover the theory of cellular automata well. Results go to their own file
(candidates-hal-zbmath.json) and their own ledger part, to be merged after the running extraction.

usage: python -I lr_search3.py OUT_DIR
"""
import datetime
import json
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

sys.stdout.reconfigure(encoding="utf-8", errors="replace")
OUT = sys.argv[1]
UA = {"User-Agent": "literature-review-script (generic client)"}
stamp = lambda: datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

QUERIES = {
    "T0 circuits and compilers in cellular automata": [
        "logic synthesis cellular automata",
        "logic circuits Game of Life construction",
        "von Neumann cellular automaton signal crossing",
        "Wireworld",
        "collision-based computing logic gates cellular automata",
        "delay-insensitive circuits asynchronous cellular automata",
        "embedding circuits cellular automaton wires gates",
        "compiler cellular automaton configuration circuit",
    ],
    "T2 libraries and gates found by search": [
        "SAT solver Game of Life patterns search",
        "automatic search gliders cellular automata",
        "exact synthesis SAT Boolean circuits",
    ],
    "T3 speed of logic and real-time computation": [
        "real-time cellular automata language recognition",
        "linear speed-up cellular automata",
        "signals cellular automata speed",
        "firing squad synchronization minimal time",
        "cellular automata Boolean functions computation time bound",
        "two-dimensional cellular automata real time von Neumann neighbourhood",
    ],
    "T6 universality of rules": [
        "intrinsic universality cellular automata",
        "universality cellular automata survey",
        "small universal cellular automata",
        "universal cellular automaton von Neumann neighbourhood states",
        "Turing universality Game of Life proof",
        "decidability universality cellular automata",
        "Banks universal cellular automaton",
    ],
    "T7 construction and self-reproduction": [
        "self-reproducing cellular automata universal constructor",
        "von Neumann self-reproducing automaton",
        "construction universality cellular automata",
    ],
    "T1 synthesis and physical design with proofs": [
        "formally verified logic synthesis",
        "certified hardware synthesis proof assistant",
        "certificates model checking hardware",
    ],
}


def fetch(url, tries=3, wait=5):
    err = ""
    for k in range(tries):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=60) as r:
                return r.read().decode("utf-8", "replace")
        except urllib.error.HTTPError as e:
            err = "HTTP %d" % e.code
            time.sleep(wait * (k + 1))
        except Exception as e:
            err = type(e).__name__
            time.sleep(wait)
    return "ERROR " + err


def norm(t):
    return re.sub(r"[^a-z0-9]+", " ", (t or "").lower()).strip()


records, ledger = {}, []


def add(rec, theme, q, db):
    k = norm(rec.get("title"))
    if not k:
        return
    cur = records.get(k)
    if cur is None:
        rec["found_by"] = []
        records[k] = rec
        cur = rec
    cur["found_by"].append([theme[:2], db, q])
    for f in ("abstract", "doi", "review"):
        if not cur.get(f) and rec.get(f):
            cur[f] = rec[f]


def first(x):
    return x[0] if isinstance(x, list) and x else (x if isinstance(x, str) else "")


n = 0
for theme, qs in QUERIES.items():
    for q in qs:
        n += 1
        slug = "h%02d_%s" % (n, re.sub(r"[^a-z0-9]+", "-", q.lower())[:44])
        # HAL
        url = ("https://api.archives-ouvertes.fr/search/?wt=json&rows=12&fl=title_s,authFullName_s,producedDateY_i,doiId_s,abstract_s,uri_s,journalTitle_s,conferenceTitle_s,docType_s&q="
               + urllib.parse.quote(q))
        txt = fetch(url)
        open(os.path.join(OUT, "raw", slug + "_hal.json"), "w", encoding="utf-8").write(txt)
        try:
            j = json.loads(txt)["response"]
            for d in j.get("docs", []):
                doi = d.get("doiId_s")
                add(dict(title=first(d.get("title_s")), year=d.get("producedDateY_i"), doi=("https://doi.org/" + doi) if doi else None,
                         authors=(d.get("authFullName_s") or [])[:8], venue=d.get("journalTitle_s") or d.get("conferenceTitle_s") or "HAL",
                         type=d.get("docType_s"), cited=None, url=d.get("uri_s"), abstract=" ".join(first(d.get("abstract_s")).split())), theme, q, "HAL")
            ledger.append(dict(time=stamp(), database="HAL", theme=theme, query=q, url=url, returned=len(j.get("docs", [])), total=j.get("numFound")))
        except Exception as e:
            ledger.append(dict(time=stamp(), database="HAL", theme=theme, query=q, url=url, error=txt[:100]))
        time.sleep(0.8)
        # zbMATH Open
        url = "https://api.zbmath.org/v1/document/_search?results_per_page=12&search_string=" + urllib.parse.quote(q)
        txt = fetch(url)
        open(os.path.join(OUT, "raw", slug + "_zbmath.json"), "w", encoding="utf-8").write(txt)
        try:
            j = json.loads(txt)
            res = j.get("result") or []
            for d in res:
                title = ((d.get("title") or {}).get("title")) or ""
                links = d.get("links") or []
                doi = next((l.get("identifier") for l in links if l.get("type") == "doi"), None)
                authors = [a.get("name") for a in ((d.get("contributors") or {}).get("authors") or [])][:8]
                src = (d.get("source") or {})
                venue = src.get("source") or ""
                ed = d.get("editorial_contributions") or []
                review = " ".join((ed[0].get("text") or "").split()) if ed else ""
                add(dict(title=title, year=int(d["year"]) if str(d.get("year") or "").isdigit() else None, doi=("https://doi.org/" + doi) if doi else None,
                         authors=authors, venue=venue[:120], type=(d.get("document_type") or {}).get("description"), cited=None,
                         zbl=d.get("identifier") or d.get("id"), abstract="", review=review[:3000]), theme, q, "zbMATH Open")
            ledger.append(dict(time=stamp(), database="zbMATH Open", theme=theme, query=q, url=url, returned=len(res), total=(j.get("status") or {}).get("nr_total_results")))
        except Exception as e:
            ledger.append(dict(time=stamp(), database="zbMATH Open", theme=theme, query=q, url=url, error=(txt[:100] + " | " + str(e)[:60])))
        time.sleep(0.8)

uniq = list(records.values())
json.dump(uniq, open(os.path.join(OUT, "candidates-hal-zbmath.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
json.dump(ledger, open(os.path.join(OUT, "search-ledger-hal-zbmath.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
for db in ("HAL", "zbMATH Open"):
    ls = [l for l in ledger if l["database"] == db]
    print("  %-12s queries %3d returned %4d errors %d" % (db, len(ls), sum(l.get("returned") or 0 for l in ls), sum(1 for l in ls if "error" in l)))
    for l in ls:
        if "error" in l:
            print("     ", l["query"][:40], "|", l["error"][:90]); break
print("unique:", len(uniq))
