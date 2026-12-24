"""Systematic search for the literature review of logic-synthesis.

Three databases: OpenAlex (works search), arXiv (API), DBLP (publication search). Every query is
recorded in a ledger with its time, its string and its count. Raw answers are kept. Only topic
words are sent, with a generic client name.

usage: python -I lr_search.py OUT_DIR
"""
import datetime
import json
import os
import re
import sys
import time
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET

sys.stdout.reconfigure(encoding="utf-8", errors="replace")
OUT = sys.argv[1]
os.makedirs(os.path.join(OUT, "raw"), exist_ok=True)
UA = {"User-Agent": "literature-review-script (generic client)"}

# theme -> queries.  O = OpenAlex, A = arXiv, D = DBLP
QUERIES = {
    "T0 circuits and compilers in cellular automata": [
        ("OAD", "logic synthesis cellular automata"),
        ("OAD", "compiler logic circuits Game of Life"),
        ("OA", "digital logic gates Conway's Game of Life circuit construction"),
        ("OAD", "Wireworld computer"),
        ("OA", "von Neumann cellular automaton signal crossing logic organs"),
        ("OA", "Codd cellular automaton self-replicating computer"),
        ("OA", "universal Turing machine Game of Life construction"),
        ("OAD", "collision-based computing cellular automata logic gates gliders"),
        ("OA", "automatic design logic gates cellular automaton rule"),
        ("OA", "hardware description language cellular automaton circuit compile"),
        ("OAD", "verified circuits Conway's Game of Life HOL"),
        ("OAD", "quantum-dot cellular automata placement routing exact"),
        ("OAD", "field-coupled nanocomputing physical design"),
        ("OD", "nanomagnet logic layout synthesis"),
        ("OA", "cellular automata circuit design automation tool"),
        ("OA", "asynchronous cellular automata delay-insensitive circuits construction"),
    ],
    "T1 synthesis and physical design with proofs": [
        ("OAD", "formally verified logic synthesis"),
        ("OAD", "verified hardware synthesis proof assistant netlist"),
        ("OAD", "translation validation logic synthesis"),
        ("OD", "formally verified placement and routing"),
        ("OAD", "proof-producing synthesis hardware theorem prover"),
        ("OD", "resolution proofs combinational equivalence checking"),
        ("OAD", "certifying hardware model checking"),
        ("OAD", "verified high-level synthesis Coq"),
        ("OAD", "verified Verilog synthesis"),
        ("OAD", "formally verified FPGA toolchain technology mapping"),
        ("OD", "proof-carrying hardware"),
        ("OA", "certificates k-induction model checking witness circuits"),
        ("OAD", "certified sequential equivalence checking retiming proof"),
    ],
    "T2 libraries and gates found by search": [
        ("OAD", "automatic gate design silicon dangling bond logic"),
        ("OAD", "standard cell layout synthesis SAT optimal"),
        ("OA", "reinforcement learning design atomic silicon quantum dot circuits"),
        ("OAD", "SAT search patterns Game of Life"),
        ("OA", "search program oscillators spaceships Game of Life algorithm"),
        ("OAD", "exact synthesis emerging technologies logic"),
        ("OAD", "counterexample-guided inductive synthesis circuits"),
        ("OAD", "superoptimization boolean circuits SAT"),
        ("OA", "evolutionary design logic gates cellular automata"),
        ("OA", "logic gates excitable medium automatic discovery"),
        ("OAD", "gate library design field-coupled nanocomputing"),
    ],
    "T3 speed of logic and real-time computation": [
        ("OAD", "real-time cellular automata language recognition"),
        ("OA", "cellular automata computation time lower bound speed of light information"),
        ("OAD", "firing squad synchronization minimal time solution"),
        ("OA", "light cone cellular automata signals speed computation"),
        ("OAD", "linear speed-up cellular automata"),
        ("OA", "fastest logic gate cellular automaton delay minimal"),
        ("OAD", "real-time computation two-dimensional cellular automata"),
    ],
    "T4 mapping, retiming and placement together": [
        ("OAD", "simultaneous retiming and placement"),
        ("OAD", "simultaneous technology mapping and placement"),
        ("OD", "integrated retiming placement FPGA"),
        ("OAD", "physical synthesis retiming interconnect pipelining"),
        ("OAD", "exact placement routing SAT SMT optimal layout"),
        ("OD", "interconnect pipelining registers wires retiming"),
        ("OAD", "retiming with interconnect delay placement-driven"),
    ],
    "T5 pipelining without a clock margin": [
        ("OAD", "wave pipelining synthesis"),
        ("OAD", "wave pipelining majority emerging technologies"),
        ("OAD", "single flux quantum path balancing retiming DFF insertion"),
        ("OAD", "buffer splitter insertion AQFP"),
        ("OAD", "C-slow retiming"),
        ("OD", "bit-serial arithmetic digit-serial pipelined"),
        ("OAD", "gate-level pipelining superconducting logic synthesis"),
        ("OD", "wave pipelining FPGA"),
        ("OAD", "path balancing technology mapping"),
    ],
    "T6 universality of rules": [
        ("OAD", "universality in cellular automata survey"),
        ("OAD", "intrinsic universality cellular automata"),
        ("OA", "search universal cellular automata glider gun logic gates"),
        ("OA", "logical universality Life-like cellular automaton glider gun"),
        ("OA", "universality proof cellular automaton rule 110"),
        ("OAD", "small universal cellular automata"),
        ("OA", "machine-checked proof universality cellular automaton"),
        ("OA", "two-dimensional cellular automaton few states computation universal von Neumann neighbourhood"),
    ],
    "T7 construction and self-reproduction": [
        ("OAD", "universal constructor cellular automata implementation"),
        ("OA", "von Neumann self-reproducing automaton implementation"),
        ("OAD", "self-replicating loops cellular automata"),
        ("OA", "self-reproduction cellular automata construction arm tape"),
        ("OA", "self-constructing pattern Game of Life universal constructor"),
        ("OA", "evolvable self-replicating cellular automata machines"),
    ],
}


