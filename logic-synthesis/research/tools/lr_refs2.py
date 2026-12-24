"""Second pass on the bibliographic records: corrections where the Crossref record misleads
(indexing year in place of the year of the conference, affiliations among the authors), records
from DataCite, theses and web pages, and keys renamed to the year of publication. Writes
refs-final.json and refs.md (the reference list and the link definitions of the review).

usage: python -I lr_refs2.py OUT_DIR
"""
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
refs = json.load(open(os.path.join(OUT, "refs.json"), encoding="utf-8"))


def fetch(url):
    for k in range(3):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=40) as r:
                return r.read().decode("utf-8", "replace")
        except urllib.error.HTTPError as e:
            if e.code == 404:
                return "ERROR 404"
            time.sleep(3)
        except Exception:
            time.sleep(3)
    return "ERROR"


def initials(given):
    out = []
    for p in re.split(r"\s+", (given or "").strip()):
        if p:
            out.append("-".join(q[0] + "." for q in p.split("-") if q))
    return " ".join(out)


def crossref(doi):
    t = fetch("https://api.crossref.org/works/" + urllib.parse.quote(doi, safe="/"))
    if t.startswith("ERROR"):
        return None
    m = json.loads(t)["message"]
    year = None
    for f in ("published-print", "issued", "published-online"):
        dp = (m.get(f) or {}).get("date-parts") or [[None]]
        if dp[0][0]:
            year = dp[0][0]
            break
    return dict(authors=[(initials(a.get("given")) + " " + a.get("family", "")).strip() for a in m.get("author", []) if a.get("family")],
                title=re.sub(r"\s+", " ", re.sub(r"<[^>]+>", "", (m.get("title") or [""])[0])).strip(), container=(m.get("container-title") or [""])[0],
                volume=m.get("volume"), issue=m.get("issue"), pages=m.get("page"), year=year, type=m.get("type"), doi=m.get("DOI"))


def crossref_find(title, family):
    t = fetch("https://api.crossref.org/works?rows=5&select=DOI,title,author&query.bibliographic=" + urllib.parse.quote(title + " " + family))
    try:
        for m in json.loads(t)["message"]["items"]:
            if family.lower() in " ".join(a.get("family", "") for a in m.get("author", [])).lower() and title.lower()[:25] in (m.get("title") or [""])[0].lower():
                return m["DOI"]
    except Exception:
        pass
    return None


def datacite(doi):
    t = fetch("https://api.datacite.org/dois/" + urllib.parse.quote(doi, safe="/"))
    try:
        a = json.loads(t)["data"]["attributes"]
        au = []
        for c in a.get("creators", []):
            if c.get("familyName"):
                au.append((initials(c.get("givenName")) + " " + c["familyName"]).strip())
            else:
                n = c.get("name", "")
                if "," in n:
                    fam, giv = [x.strip() for x in n.split(",", 1)]
                    au.append((initials(giv) + " " + fam).strip())
                else:
                    au.append(n)
        cont = a.get("container") or {}
        return dict(authors=au, title=" ".join((a.get("titles") or [{}])[0].get("title", "").split()), container=cont.get("title") or a.get("publisher"),
                    volume=cont.get("volume"), issue=cont.get("issue"), pages=(cont.get("firstPage") + "-" + cont.get("lastPage")) if cont.get("firstPage") and cont.get("lastPage") else None,
                    year=a.get("publicationYear"), type=(a.get("types") or {}).get("resourceTypeGeneral"), doi=doi, publisher=a.get("publisher"))
    except Exception:
        return None


def upd(key, **kw):
    refs[key].update(kw)
    refs[key].pop("unverified", None)


# --- records that Crossref does not hold: DataCite
for key, doi in [("GP15", "10.4230/LIPIcs.STACS.2015.367"), ("YFB22", "10.34727/2022/isbn.978-3-85448-053-2_11"), ("SS26", "10.34727/2026/isbn.978-3-85448-093-8_51")]:
    d = datacite(doi)
    print("DataCite", key, "->", json.dumps(d, ensure_ascii=False)[:400] if d else None)
    if d:
        keep = {k: refs[key].get(k) for k in ("key", "read", "s", "group")}
        if key == "SS26":
            refs[key]["published"] = d
        else:
            refs[key] = dict(d, **keep)
    time.sleep(0.4)

