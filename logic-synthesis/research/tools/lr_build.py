"""Build research/literature.md from research/literature_src.md.

The source holds the prose. This script fills in what comes from the recorded search: the table
of databases, the flow of the screening with its counts, the list of queries, and the references,
whose bibliographic data were taken from Crossref, DataCite and arXiv (sources/litreview/
refs-final.json) and, for the works that the README already cites, from the README's own list.
It wraps the text to 100 columns and refuses to write if a key is cited without a record, or a
placeholder is left.

usage: python -I tools/lr_build.py        (from logic-synthesis/research)
"""
import collections
import io
import json
import os
import re
import sys

sys.stdout.reconfigure(encoding="utf-8", errors="replace")
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
D = os.path.join(HERE, "sources", "litreview")
src = io.open(os.path.join(HERE, "literature_src.md"), encoding="utf-8").read()
readme = io.open(os.path.join(HERE, "whitepaper_src.md"), encoding="utf-8").read()   # the source of the README: its entries by key
refs = json.load(io.open(os.path.join(D, "refs-final.json"), encoding="utf-8"))
pool = json.load(io.open(os.path.join(D, "screen-pool.json"), encoding="utf-8"))
cand = json.load(io.open(os.path.join(D, "candidates.json"), encoding="utf-8"))
hal_new = json.load(io.open(os.path.join(D, "screen-pool-hal.json"), encoding="utf-8"))
ledger = json.load(io.open(os.path.join(D, "search-ledger.json"), encoding="utf-8")) + json.load(io.open(os.path.join(D, "search-ledger-hal-zbmath.json"), encoding="utf-8"))
queries = json.load(io.open(os.path.join(D, "queries-by-theme.json"), encoding="utf-8"), object_pairs_hook=collections.OrderedDict)
zb_pool = json.load(io.open(os.path.join(D, "screen-pool-zbmath.json"), encoding="utf-8"))
zb_all = json.load(io.open(os.path.join(D, "candidates-zbmath.json"), encoding="utf-8"))

# Decisions that were taken by reading and are not in the data files.
WEB_QUERIES = 16                      # general web search, two rounds of eight
HAL_TITLE_PASS = 10                   # of the HAL records that no other database had returned
HAL_INCLUDED = ["GGT24", "Gra16", "RT24a", "The21", "Oll12", "OR11"]
ZB_FILES, ZB_RETURNED = 15, 495      # the lists that the author exported from zbMATH by hand, and their entries
ZB_PAGES, ZB_SUMMARIES = 17, 16      # zbMATH pages of single works saved by hand, and those that carry a summary
# How the works were read that the README cites as well (the README's own note, and the readers).
READ_OVERRIDE = {
    "MC25": "parts", "Car20": "parts", "LLS": "web page", "Ban71": "abstract", "GSW15": "abstract", "SBCC04": "abstract", "WWG18": "full text",
    "WWS19": "parts", "HSMD20": "abstract", "MCCB07": "abstract", "MCBJ08": "abstract", "BCKL98": "abstract", "PP19": "abstract",
    "TLRD21": "abstract", "Oll03": "record", "Oll09": "parts",
    "LS91": "full text", "WMPW03": "full text", "STE07": "full text of its conference version",
}
READ_UPGRADE = {}                     # filled below from the readers' second round
POOL_OF_README = {"MC25": 1, "Ban71": 48, "WMPW03": 637, "STE07": 691, "HSMD20": 433, "BCKL98": 753, "PP19": 730, "TLRD21": 763, "Oll03": 838,
                  "Oll09": 843, "GSW15": 8, "WWS19": 7, "WWG18": 968, "LS91": 974}
READ = {"F": "full text", "A": "abstract", "R": "record", "W": "web page"}


def wrap_block(s, width=100):
    m = re.match(r"(- |\d+\. )", s)
    indent = " " * len(m.group(1)) if m else ""
    lines, cur = [], ""
    for w in s.split(" "):
        pre = indent if lines else ""
        if cur and len(pre + cur + " " + w) > width:
            lines.append(pre + cur)
            cur = w
        else:
            cur = (cur + " " + w) if cur else w
    lines.append((indent if lines else "") + cur)
    return "\n".join(lines)