def fetch(url, binary=False, tries=3):
    for k in range(tries):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=60) as r:
                b = r.read()
                return b if binary else b.decode("utf-8", "replace")
        except Exception as e:
            err = "%s %s" % (type(e).__name__, e)
            time.sleep(2 + 2 * k)
    return None if binary else "ERROR " + err


def norm(title):
    return re.sub(r"[^a-z0-9]+", " ", (title or "").lower()).strip()


def abstract_of(w):
    inv = w.get("abstract_inverted_index") or {}
    return " ".join(t for _, t in sorted((p, t) for t, ps in inv.items() for p in ps))


ledger, records = [], {}


def add(rec, theme, query, db):
    key = (rec.get("doi") or "").lower().replace("https://doi.org/", "") or norm(rec.get("title"))
    if not key:
        return
    cur = records.get(key)
    if cur is None:
        # a second key by title, so that a preprint and its paper meet
        tkey = "t:" + norm(rec.get("title"))
        cur = records.get(tkey)
        if cur is None:
            rec["found_by"] = []
            records[key] = rec
            records.setdefault(tkey, rec)
            cur = rec
    cur["found_by"].append([theme[:2], db, query])
    if not cur.get("abstract") and rec.get("abstract"):
        cur["abstract"] = rec["abstract"]
    if not cur.get("doi") and rec.get("doi"):
        cur["doi"] = rec["doi"]


