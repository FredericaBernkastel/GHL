"""Fourth pass: the records that the user exported from zbMATH Open by hand (sources/zbmath/*.bib).
The titles were screened by reading; this script completes the records that passed: a DOI by a
title lookup in Crossref where zbMATH gives none, and an abstract from Crossref, Semantic Scholar
(single lookups, slowly) or DataCite.

usage: python -I -X utf8 tools/lr_zbmath.py        (from logic-synthesis/research)
"""
import io
import json
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
D = os.path.join(HERE, "sources", "litreview")
UA = {"User-Agent": "literature-review-script (generic client)"}
pool = json.load(io.open(os.path.join(D, "screen-pool-zbmath.json"), encoding="utf-8"))


def fetch(url, tries=3, wait=6):
    err = ""
    for k in range(tries):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=50) as r:
                return r.read().decode("utf-8", "replace")
        except urllib.error.HTTPError as e:
            err = "HTTP %d" % e.code
            if e.code == 404:
                break
            time.sleep(wait * (k + 1))
        except Exception as e:
            err = type(e).__name__
            time.sleep(wait)
    return "ERROR " + err


def clean(s):
    s = re.sub(r"\\[`'\"^~vcuH]\s*\{?\\?([A-Za-z])\}?", r"\1", s or "")
    return re.sub(r"[{}\\$]", "", s).strip()


def norm(s):
    return re.sub(r"[^a-z0-9]+", " ", clean(s).lower()).strip()


got_doi = got_abs = 0
for x in pool:
    if x.get("title_screen") != "pass":
        continue
    x["title_clean"] = clean(x.get("title"))
    fam = clean((x.get("author") or "").split(" and ")[0].split(",")[0])
    if not x.get("doi") and not x.get("no_lookup"):
        t = fetch("https://api.crossref.org/works?rows=5&select=DOI,title,author,abstract&query.bibliographic=" + urllib.parse.quote(x["title_clean"] + " " + fam))
        try:
            for m in json.loads(t)["message"]["items"]:
                wq, wt = set(norm(x["title"]).split()), set(norm((m.get("title") or [""])[0]).split())
                names = " ".join(a.get("family", "") for a in m.get("author", [])).lower()
                if wq and len(wq & wt) >= 0.8 * len(wq) and (not fam or fam.lower()[:5] in names):
                    x["doi"] = m["DOI"]
                    x["doi_from"] = "Crossref title lookup"
                    got_doi += 1
                    if m.get("abstract"):
                        x["abstract"] = " ".join(re.sub(r"<[^>]+>", " ", m["abstract"]).split())
                    break
        except Exception:
            pass
        time.sleep(0.5)
    doi = x.get("doi")
    if doi and not x.get("abstract"):
        if doi.lower().startswith("10.4230/"):
            t = fetch("https://api.datacite.org/dois/" + urllib.parse.quote(doi, safe="/"))
            try:
                ds = json.loads(t)["data"]["attributes"].get("descriptions") or []
                if ds:
                    x["abstract"] = " ".join(ds[0].get("description", "").split())
                    x["abstract_from"] = "DataCite"
            except Exception:
                pass
        if not x.get("abstract") and not x.get("crossref_tried"):
            x["crossref_tried"] = True
            t = fetch("https://api.crossref.org/works/" + urllib.parse.quote(doi, safe="/"))
            try:
                ab = json.loads(t)["message"].get("abstract")
                if ab:
                    x["abstract"] = " ".join(re.sub(r"<[^>]+>", " ", ab).split())
                    x["abstract_from"] = "Crossref"
            except Exception:
                pass
            time.sleep(0.3)
        if not x.get("abstract") and not x.get("s2_tried"):
            x["s2_tried"] = True
            t = fetch("https://api.semanticscholar.org/graph/v1/paper/DOI:" + urllib.parse.quote(doi, safe="/") + "?fields=title,abstract,externalIds", tries=4, wait=8)
            try:
                m = json.loads(t)
                if m.get("abstract"):
                    x["abstract"] = " ".join(m["abstract"].split())
                    x["abstract_from"] = "Semantic Scholar"
                if (m.get("externalIds") or {}).get("ArXiv"):
                    x["arxiv"] = m["externalIds"]["ArXiv"]
            except Exception:
                x["abstract_fetch"] = t[:60]
            time.sleep(3.4)
    if x.get("abstract"):
        got_abs += 1
json.dump(pool, io.open(os.path.join(D, "screen-pool-zbmath.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
sel = [x for x in pool if x.get("title_screen") == "pass"]
print("passed titles:", len(sel), "| DOIs found by lookup:", got_doi, "| with abstract:", got_abs)
out = []
for x in sel:
    out.append("z%d|%s|%s|%s|%s\n   %s" % (x["z"], x.get("year"), clean(x.get("author", ""))[:50], x["title_clean"][:110], x.get("doi") or "no DOI", (x.get("abstract") or "[NO ABSTRACT]")[:1500]))
io.open(os.path.join(D, "zbmath-abstracts.txt"), "w", encoding="utf-8", newline="\n").write("\n".join(out) + "\n")