def wrap(text):
    out, fence = [], False
    for block in text.split("\n\n"):
        if block.startswith("```") or fence or block.lstrip().startswith("|") or block.startswith("#") or block.startswith("["):
            out.append(block)
            if block.count("```") % 2 == 1:
                fence = not fence
            continue
        parts = []
        for item in re.split(r"\n(?=- |\d+\. )", block):
            parts.append(wrap_block(" ".join(l.strip() for l in item.split("\n"))))
        out.append("\n".join(parts))
    return "\n\n".join(out)


def clean(s):
    return (s or "").replace("&amp;amp;", "&").replace("&amp;", "&").replace("\u2010", "-").replace(" - Flux - ", "-Flux-").strip()


LNCS = {"ARS17": "Computer Aided Verification (CAV 2017)", "BC13": "Computer Aided Verification (CAV 2013)", "CHH17": "Automated Deduction (CADE 26)",
        "NH21": "Advances in Swarm Intelligence (ICSI 2021)", "YBH21": "Computer Aided Verification (CAV 2021)"}
CONTAINER = {"GP15": "STACS 2015, LIPIcs 30", "YFB22": "Formal Methods in Computer-Aided Design (FMCAD 2022), TU Wien Academic Press",
             "Gra16": "Doctoral thesis. HAL", "Oll12": "Handbook of Natural Computing, Springer", "Ter12": "Handbook of Natural Computing, Springer",
             "KM06": "Fourth IFIP International Conference on Theoretical Computer Science (TCS 2006), Springer",
             "CCT06": "IEEE/ACM International Conference on Computer-Aided Design (ICCAD)", "RMS00": "Artificial Life VII, MIT Press",
             "Wai74": "Winter Simulation Conference (WSC '74)", "Sig89": "ACM/IEEE Conference on Supercomputing (Supercomputing '89)"}


def fmt(r):
    au = r.get("authors") or []
    a = ", ".join(au[:6]) + (" and others" if len(au) > 6 else "")
    title = clean(r.get("title")).rstrip(".*").rstrip("!") + ("!" if clean(r.get("title")).rstrip(".*").endswith("!") else "")
    cont = CONTAINER.get(r["key"]) or clean(r.get("container"))
    cont = re.sub(r"^\[?\d{4}( Proceedings\])? ?", "", cont)
    cont = re.sub(r"^(\d+(st|nd|rd|th) )", "", cont)
    cont = re.sub(r"^Proceedings of the (\d{4} )?(\d+(st|nd|rd|th) )?", "", cont)
    cont = re.sub(r"^Proceedings (of )?(\d{4} )?(\d+(st|nd|rd|th) )?", "", cont)
    cont = cont[:1].upper() + cont[1:]
    if cont == "Lecture Notes in Computer Science":
        cont = (LNCS[r["key"]] + ", Lecture Notes in Computer Science") if r["key"] in LNCS else "Lecture Notes in Computer Science, Springer"
    loc = ""
    if r.get("volume") and r["key"] not in CONTAINER:
        loc += " " + str(r["volume"])
    if r.get("issue") and r["key"] not in CONTAINER:
        loc += " (%s)" % r["issue"]
    if r.get("pages"):
        pages = str(r["pages"])
        loc += (", " if loc else " ") + ("pp. " if "-" in pages else ("art. " if len(pages) > 4 else "p. ")) + pages
    year = r.get("year")
    if r.get("type") == "preprint" and r.get("arxiv"):
        extra = ""
        if r["key"] == "SS26":
            extra = " Also TU Wien Academic Press, DOI 10.34727/2026/isbn.978-3-85448-093-8_51."
        return "%s. %s. arXiv:%s, %s.%s" % (a, title, r["arxiv"], year, extra)
    sep = "" if title.endswith("!") else "."
    return "%s. %s%s *%s*%s%s." % (a, title, sep, cont, loc, (", %s" % year) if year else "")


def link(r):
    if r.get("url"):
        return r["url"]
    if r.get("arxiv") and r.get("type") == "preprint":
        return "https://arxiv.org/abs/" + r["arxiv"]
    return "https://doi.org/" + r["doi"]


# ---- the README's own entries, for keys that both documents cite
rd_entries, rd_links = {}, {}
h = readme.index("<!-- reference data")
for m in re.finditer(r"(?ms)^- \[\[(\w+)\]\] (.*?)(?=^- \[\[|^\[\w+\]: |\Z)", readme[h:]):
    rd_entries[m.group(1)] = " ".join(m.group(2).split())
for m in re.finditer(r"(?m)^\[(\w+)\]: (\S+)$", readme[h:]):
    rd_links[m.group(1)] = m.group(2)

