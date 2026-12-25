"""Add to the reference records (sources/litreview/refs-final.json) the works that came through
zbMATH: those of the user's exports that the review cites, and the reading levels that the
zbMATH review pages changed. A work with a DOI gets its record from Crossref, as the others did;
a work without one keeps the record that zbMATH gives.

usage: python -I -X utf8 tools/lr_zbmath_refs.py        (from logic-synthesis/research)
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
refs = json.load(io.open(os.path.join(D, "refs-final.json"), encoding="utf-8"))
zb = {x["z"]: x for x in json.load(io.open(os.path.join(D, "screen-pool-zbmath.json"), encoding="utf-8"))}
up = json.load(io.open(os.path.join(D, "read-upgrades.json"), encoding="utf-8"))

# key: (number in the zbMATH pool, read level)
K = {"Pod87": (131, "R"), "GG07": (88, "R"), "MW24": (49, "A"), "FLH21": (54, "A"), "RSS24": (181, "A"), "Mor08": (86, "A"),
     "Col69": (30, "R"), "BKK00": (14, "R"), "Nak08": (33, "R"), "HKB18": (64, "R"), "GMP18": (67, "R"), "ACM95": (100, "R"),
     "Yoe70": (179, "R"), "Mak70": (178, "R"), "Hua71": (176, "R"), "Rev78": (167, "R"), "Mon78": (170, "R"), "Wro83": (152, "R"),
     "WGT81": (156, "R"), "QG86": (137, "R"), "ND88": (126, "R"), "LK88": (122, "R"), "JA78": (169, "R"), "BTA00": (214, "R"),
     "EK95": (208, "R"), "BF96": (207, "R"), "TTB00": (216, "R"), "GLC93": (225, "R"), "BC79": (161, "R"),
     # the second round in zbMATH: the Soviet literature on homogeneous structures, by its records
     "Chi71": (359, "R"), "BKC73": (356, "R"), "BC71": (358, "R"), "Ign71": (361, "R"), "Mel71": (360, "R"), "Abr67": (363, "R"),
     "Pet73": (354, "R"), "Fet73": (355, "R"), "KPB90": (329, "R"), "KP91": (330, "R"), "Ala74": (350, "R"), "Pod75": (400, "R"),
     "Pod78": (397, "R"), "AO75": (348, "R"), "Kuz72": (357, "R"), "Ste03": (312, "R"), "Dou01": (318, "R"), "VG23": (255, "R")}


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


def clean(s):
    s = s or ""
    for a, b in [('\\"U', "Ü"), ("\\`E", "È"), ("\\u{\\i}", "ĭ"), ("\\'{\\i}", "í"), ("\\'e", "é"), ("\\'o", "ó"), ("\\'a", "á"), ("\\\"o", "ö"), ("\\\"u", "ü"), ("\\`e", "è"), ("\\v{c}", "č"), ("\\v c", "č")]:
        s = s.replace(a, b)
    return re.sub(r"\s+", " ", re.sub(r"[{}\\$]", "", s)).strip()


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


def from_bib(x):
    au = []
    for a in (x.get("author") or "").split(" and "):
        a = clean(a)
        if "," in a:
            fam, giv = [s.strip() for s in a.split(",", 1)]
            au.append((initials(giv) + " " + fam).strip())
        elif a:
            au.append(a)
    cont = clean(x.get("fjournal") or x.get("journal") or x.get("booktitle") or "")
    how = clean(x.get("howpublished") or "")
    pages = (x.get("pages") or "").replace("--", "-") or None
    if not cont and how:
        m = re.match(r"(.*?),\s*(\d+-\d+)\s*\((\d{4})\)\.?$", how)
        if m:
            cont, pages = m.group(1), m.group(2)
        else:
            cont = how
    if not cont:
        cont = clean(x.get("publisher") or "")
    return dict(authors=au, title=clean(x.get("title")), container=cont, volume=x.get("volume"), issue=x.get("number"), pages=pages,
                year=int(x["year"]) if str(x.get("year") or "").isdigit() else None, type=x.get("kind"), doi=x.get("doi"), zbl=x.get("zbl"))


norm = lambda s: re.sub(r"[^a-z0-9]+", " ", (s or "").lower()).strip()
for key, (z, read) in K.items():
    x = zb[z]
    rec = from_bib(x)
    doi = x.get("doi")
    if doi and not (z == 16):
        c = crossref(doi)
        time.sleep(0.25)
        if c and norm(c["title"])[:25] == norm(rec["title"])[:25]:
            keep_title = rec["title"]
            rec.update({k: v for k, v in c.items() if v})
            if len(keep_title) > len(rec["title"]):
                rec["title"] = keep_title
        elif c:
            print("  title differs, zbMATH record kept:", key, "|", c["title"][:50], "|", rec["title"][:50])
    rec.update(key=key, read=read, z=z, via="zbMATH")
    if not rec.get("doi"):
        rec["url"] = "https://zbmath.org/?q=an:" + (x.get("zbl") or x.get("zbmath") or "").replace(" ", "")
    refs[key] = rec
# two works named by other sources, whose zbMATH pages the user saved (scans only, no text)
refs["Tha70"] = dict(key="Tha70", read="R", via="zbMATH", authors=["J. W. Thatcher"], title="Universality in the von Neumann cellular model",
                     container="A. W. Burks (ed.), Essays on Cellular Automata, University of Illinois Press", pages="132-186", year=1970, url="https://zbmath.org/?q=an:0235.02035")
# the journal version of [KM06], by the summary on its zbMATH page
c = crossref("10.1016/j.tcs.2011.02.026")
refs["KM11"] = dict(c, key="KM11", read="A", via="zbMATH")
# corrections where a record misleads or is incomplete (names without initials, a year of reprint,
# a series in the place of a conference); the zbMATH record is the authority for the old ones
FIX = {
    "Pod87": dict(container="Fundamentals of Computation Theory (FCT 1987), Lecture Notes in Computer Science 278, Springer", volume=None),
    "BKK00": dict(container="Mathematical Foundations of Computer Science 2000 (MFCS), Lecture Notes in Computer Science, Springer"),
    "BTA00": dict(container="Computer Aided Verification (CAV 2000), Lecture Notes in Computer Science, Springer", title="An abstraction algorithm for the verification of generalized C-slow designs"),
    "EK95": dict(container="Higher Order Logic Theorem Proving and Its Applications (1995), Lecture Notes in Computer Science, Springer"),
    "BF96": dict(container="Theorem Proving in Higher Order Logics (TPHOLs '96), Lecture Notes in Computer Science, Springer", title="Modeling a hardware synthesis methodology in Isabelle"),
    "ACM95": dict(authors=["D. Alovisio", "S. Cianchini", "E. Macii", "M. Poncino"]),
    "WGT81": dict(authors=["S. M. Walters", "F. G. Gray", "R. A. Thompson"]),
    "JA78": dict(authors=["J. R. Jump", "S. R. Ahuja"]),
    "Col69": dict(authors=["S. N. Cole"], title="Real-time computation by n-dimensional iterative arrays of finite-state machines"),
    "LK88": dict(authors=["P. Lee", "Z. M. Kedem"]),
    "Hua71": dict(authors=["J.-C. Huang"]),
    "Yoe70": dict(pages="1089-1095"),
    "Rev78": dict(year=1978),
    "GLC93": dict(year=1993, container="Kluwer Academic Publishers", volume=None),
    "RSS24": dict(container="Theory and Applications of Satisfiability Testing (SAT 2024), LIPIcs, article 23", pages=None, title="eSLIM: Circuit minimization with SAT based local improvement"),
    "Mor08": dict(title="Reversible computing and cellular automata: a survey"),
    "GG07": dict(container="Randomness and Complexity, From Leibniz to Chaitin, World Scientific"),
    "QG86": dict(container="Computers and Computing, proceedings of a conference dedicated to N. Gastinel, Grenoble 1985"),
    "Mak70": dict(volume=None, container="Automation and Remote Control 1970"),
    "KP91": dict(title="The main trends in the theory of homogeneous structures", year=1991, container="Discrete Mathematics and Applications", volume="1", issue="3", pages="229-250",
                 doi="10.1515/dma.1991.1.3.229", authors=["V. B. Kudryavtsev", "A. S. Podkolzin"]),
    "KPB90": dict(container="Nauka, Moscow", authors=["V. B. Kudryavtsev", "A. S. Podkolzin", "A. A. Bolotov"]),
    "Chi71": dict(volume=None, container="Automation and Remote Control 1971"),
    "Mel71": dict(volume=None, container="Automation and Remote Control 1971"),
    "Ign71": dict(volume=None, container="Automation and Remote Control 1971"),
    "BC71": dict(volume=None, container="Izvestiya Akademii Nauk SSSR, Tekhnicheskaya Kibernetika 1971", issue="6"),
    "Abr67": dict(container="Vychislitel'nye Sistemy, proceedings of a symposium, Novosibirsk 1966"),
    "Kuz72": dict(container="Proceedings of the fourth All-Union conference on automatic control (Tbilisi 1968)"),
    "Pod75": dict(authors=["A. S. Podkolzin"]),
    "Ala74": dict(authors=["V. Aladyev"]),
    "Fet73": dict(authors=["Ja. I. Fet"], container="Vychislitel'nye Sistemy 54, Novosibirsk"),
}
for k, v in FIX.items():
    refs[k].update(v)
json.dump(refs, io.open(os.path.join(D, "refs-final.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
for k in ("BM05", "BR21", "MR92", "MT99", "NW06", "Oll02", "Pel06", "Smi72", "Ter96", "KM11", "KP91", "Chi71", "BKC73", "Ign71"):
    up[k] = "summary on its zbMATH page"
for k in ("Pod87", "BKC73", "Ign71"):  # a reviewer's text, not the authors' summary
    up[k] = "review on its zbMATH page"
json.dump(up, io.open(os.path.join(D, "read-upgrades.json"), "w", encoding="utf-8"), indent=1)
for key in list(K) + ["Tha70", "KM11"]:
    r = refs[key]
    print("%-6s [%s] %s. %s. | %s | %s (%s) %s | %s | %s" % (key, r["read"], ", ".join(r["authors"][:4]), r["title"][:80], (r.get("container") or "")[:60], r.get("volume"), r.get("issue"), r.get("pages"), r.get("year"), r.get("doi") or r.get("url")))
