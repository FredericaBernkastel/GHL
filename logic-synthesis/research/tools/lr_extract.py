"""Phase 3/4 of the review: record the abstract screening, add works found by following citations
and web leads (looked up in Crossref by title), and fetch the abstracts that are still missing,
one work at a time, from Semantic Scholar (single lookups by DOI, slowly) and arXiv.

usage: python -I lr_extract.py OUT_DIR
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
import xml.etree.ElementTree as ET

sys.stdout.reconfigure(encoding="utf-8", errors="replace")
OUT = sys.argv[1]
UA = {"User-Agent": "literature-review-script (generic client)"}
pool = json.load(open(os.path.join(OUT, "screen-pool.json"), encoding="utf-8"))
ledger = json.load(open(os.path.join(OUT, "search-ledger.json"), encoding="utf-8"))
stamp = lambda: datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

INCLUDE = {
    "A": "1 2 5 8 9 17 35 46 48 51 58 59 62 66 69 90 92 96 110 116 127 133 136 138 142 150 155 158",
    "B": "7 14 20 21 22 28 31 76 170 182 413 414 420 454 455 466 44",
    "C": "192 196 204 205 211 212 213 214 215 217 218 221 223 239 249 254 256 262 267 269 279 285 360 367 384 387 390 409",
    "D": "135 416 417 424 431 433 435 444 447 448 460 464 498 510 588 848",
    "E": "533 534 535 546 562 567 569 575 576 578 606 608",
    "F": "636 637 638 639 641 643 649 650 652 656 669 673 674 676 679 680 682 687 691 706 822",
    "G": "474 730 731 732 733 735 736 737 738 740 741 742 753 761 762 763 765 767 787 794 799 821",
    "H": "16 537 836 838 842 843 845 847 849 853 862 865 868 876 881 889 911",
    "I": "52 67 115 913 914 916 918 920 921 934 943",
}
THEME = {"A": "circuits and compilers in cellular automata", "B": "design automation for field-coupled nanocomputing",
         "C": "synthesis with proofs and certificates", "D": "cells, gates and patterns found by search",
         "E": "real time and the speed of computation in cellular automata", "F": "mapping, retiming and placement together",
         "G": "pipelining where paths must balance", "H": "universality of rules", "I": "construction and self-reproduction"}
inc = {}
for k, v in INCLUDE.items():
    for s in v.split():
        inc[int(s)] = k
for r in pool:
    if r["title_screen"] != "pass":
        continue
    if r["s"] in inc:
        r["abstract_screen"] = "pass"
        r["group"] = inc[r["s"]]
    else:
        r["abstract_screen"] = "excluded: outside the questions on a reading of the abstract, or a narrower duplicate of an included work"

CHAIN = [
    ("A", "Generalised von Neumann's Automata", "Nobili"),
    ("A", "Signal crossing solutions in von Neumann self-replicating cellular automata", "Buckley"),
    ("A", "Reconfigurable asynchronous logic automata", "Gershenfeld"),
    ("A", "The Game of Life: universality revisited", "Durand"),
    ("C", "Verification of FPGA layout generators in higher-order logic", "Pell"),
    ("C", "Finding and understanding bugs in FPGA place-and-route engines", ""),
    ("C", "A verified optimizer for quantum circuits", "Hietala"),
    ("C", "Verified compilation of space-efficient reversible circuits", "Amy"),
    ("C", "Verified compilation on a verified processor", ""),
    ("G", "Irredundant buffer and splitter insertion and scheduling-based optimization for AQFP circuits", "Lee"),
    ("B", "An exact method for design exploration of quantum-dot cellular automata", "Walter"),
    ("D", "Verified Model Checking / A verified SAT solver framework with learn, forget, restart, and incrementality", "Blanchette"),
    ("D", "DRAT-trim: Efficient checking and trimming using expressive clausal proofs", "Wetzler"),
    ("D", "Efficient certified RAT verification", "Cruz-Filipe"),
    ("D", "cake_lpr: Verified propagation redundancy checking in CakeML", "Tan"),
    ("D", "Counterexample-guided inductive synthesis / Combinatorial sketching for finite programs", "Solar-Lezama"),
    ("F", "Retiming synchronous circuitry", "Leiserson"),
    ("E", "Signals in one-dimensional cellular automata", "Mazoyer"),
]


def fetch(url, tries=4, wait=5):
    err = ""
    for k in range(tries):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=60) as r:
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


def norm(t):
    return re.sub(r"[^a-z0-9]+", " ", (t or "").lower()).strip()


have = {norm(r.get("title")) for r in pool}
nexts = max(r["s"] for r in pool) + 1
for grp, title, author in CHAIN:
    q = title.split(" / ")[-1]
    url = "https://api.crossref.org/works?rows=5&select=DOI,title,author,issued,container-title,type,is-referenced-by-count,abstract&query.bibliographic=" + urllib.parse.quote(q + " " + author)
    txt = fetch(url)
    try:
        items = json.loads(txt)["message"]["items"]
    except Exception:
        ledger.append(dict(time=stamp(), database="Crossref", theme="chain", query=q, url=url, error=txt[:100]))
        continue
    hit = None
    for m in items:
        t = (m.get("title") or [""])[0]
        names = " ".join(a.get("family", "") for a in m.get("author", []))
        wq, wt = set(norm(q).split()), set(norm(t).split())
        if len(wq & wt) >= 0.7 * len(wq) and (not author or author.lower() in names.lower()):
            hit = m
            break
    ledger.append(dict(time=stamp(), database="Crossref", theme="chain (a work named by an included source or by a web search)", query=q + " " + author, url=url, returned=len(items), matched=bool(hit)))
    if not hit:
        print("chain: NOT FOUND", q)
        continue
    t = (hit.get("title") or [""])[0]
    if norm(t) in have:
        for r in pool:
            if norm(r.get("title")) == norm(t):
                r["abstract_screen"] = "pass"; r["group"] = grp; r.setdefault("title_screen", "pass"); r["title_screen"] = "pass"
        print("chain: already in pool", t[:70])
        continue
    ab = " ".join(re.sub(r"<[^>]+>", " ", hit.get("abstract") or "").split())
    rec = dict(title=t, year=((hit.get("issued") or {}).get("date-parts") or [[None]])[0][0], doi="https://doi.org/" + hit["DOI"],
               authors=[(a.get("given", "") + " " + a.get("family", "")).strip() for a in hit.get("author", [])][:8],
               venue=(hit.get("container-title") or [""])[0], type=hit.get("type"), cited=hit.get("is-referenced-by-count"), abstract=ab,
               found_by=[["ch", "Crossref", q]], themes=["chain"], s=nexts, title_screen="pass", abstract_screen="pass", group=grp)
    nexts += 1
    pool.append(rec)
    have.add(norm(t))
    print("chain: added", rec["s"], rec["year"], t[:80])
    time.sleep(0.5)

included = [r for r in pool if r.get("abstract_screen") == "pass"]
need = [r for r in included if not (r.get("abstract") or "").strip()]
print("included:", len(included), "| abstracts to fetch:", len(need))
got = 0
for r in need:
    doi = (r.get("doi") or "").replace("https://doi.org/", "")
    txt = ""
    if doi:
        txt = fetch("https://api.semanticscholar.org/graph/v1/paper/DOI:" + urllib.parse.quote(doi, safe="/") + "?fields=title,abstract,externalIds,citationCount,tldr", tries=4, wait=8)
    elif r.get("arxiv"):
        txt = fetch("https://api.semanticscholar.org/graph/v1/paper/ARXIV:" + r["arxiv"] + "?fields=title,abstract,externalIds,citationCount,tldr", tries=3, wait=8)
    try:
        m = json.loads(txt)
        if m.get("abstract"):
            r["abstract"] = " ".join(m["abstract"].split()); r["abstract_from"] = "Semantic Scholar"; got += 1
        elif (m.get("tldr") or {}).get("text"):
            r["tldr"] = m["tldr"]["text"]
        ax = (m.get("externalIds") or {}).get("ArXiv")
        if ax:
            r["arxiv"] = ax
    except Exception:
        r["abstract_fetch"] = txt[:60]
    time.sleep(3.4)
# arXiv for those that have an arXiv id and still no abstract
for r in need:
    if (r.get("abstract") or "").strip() or not r.get("arxiv"):
        continue
    txt = fetch("http://export.arxiv.org/api/query?id_list=" + r["arxiv"])
    try:
        e = ET.fromstring(txt).find("{http://www.w3.org/2005/Atom}entry")
        s = " ".join(e.findtext("{http://www.w3.org/2005/Atom}summary", "").split())
        if s:
            r["abstract"] = s; r["abstract_from"] = "arXiv"; got += 1
    except Exception:
        pass
    time.sleep(3.1)
ledger.append(dict(time=stamp(), database="Semantic Scholar, arXiv", note="single lookups by DOI or arXiv number for the abstracts of %d included works that had none; %d found" % (len(need), got)))
json.dump(ledger, open(os.path.join(OUT, "search-ledger.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
json.dump(pool, open(os.path.join(OUT, "screen-pool.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
still = [r for r in included if not (r.get("abstract") or "").strip()]
print("abstracts fetched:", got, "| included still without abstract:", len(still))
for r in still:
    print("   no abstract:", r["s"], r.get("year"), (r.get("title") or "")[:70], "| tldr" if r.get("tldr") else "")
