"""Bibliographic records of the works the review cites, taken from Crossref (by DOI) or arXiv, not
typed: key -> record. Writes refs.json and a formatted list to check by eye.

usage: python -I lr_refs.py OUT_DIR
"""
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
pool = {r["s"]: r for r in json.load(open(os.path.join(OUT, "screen-pool.json"), encoding="utf-8"))}

# key: (pool number or None, how it was read, explicit DOI or None)
#   F = full text read by an assistant reader, A = abstract, R = record only
K = {
    # A. circuits and compilers in cellular automata
    "Muk68": (110, "A"), "Wai74": (69, "A"), "Sig89": (92, "A"), "Pes95": (916, "A"), "Ren11": (51, "A"), "Ren15": (17, "A"),
    "Renn04": (158, "A"), "Hut10": (66, "A"), "GDC10": (962, "F"), "LAP03": (62, "A"), "TIP06a": (96, "A"), "XLC19": (865, "A"),
    "Neh03": (5, "A"), "BH25": (150, "A"), "Myr23": (223, "A"), "SB08": (9, "A"), "GW17": (127, "A"), "GW19": (889, "A"),
    "BM05": (961, "R"), "Cod68": (914, "R"),
    # B. field-coupled nanocomputing
    "WWS19b": (14, "A"), "WHW21": (76, "F"), "WWS20": (28, "F"), "HWW24a": (21, "A"), "HWS24": (22, "A"), "HWW25": (31, "A"),
    "WNW22": (413, "A"), "LNF22": (414, "A"), "DWW23": (454, "F"), "DWN25": (420, "F"), "HWW24b": (455, "A"), "FFN21": (466, "A"),
    "RLN04": (20, "A"), "LXM26": (182, "A"), "GSM26": (170, "A"), "NK01": (799, "F"),
    # C. proofs and certificates
    "AL91": (212, "A"), "Pel06": (964, "R"), "GIO06": (254, "A"), "SOI07": (256, "A"), "BC13": (205, "A"), "Loo21": (262, "F"),
    "HPR21": (239, "A"), "HW24": (214, "A"), "CMBK07": (211, "F"), "DKP09": (204, "A"), "IPW17": (285, "A"), "YBH21": (192, "F"),
    "YFB22": (269, "A"), "FYP25": (213, "A"), "FY26": (218, "A"), "SS26": (196, "F"), "CCP26": (390, "A"), "SKC24": (267, "A"),
    "CDW26": (965, "F"), "ZXL25": (360, "A"), "HRH21": (966, "F"), "ARS17": (967, "A"), "CHH17": (971, "A"), "Mah26": (367, "A"),
    # D. cells, gates and patterns by search
    "CCTP08": (588, "A"), "HSM18": (444, "A"), "TSZ17": (464, "A"), "PZY25": (498, "A"), "PLK20": (448, "A"), "CHS19": (435, "A"),
    "JK21": (416, "A"), "CSC24": (460, "A"), "Epp02": (447, "A"), "NH21": (510, "R"), "BCJ23": (417, "A"), "Nie03": (848, "A"),
    # E. real time
    "KM06": (575, "A"), "GP15": (535, "A"), "Mod20": (606, "A"), "CGL17": (608, "A"), "GMRT11": (533, "A"), "Smi72": (534, "R"),
    "MR92": (546, "R"), "Ter96": (569, "R"), "Ter12": (578, "R"), "MT99": (975, "R"),
    # F. mapping, retiming, placement
    "CY03": (636, "A"), "LSP97": (638, "A"), "TSO94": (639, "A"), "LSH11": (641, "A"), "NK01b": (643, "A"), "SB02": (650, "A"),
    "CL04": (652, "A"), "EH08": (656, "F"), "LPF99": (669, "A"), "CM05": (673, "A"), "WRJ23": (687, "A"), "PLL24": (822, "A"),
    "ALR26": (649, "A"),
    # G. balancing
    "ZDT17": (737, "F"), "MVA21": (733, "A"), "CCR19": (735, "A"), "LRD22": (736, "A"), "HCT21": (738, "A"), "TD23": (740, "A"),
    "BD24": (741, "A"), "AB24": (731, "A"), "LRD21": (742, "A"), "KP18": (762, "A"), "MPS22": (767, "A"), "MD23": (474, "A"),
    "TD24": (787, "A"), "BLT24": (794, "F"), "PSP19": (821, "A"), "BYD24": (732, "A"), "KK03": (765, "A"),
    # H. universality
    "Oll08": (16, "A"), "Coo04": (537, "A"), "GG01": (868, "A"), "BMO18": (881, "A"), "RT24": (862, "A"), "Oll02": (853, "R"),
    "NW06": (849, "R"), "BR21": (842, "R"), "IKI22": (911, "R"),
    # I. construction
    "TIP06b": (921, "A"), "LAP07": (913, "A"), "MI96": (52, "A"), "RMS00": (115, "A"), "SN24": (67, "A"), "RCL98": (920, "R"),
}
EXTRA_DOI = {  # works not in the pool, by DOI
    "CCT06": ("10.1109/ICCAD.2006.320052", "F"),
}
EXTRA_ARXIV = {"KAH26": ("2609.00065", "A")}