# ---- second round of readers: sources read in full text in open copies
for k in sys.argv[1:]:
    pass
UPG = os.path.join(D, "read-upgrades.json")
if os.path.exists(UPG):
    READ_UPGRADE = json.load(io.open(UPG, encoding="utf-8"))

body_keys = []
for k in re.findall(r"\[\[(\w+)\]\]", src):
    if k not in body_keys:
        body_keys.append(k)
missing = [k for k in body_keys if k not in refs and k not in rd_entries]
if missing:
    sys.exit("cited without a record: %s" % missing)

entries, defs, levels = [], [], collections.Counter()
for k in sorted(body_keys, key=str.lower):
    if k in refs and k not in READ_OVERRIDE:
        r = refs[k]
        how = READ_UPGRADE.get(k) or READ[r["read"]]
        entries.append(wrap_block("- [[%s]] %s Read: %s." % (k, fmt(r), how)))
        defs.append("[%s]: %s" % (k, link(r)))
    else:
        how = READ_UPGRADE.get(k) or READ_OVERRIDE[k]
        text = rd_entries[k] if k in rd_entries else fmt(refs[k])
        entries.append(wrap_block("- [[%s]] %s Read: %s." % (k, text, how)))
        defs.append("[%s]: %s" % (k, rd_links.get(k) or link(refs[k])))
    levels["full" if how == "full text" else ("part" if how.startswith("full text of") or how == "parts" else
                                               ("abstract" if how == "abstract" or how.startswith("summary") or how.startswith("review") else ("record" if how == "record" else "web")))] += 1
REFERENCES = "\n".join(entries) + "\n\n" + "\n".join(defs)

# ---- counts of the search
by = collections.OrderedDict()
for l in ledger:
    if "query" not in l or str(l.get("theme", "")).startswith("chain"):
        continue
    v = by.setdefault(l["database"], dict(q=0, ok=0, ret=0))
    v["q"] += 1
    if "error" not in l:
        v["ok"] += 1
        v["ret"] += l.get("returned") or 0
chain = [l for l in ledger if str(l.get("theme", "")).startswith("chain")]
NAME = {"OpenAlex": "OpenAlex", "arXiv": "arXiv", "Crossref": "Crossref", "SemanticScholar": "Semantic Scholar", "HAL": "HAL"}
WHAT = {"OpenAlex": "works of all fields, with abstracts", "arXiv": "preprints", "Crossref": "records of publishers, by bibliographic match",
        "SemanticScholar": "works of all fields; later single lookups for abstracts", "HAL": "the French open archive, strong on the theory of cellular automata"}
rows = ["| Database | What it holds | Queries sent | Answered | Records returned |", "|---|---|---|---|---|"]
total_ret = 0
for db in ["OpenAlex", "arXiv", "Crossref", "SemanticScholar", "HAL"]:
    v = by[db]
    rows.append("| %s | %s | %d | %d | %d |" % (NAME[db], WHAT[db], v["q"], v["ok"], v["ret"]))
    total_ret += v["ret"]
dblp = [l for l in ledger if l["database"] == "DBLP" and "note" in l]
rows.append("| DBLP | computer science bibliography | 52 | 0 | 0 |")
rows.append("| zbMATH Open | mathematics, with reviews | %d by script, then by hand | 0 by script; %d lists exported by hand | %d |" % (by.get("zbMATH Open", dict(q=30))["q"], ZB_FILES, ZB_RETURNED))
TABLE = "\n".join(rows)

n_unique4 = len(cand)
hal_ret = len(json.load(io.open(os.path.join(D, "candidates-hal-zbmath.json"), encoding="utf-8")))
n_hal_new = len(hal_new)
n_prefilter = sum(1 for r in pool if r["s"] <= 960)
chain_added = [r for r in pool if r["s"] > 960]
title_pass = sum(1 for r in pool if r["s"] <= 960 and r.get("title_screen") == "pass")
abs_pass = sum(1 for r in pool if r["s"] <= 960 and r.get("abstract_screen") == "pass")
n_included = abs_pass + len(chain_added) + len(HAL_INCLUDED)
included_s = {r["s"] for r in pool if r.get("abstract_screen") == "pass"}
zb_pass = sum(1 for x in zb_pool if x.get("title_screen") == "pass")
zb_abs = sum(1 for x in zb_pool if x.get("title_screen") == "pass" and x.get("abstract"))
zb_cited = sum(1 for k in body_keys if k in refs and refs[k].get("via") == "zbMATH")
n_included += zb_cited
from_search = zb_cited
for k in body_keys:
    s = refs[k].get("s") if k in refs else POOL_OF_README.get(k)
    if (s in included_s) or k in HAL_INCLUDED:
        from_search += 1