stamp = lambda: datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
n = 0
for theme, qs in QUERIES.items():
    for dbs, q in qs:
        n += 1
        slug = "%03d_%s" % (n, re.sub(r"[^a-z0-9]+", "-", q.lower())[:50])
        if "O" in dbs:
            url = "https://api.openalex.org/works?per-page=12&search=" + urllib.parse.quote(q)
            txt = fetch(url)
            io_name = os.path.join(OUT, "raw", slug + "_openalex.json")
            open(io_name, "w", encoding="utf-8").write(txt)
            try:
                j = json.loads(txt)
                res = j.get("results", [])
                for w in res:
                    add(dict(title=w.get("title"), year=w.get("publication_year"), doi=w.get("doi"),
                             authors=[a["author"]["display_name"] for a in w.get("authorships", [])][:8],
                             venue=((w.get("primary_location") or {}).get("source") or {}).get("display_name"),
                             type=w.get("type"), cited=w.get("cited_by_count"), openalex=w.get("id"),
                             abstract=abstract_of(w)), theme, q, "OpenAlex")
                ledger.append(dict(time=stamp(), database="OpenAlex", theme=theme, query=q, url=url, returned=len(res), total=(j.get("meta") or {}).get("count")))
            except Exception as e:
                ledger.append(dict(time=stamp(), database="OpenAlex", theme=theme, query=q, url=url, error=str(e)[:200]))
            time.sleep(0.25)
        if "A" in dbs:
            url = "http://export.arxiv.org/api/query?max_results=8&sortBy=relevance&search_query=" + urllib.parse.quote("all:" + " AND all:".join(q.replace("'", "").replace("-", " ").split()[:6]))
            txt = fetch(url)
            open(os.path.join(OUT, "raw", slug + "_arxiv.xml"), "w", encoding="utf-8").write(txt)
            try:
                root = ET.fromstring(txt)
                ns = {"a": "http://www.w3.org/2005/Atom", "x": "http://arxiv.org/schemas/atom"}
                ents = root.findall("a:entry", ns)
                for e in ents:
                    aid = e.findtext("a:id", "", ns).rsplit("/abs/", 1)[-1]
                    aid = re.sub(r"v\d+$", "", aid)
                    doi = e.findtext("x:doi", None, ns)
                    add(dict(title=" ".join(e.findtext("a:title", "", ns).split()), year=int(e.findtext("a:published", "0000", ns)[:4]),
                             doi=("https://doi.org/" + doi) if doi else None, arxiv=aid,
                             authors=[x.findtext("a:name", "", ns) for x in e.findall("a:author", ns)][:8],
                             venue=e.findtext("x:journal_ref", None, ns) or "arXiv", type="preprint", cited=None,
                             abstract=" ".join(e.findtext("a:summary", "", ns).split())), theme, q, "arXiv")
                tot = root.findtext("{http://a9.com/-/spec/opensearch/1.1/}totalResults")
                ledger.append(dict(time=stamp(), database="arXiv", theme=theme, query=q, url=url, returned=len(ents), total=int(tot) if tot else None))
            except Exception as e:
                ledger.append(dict(time=stamp(), database="arXiv", theme=theme, query=q, url=url, error=str(e)[:200]))
            time.sleep(3.1)
        if "D" in dbs:
            url = "https://dblp.org/search/publ/api?format=json&h=10&q=" + urllib.parse.quote(q)
            txt = fetch(url)
            open(os.path.join(OUT, "raw", slug + "_dblp.json"), "w", encoding="utf-8").write(txt)
            try:
                j = json.loads(txt)
                hits = ((j.get("result") or {}).get("hits") or {})
                for h in hits.get("hit", []) or []:
                    i = h.get("info", {})
                    au = (i.get("authors") or {}).get("author", [])
                    au = [au] if isinstance(au, dict) else au
                    doi = i.get("doi")
                    add(dict(title=(i.get("title") or "").rstrip("."), year=int(i.get("year") or 0), doi=("https://doi.org/" + doi) if doi else None,
                             authors=[re.sub(r" \d{4}$", "", a.get("text", "")) for a in au][:8], venue=i.get("venue") if isinstance(i.get("venue"), str) else "; ".join(i.get("venue") or []),
                             type=i.get("type"), cited=None, dblp=i.get("url"), abstract=""), theme, q, "DBLP")
                ledger.append(dict(time=stamp(), database="DBLP", theme=theme, query=q, url=url, returned=len(hits.get("hit", []) or []), total=int(hits.get("@total") or 0)))
            except Exception as e:
                ledger.append(dict(time=stamp(), database="DBLP", theme=theme, query=q, url=url, error=str(e)[:200]))
            time.sleep(1.0)

uniq, seen = [], set()
for r in records.values():
    if id(r) not in seen:
        seen.add(id(r))
        uniq.append(r)
json.dump(ledger, open(os.path.join(OUT, "search-ledger.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
json.dump(uniq, open(os.path.join(OUT, "candidates.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
total = sum(l.get("returned") or 0 for l in ledger)
print("queries:", len(ledger), "| records returned:", total, "| unique:", len(uniq), "| errors:", sum(1 for l in ledger if "error" in l))
for db in ("OpenAlex", "arXiv", "DBLP"):
    ls = [l for l in ledger if l["database"] == db]
    print("  %-8s queries %3d returned %4d errors %d" % (db, len(ls), sum(l.get("returned") or 0 for l in ls), sum(1 for l in ls if "error" in l)))