def fetch(url, tries=3):
    for k in range(tries):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=40) as r:
                return r.read().decode("utf-8", "replace")
        except urllib.error.HTTPError as e:
            if e.code == 404:
                return "ERROR 404"
            time.sleep(3 * (k + 1))
        except Exception:
            time.sleep(3)
    return "ERROR"


def initials(given):
    parts = re.split(r"[\s]+", (given or "").strip())
    out = []
    for p in parts:
        if not p:
            continue
        out.append("-".join(q[0] + "." for q in p.split("-") if q))
    return " ".join(out)


def crossref(doi):
    t = fetch("https://api.crossref.org/works/" + urllib.parse.quote(doi, safe="/"))
    if t.startswith("ERROR"):
        return None
    m = json.loads(t)["message"]
    year = None
    for f in ("published-print", "issued", "published-online", "created"):
        dp = (m.get(f) or {}).get("date-parts") or [[None]]
        if dp[0][0]:
            year = dp[0][0]
            break
    return dict(authors=[(initials(a.get("given")) + " " + a.get("family", "")).strip() if a.get("family") else a.get("name", "") for a in m.get("author", [])],
                title=re.sub(r"\s+", " ", re.sub(r"<[^>]+>", "", (m.get("title") or [""])[0])).strip(), container=(m.get("container-title") or [""])[0],
                volume=m.get("volume"), issue=m.get("issue"), pages=m.get("page"), article=m.get("article-number"), year=year,
                publisher=m.get("publisher"), type=m.get("type"), doi=m.get("DOI"), editors=[e.get("family") for e in m.get("editor", [])][:3])


def arxiv(aid):
    t = fetch("http://export.arxiv.org/api/query?id_list=" + aid)
    try:
        ns = {"a": "http://www.w3.org/2005/Atom", "x": "http://arxiv.org/schemas/atom"}
        e = ET.fromstring(t).find("a:entry", ns)
        names = [x.findtext("a:name", "", ns) for x in e.findall("a:author", ns)]
        fm = []
        for n in names:
            p = n.split()
            fm.append((" ".join(q[0] + "." for q in p[:-1]) + " " + p[-1]).strip())
        return dict(authors=fm, title=" ".join(e.findtext("a:title", "", ns).split()), container="arXiv:" + aid, year=int(e.findtext("a:published", "0000", ns)[:4]),
                    volume=None, issue=None, pages=None, article=None, publisher=None, type="preprint", doi=e.findtext("x:doi", None, ns), arxiv=aid,
                    journal_ref=e.findtext("x:journal_ref", None, ns))
    except Exception as ex:
        return None


refs = {}
for key, v in K.items():
    s, read = v[0], v[1]
    r = pool[s]
    doi = (r.get("doi") or "").replace("https://doi.org/", "")
    rec = None
    if doi and "arxiv" not in doi.lower():
        rec = crossref(doi)
        time.sleep(0.25)
    if rec is None:
        aid = r.get("arxiv") or (doi.lower().split("arxiv.")[-1] if "arxiv" in doi.lower() else None)
        if aid:
            rec = arxiv(aid)
            time.sleep(3.1)
    if rec is None:
        rec = dict(authors=r.get("authors") or [], title=r.get("title"), container=r.get("venue"), year=r.get("year"), volume=None, issue=None, pages=None,
                   article=None, publisher=None, type=r.get("type"), doi=doi or None, unverified=True, openalex=r.get("openalex"))
    rec.update(key=key, read=read, s=s, group=r.get("group"), pool_title=r.get("title"), pool_year=r.get("year"))
    refs[key] = rec
for key, (doi, read) in EXTRA_DOI.items():
    rec = crossref(doi) or dict(title="NOT FOUND " + doi, authors=[], unverified=True)
    rec.update(key=key, read=read)
    refs[key] = rec
for key, (aid, read) in EXTRA_ARXIV.items():
    rec = arxiv(aid) or dict(title="NOT FOUND " + aid, authors=[], unverified=True)
    rec.update(key=key, read=read)
    refs[key] = rec
    time.sleep(3.1)
json.dump(refs, open(os.path.join(OUT, "refs.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
for key in sorted(refs, key=str.lower):
    r = refs[key]
    au = ", ".join(r["authors"][:6]) + (" and others" if len(r["authors"]) > 6 else "")
    loc = " ".join(x for x in [str(r.get("volume") or ""), ("(%s)" % r["issue"]) if r.get("issue") else "", ("pp. " + r["pages"]) if r.get("pages") else (("art. " + str(r["article"])) if r.get("article") else "")] if x)
    flag = " !!UNVERIFIED" if r.get("unverified") else ""
    mism = "" if not r.get("pool_title") or re.sub(r"\W+", "", r["title"].lower())[:30] == re.sub(r"\W+", "", r["pool_title"].lower())[:30] else " !!TITLE DIFFERS FROM POOL"
    print("%-7s [%s] %s. %s. | %s | %s | %s | %s | %s%s%s" % (key, r["read"], au, r["title"][:90], (r.get("container") or "")[:70], loc, r.get("year"), r.get("type"), r.get("doi") or r.get("arxiv"), flag, mism))