n_refs = len(body_keys)

FLOW = """```mermaid
flowchart TD
  A["Returned by OpenAlex, arXiv, Crossref and Semantic Scholar: %d records"] --> B["Unique: %d"]
  B --> C["Kept by the lists of words: %d"]
  H["Returned by HAL: %d unique, %d not seen before"] --> T
  N["Named by sources and by the web search, found in Crossref: %d"] --> T
  Z["Exported from zbMATH by hand: %d distinct, %d not seen before"] --> T
  C --> T["Titles read: %d"]
  T --> U["Passed on the title: %d"]
  U --> V["Kept: %d"]
  V --> W["Cited in this review: %d"]
```""" % (total_ret - by["HAL"]["ret"], n_unique4, n_prefilter, hal_ret, n_hal_new, len(chain_added), len(zb_all), len(zb_pool),
          n_prefilter + n_hal_new + len(chain_added) + len(zb_pool), title_pass + HAL_TITLE_PASS + len(chain_added) + zb_pass, n_included, from_search)

NAMES = {"T0": "Circuits and compilers in cellular automata (Q0)", "T1": "Synthesis and physical design with proofs (Q1)", "T2": "Libraries and gates found by search (Q2)",
         "T3": "Speed of logic and real-time computation (Q3)", "T4": "Mapping, retiming and placement together (Q4)", "T5": "Pipelining without a clock margin (Q5)",
         "T6": "Universality of rules (Q6)", "T7": "Construction and self-reproduction (Q7)"}
ql, nq = [], 0
for theme in sorted(queries):
    ql.append("**" + NAMES[theme[:2]] + "**\n")
    for q, dbs in queries[theme].items():
        nq += 1
        tags = " ".join(sorted(set(d.replace("Op", "O") for d in dbs if not d.startswith("zb") and not d.startswith("DB"))))
        ql.append("- `%s` (%s)" % (q, tags))
    ql.append("")
QUERIES = "\n".join(l.rstrip() for l in ql).rstrip()

FILL = {"«TABLE_DATABASES»": TABLE, "«FLOW»": FLOW, "«REFERENCES»": REFERENCES, "«QUERIES»": QUERIES, "«N_WEB»": str(WEB_QUERIES),
        "«N_CHAIN_Q»": str(len(chain)), "«N_CHAIN»": str(len(chain_added)), "«N_QUERIES»": str(nq), "«N_INCLUDED»": str(n_included),
        "«N_CITED»": str(from_search), "«N_FULL»": str(levels["full"]), "«N_ABS»": str(levels["abstract"]), "«N_REC»": str(levels["record"]),
        "«N_ZB_FILES»": str(ZB_FILES), "«N_ZB_RET»": str(ZB_RETURNED), "«N_ZB_UNIQ»": str(len(zb_all)), "«N_ZB_NEW»": str(len(zb_pool)),
        "«N_ZB_PAGES»": str(ZB_PAGES), "«N_ZB_SUMM»": str(ZB_SUMMARIES), "«N_ZB_PASS»": str(zb_pass), "«N_ZB_ABS»": str(zb_abs),
        "«N_PART»": str(levels["part"]), "«N_WEBP»": str(levels["web"]), "«N_REFS»": str(n_refs), "«N_OTHER»": str(n_refs - from_search)}
# wrap the prose first, then put the generated blocks in
text = wrap(src)
for k, v in FILL.items():
    text = text.replace(k, v)
left = sorted(set(re.findall(r"«\w+»", text)))
if left:
    sys.exit("placeholders left: %s" % left)
text = "\n".join(l.rstrip() for l in text.split("\n"))
io.open(os.path.join(HERE, "literature.md"), "w", encoding="utf-8", newline="\n").write(text.rstrip("\n") + "\n")
L = text.split("\n")
over = [(n + 1, len(l)) for n, l in enumerate(L) if len(l) > 100 and not l.startswith("|") and not l.startswith("[") and "](" not in l and not l.startswith("  ") and not l.startswith("- `") and "-->" not in l]
print("references:", n_refs, "| from the search:", from_search, "of", n_included, "kept | read:", dict(levels))
print("lines:", len(L), "| over 100 columns:", over[:8])