# --- records added here
doi = crossref_find("From molecular interactions to gates: a systematic approach", "Carmona")
print("CCT06 doi:", doi)
refs["CCT06"] = dict(crossref(doi) or {}, key="CCT06", read="F") if doi else dict(key="CCT06", read="F", authors=["J. Carmona", "J. Cortadella", "Y. Takada", "F. Peper"], title="From molecular interactions to gates: a systematic approach", container="IEEE/ACM International Conference on Computer-Aided Design (ICCAD)", year=2006, unverified=True)
for key, doi, read in [("OR11", "10.1016/j.tcs.2010.08.018", "A"), ("Oll12", "10.1007/978-3-540-92910-9_6", "A"), ("RT24a", "10.1016/j.tcs.2024.114511", "A")]:
    c = crossref(doi)
    refs[key] = dict(c, key=key, read=read)
    time.sleep(0.3)
doi = crossref_find("Inductive definitions in logic versus programs of real-time cellular automata", "Grandjean")
print("GGT24 doi:", doi)
if doi:
    refs["GGT24"] = dict(crossref(doi), key="GGT24", read="A")
d = datacite("10.70675/e9553d05z41e5z475aza30fz49293151e3a3")
print("Gra16:", json.dumps(d, ensure_ascii=False)[:300] if d else None)
refs["Gra16"] = dict(d or dict(authors=["A. Grandjean"], title="Reconnaissance de langage en temps réel sur automates cellulaires 2D", year=2016), key="Gra16", read="A", container="Doctoral thesis, Université de Montpellier", url="https://doi.org/10.70675/e9553d05z41e5z475aza30fz49293151e3a3")
refs["The21"] = dict(key="The21", read="A", authors=["G. Theyssier"], title="The Mirage of Universality in Cellular Automata", container="HAL preprint hal-03461942", year=2021, url="https://hal.science/hal-03461942v1")
refs["Agin97"] = dict(key="Agin97", read="A", authors=["R. Agin"], title="Logic simulation on a cellular automata machine", container="Thesis, Massachusetts Institute of Technology", year=1997, url="https://hdl.handle.net/1721.1/43474")
refs["Che09"] = dict(key="Che09", read="F", authors=["K. Chen"], title="Circuit design for logic automata", container="S.M. thesis, Massachusetts Institute of Technology", year=2009, url="https://hdl.handle.net/1721.1/52781")
refs["Bon19"] = dict(key="Bon19", read="A", authors=["J. Bontes"], title="Searching for patterns in Conway's Game of Life", container="Thesis, University of Cape Town", year=2019, url="https://hdl.handle.net/11427/31573")
refs["LN96"] = dict(key="LN96", read="A", authors=["J. D. Lohn", "R. W. Newcomb"], title="Automated discovery of self-replicating structures in cellular space automata models", container="Report (a thesis by its abstract), University of Maryland", year=1996, url="https://hdl.handle.net/1903/468")
refs["QFT"] = dict(key="QFT", read="W", authors=["QuestForTetris (PhiNotPi, El'endia Starman, K Zhang, Muddyfish, Kritixi Lithos, Mego, Quartata)"], title="Tetris write-up", container="GitHub repository, as it stood on 2026-12-24", year=None, url="https://github.com/QuestForTetris/tetris-writeup")
refs["APG"] = dict(key="APG", read="W", authors=["Esolang wiki"], title="APGsembly", container="Wiki page, as it stood on 2026-12-24", year=None, url="https://esolangs.org/wiki/APGsembly")

# --- corrections
upd("AL91", year=1991, container="IEEE International Conference on Computer Design (ICCD)")
upd("NK01", year=2001, container="28th Annual International Symposium on Computer Architecture (ISCA)")
upd("NK01b", year=2001, container="IEEE International Symposium on Circuits and Systems (ISCAS)")
upd("Pel06", year=2006)
upd("Coo04", authors=["M. Cook"])
upd("SB08", authors=["E. Sapin", "L. Bull"])
upd("WNW22", title="Hexagons are the bestagons: design automation for silicon dangling bond logic")
upd("GW17", authors=["J. M. Gómez Soto", "A. Wuensche"])
upd("GW19", authors=["J. M. Gómez Soto", "A. Wuensche"])
upd("Renn04", authors=["J.-P. Rennard"])
upd("CMBK07", pages="600-605")
upd("GDC10", container="ACM SIGPLAN Notices (POPL 2010)")
upd("LAP03", authors=["J. Lee", "S. Adachi", "F. Peper", "K. Morita"], container="Fundamenta Informaticae", volume="58", issue="3-4", pages="295-320", url="https://content.iospress.com/articles/fundamenta-informaticae/fi58-3-4-07")
upd("Oll08", authors=["N. Ollinger"], container="HAL hal-00271840", pages="102-118", url="https://hal.science/hal-00271840")
upd("TSZ17", authors=["E. Testa", "M. Soeken", "O. Zografos", "F. Catthoor", "G. De Micheli"], container="Conference paper, record of EPFL Infoscience", url="https://infoscience.epfl.ch/handle/20.500.14299/143751")
upd("Myr23", container="Talk. Record and abstract at Cassyni")
upd("MVA21", container="TechRxiv preprint")
upd("Epp02", container="More Games of No Chance, Cambridge University Press")
upd("Nie03", title="Synthesis of Complex Life Objects from Gliders", container="New Constructions in Cellular Automata, Oxford University Press")
upd("Cod68", container="Cellular Automata, Academic Press")
upd("Ren15", container="Emergence, Complexity and Computation 18, Springer")
upd("CM05", authors=["M. R. Casu", "L. Macchiarulo"])
upd("PLK20", title="SP&R: Simultaneous Placement and Routing framework for standard cell synthesis in sub-7nm")
if refs["SS26"].get("published"):
    p = refs["SS26"].pop("published")
    upd("SS26", container=(p.get("container") or "Formal Methods in Computer-Aided Design (FMCAD 2026)") + ". arXiv:2607.27498", pages=p.get("pages"), doi_pub=p.get("doi"))

RENAME = {"CHS19": "CHS20", "MD23": "MD24", "DWN25": "DWN26", "Ren15": "Ren16"}
for a, b in RENAME.items():
    refs[b] = refs.pop(a)
    refs[b]["key"] = b

LNCS = {"ARS17": "Computer Aided Verification (CAV 2017)", "BC13": "Computer Aided Verification (CAV 2013)", "CHH17": "Automated Deduction (CADE 26)",
        "FY26": None, "FYP25": None, "NH21": "Advances in Swarm Intelligence (ICSI 2021)", "NW06": None, "Oll02": None, "YBH21": "Computer Aided Verification (CAV 2021)", "BM05": None}


def clean(s):
    return (s or "").replace("&amp;amp;", "&").replace("&amp;", "&").replace("‐", "-").strip()


def fmt(r):
    au = r.get("authors") or []
    a = ", ".join(au[:6]) + (" and others" if len(au) > 6 else "")
    title = clean(r.get("title")).rstrip(".")
    cont = clean(r.get("container"))
    cont = re.sub(r"^(\d{4} )?(\d+(st|nd|rd|th) )", "", cont)
    cont = re.sub(r"^Proceedings of the (\d+(st|nd|rd|th) )?", "", cont)
    if cont == "Lecture Notes in Computer Science" and LNCS.get(r["key"]):
        cont = LNCS[r["key"]] + ", Lecture Notes in Computer Science"
    loc = ""
    if r.get("volume"):
        loc += " " + str(r["volume"])
    if r.get("issue"):
        loc += " (%s)" % r["issue"]
    if r.get("pages"):
        loc += (", " if loc else " ") + "pp. " + str(r["pages"])
    year = r.get("year")
    kind = r.get("type") or ""
    if kind == "preprint" and r.get("arxiv"):
        s = "%s. %s. arXiv:%s, %s." % (a, title, r["arxiv"], year)
    else:
        s = "%s. %s. *%s*%s%s." % (a, title, cont, loc, (", %s" % year) if year else "")
    return s


def link(r):
    if r.get("url"):
        return r["url"]
    if r.get("arxiv") and (r.get("type") == "preprint"):
        return "https://arxiv.org/abs/" + r["arxiv"]
    return "https://doi.org/" + r["doi"]


def wrap(s, width=100, indent="  "):
    out, cur = [], ""
    for w in s.split(" "):
        pre = indent if out else ""
        if cur and len(pre + cur + " " + w) > width:
            out.append(pre + cur)
            cur = w
        else:
            cur = (cur + " " + w) if cur else w
    out.append((indent if out else "") + cur)
    return "\n".join(out)


json.dump(refs, open(os.path.join(OUT, "refs-final.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
keys = sorted(refs, key=str.lower)
READ = {"F": "full text", "A": "abstract", "R": "record", "W": "web page"}
lines = [wrap("- [[%s]] %s Read: %s." % (k, fmt(refs[k]), READ[refs[k]["read"]])) for k in keys]
defs = ["[%s]: %s" % (k, link(refs[k])) for k in keys]
open(os.path.join(OUT, "refs.md"), "w", encoding="utf-8", newline="\n").write("\n".join(lines) + "\n\n" + "\n".join(defs) + "\n")
print(len(keys), "references;", sum(1 for k in keys if refs[k].get("unverified")), "unverified:", [k for k in keys if refs[k].get("unverified")])
import collections
print(collections.Counter(refs[k]["read"] for k in keys))
for k in ("CCT06", "GGT24", "OR11", "Oll12", "RT24a", "GP15", "YFB22", "SS26", "Gra16", "AL91", "SN24"):
    print(lines[keys.index(k)])
