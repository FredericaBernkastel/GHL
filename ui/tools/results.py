"""The paper's logs as data the program ships (ui/spec.html, `data-bundle`): ui/data/results.json.

    python ui/tools/results.py            # writes it
    python ui/tools/results.py --check    # says whether it is what the logs give, and changes nothing

What the visuals of the results draw is what the paper drew: every row here is a row of a log of `research/logs`,
read by the paper's own scripts (research/tools/fig_results.py, fig_rule.py), which hold each final state to Golly's
and each case to its rule's kind. Nothing is typed in. `ui/tests/results.rs` holds the bundle to the logs once more,
read there by other code.

    suite     the suite against Golly 5.1, 56 cases (Fig. 7)
    xl        bench-xl against Golly 5.1, with the box of every pattern as it is loaded (Fig. 8)
    gpu       what a dispatch costs, and the time of a generation by the grid's side (Fig. 5)
    forms     the rule as a table and as a network, cell-updates a second by the bytes of table in use (Fig. 2)
    compile   the compiler's stages for von Neumann's family, and the run behind JvN29's circuit (Fig. 3)
    batch     every rule table compiled: from its rows to its smallest network
    race      `squares.rle` at each run length: Golly, each engine alone, and the race (Fig. 6)
    memo      the recursion's memo at the step Fig. 1 (3) takes apart: a node with its entry, the table of the nodes of
              16 cells and its first slots, the tables of every level. From the data the figure is drawn from, each
              number held to the figure's own words
"""
import html
import json
import math
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
OUT = os.path.join(ROOT, "ui", "data", "results.json")
sys.path.insert(0, os.path.join(ROOT, "research", "tools"))
import bench_xl_suite as bx  # noqa: E402
import fig_overview as fo  # noqa: E402
import fig_results as fr  # noqa: E402
import fig_rule as fg  # noqa: E402

# the one machine every log is from, in the words of the paper's evaluation
MACHINE = "Intel Core i5-6600K, 16 GB, NVIDIA GeForce RTX 5060 Ti, Windows 11"


def rel(path):
    return os.path.relpath(path, ROOT).replace("\\", "/")


def machine():
    """The paper's own description of the machine holds each part of what is said of it here."""
    text = open(os.path.join(ROOT, "paper.md"), encoding="utf-8").read()
    p = re.search(r"\*Machine\.\* ([^\n]*)", text)[1]
    for part in ("Intel Core i5-6600K", "16 GB of memory", "NVIDIA GeForce RTX 5060 Ti", "Windows 11"):
        assert part in p, f"the paper's machine does not say {part}"
    first = open(os.path.join(fr.LOGS_NOW, "ghl-gpubench.txt"), encoding="utf-8").readline()
    assert first.startswith("NVIDIA GeForce RTX 5060 Ti"), first
    return MACHINE


def named(pattern):
    """A case's pattern: as it is named under the folder of patterns it is from (`Life/Guns/2c5-gun.rle`,
    `misc/squares.rle`, `soup:512:2`), and where it is from: its file under `research/`, a commit of Golly's
    (`golly@8d113b24/Patterns/...`), or a file in a zip of the Rule Table Repository. One that the repository
    holds gzipped is named without that."""
    p = bx.case_path(pattern)
    if p.startswith("soup:"):
        return p, ""
    f = os.path.relpath(p, os.path.join(ROOT, "research")).replace("\\", "/")
    assert not f.startswith(".."), (pattern, f)
    f = re.sub(r"\.gz$", "", re.sub(r"^out/unpacked/", "", f))
    name = re.sub(r"^(golly(@\w+)?/Patterns|hutton32-computer|patterns|ruletablerepository/downloads/[^/]*\.zip)/", "", f)
    return name, f


def cases(rows, boxes=None):
    out = []
    for c in rows:
        run = lambda r: None if r is None else [r["t"], r["engine"], r["compared"]]  # noqa: E731
        o = [*named(c["pattern"]), c["rule"], c["kind"], c["gens"], c["golly"], c["config"], run(c["cpu"]), run(c["gpu"])]
        if boxes is not None:
            o.append(boxes[c["pattern"]])
        out.append(o)
    return out


def boxes():
    rows = fr._read(fr.BENCH_CELLS)
    return {r["pattern"]: [int(r["width"]), int(r["height"]), int(r["population"])] for r in rows}


def gpu():
    lat, series = fr.gpubench()
    return dict(latency=lat, series=series)


def forms():
    """The paper's Fig. 2, below: per platform the marks (bytes of table in use, cell-updates a second), the network's
    rates and the caches."""
    D = json.load(open(os.path.join(fg.DATA, "figparts.json"), encoding="utf-8"))
    F = D["footprint"]
    foot = {(r["key"], r["gens"], r["w"]): r for r in F["rows"]}
    (G, gates), (Cr, small) = fg.gpu_rates(), fg.cpu_rates()
    marks = []
    names = {"counter tiled": ("counter", "the counter, tiled"), "chaotic tiled": ("chaotic", "a chaotic pattern, tiled"), "ROM tiled": ("rom", "a ROM, tiled")}
    for content, r in G.items():
        if content in names:
            key, label = names[content]
            f = next((v for k, v in foot.items() if k[0] == key and k[1] == 64), None)
            assert f, (content, sorted({k[0] for k in foot}))
            marks.append(["table", label, f["lines"] * 64, r["table"]])
    rnd = next(v for k, v in foot.items() if k[0] == "random" and k[2] == 16384)
    assert rnd["lines"] * 64 == F["table_entries"]
    held = G["random, held constant"]
    marks.append(["table", "random states", F["table_entries"], held["table"]])
    marks.append(["smaller table", "a table indexed by classes of states, random states", 2 << 20, held["classes"]])
    on_gpu = dict(grid=16384, marks=marks, network=sorted(v["network"] for v in G.values()), caches=[["L1 of one multiprocessor", fg.GPU_L1], ["L2", fg.GPU_L2]])
    marks = []
    for content, n, r in Cr:
        gens = 16 if n == 4096 * 4096 else 1024
        if content == "counter":
            f = next(v for k, v in foot.items() if k[0] == "counter" and k[1] == gens and v["used"] == "cpu")
        else:
            f = next(v for k, v in foot.items() if k[0] == "random" and k[2] == math.isqrt(n))
        side = math.isqrt(n)
        marks.append(["table", ("the counter, tiled" if content == "counter" else "random states") + f", {side:,}²", f["lines"] * 64, r["table"]])
        marks.append(["smaller table", f"a table factored into five loads, {side:,}²", small, r["small"]])
    on_cpu = dict(grid=0, marks=marks, network=sorted(r["avx2"] for _, _, r in Cr if "avx2" in r), scalar=sorted(r["scalar"] for _, _, r in Cr), caches=[[f"L{l}", b] for l, b in fg.cpu_caches()])
    return dict(rule="Hutton32b", gates=gates, table=F["table_entries"], gpu=on_gpu, cpu=on_cpu)


def compile_():
    info = fg.compile_log()
    steps, widened, inv, end = fg.optimise_log()
    more = fg.continued_log()
    return dict(rules=info, run=dict(rule="JvN29", steps=[[t, n, k] for t, n, k in steps], kept=widened[0], of=widened[1], widened=widened[2], to_all=widened[3],
                                     inverters=list(inv), end=list(end), more=list(more)))


def batch():
    rows = json.load(open(os.path.join(fr.LOGS_NOW, "circuits", "summary.json"), encoding="utf-8"))
    keep = ("rule", "states", "neighbourhood", "neighbourhoods", "transitions", "after_simplification", "symmetries", "built_gates", "built_depth", "best_gates",
            "best_and", "best_or", "best_xor", "best_not", "best_depth", "slices", "optimiser_seconds", "checked", "exhaustive", "status")
    # (a table too large to optimise has no best network, and says so in its status)
    return [{k: None if r[k] == "" else r[k] for k in keep} for r in rows]


def race():
    """A row a run length: the generations; Golly's time at its best and the configuration that had it (none
    where it did not finish); the race's time and first finisher with the GPU, then with the CPU alone; the
    recursion, the CPU's tiles and the GPU's tiles, each alone."""
    rows, big = fo.sweep()
    best = {int(r["generations"]): r["golly_config"] for r in fr.tsv("ghl-squares-runlength.tsv")}
    out = [[g, r["golly"], best.get(g, ""), [r["race"], r["race_win"]], [r["cpu_race"], r["cpu_win"]], r["recursion"], r["tiles"], r["gpu"]] for g, r in sorted(rows.items())]
    assert out[-1][0] == big and out[-1][1] is None and all(r[1] for r in out[:-1])
    return dict(pattern="squares.rle", rule="Hutton32", golly_limit=fo.GOLLY_LIMIT_S, rows=out)


FIGURE = os.path.join(ROOT, "research", "figures", "ghl_overview.svg")
FIGDATA = os.path.join(ROOT, "research", "out", "figdata", "quadtree.json")  # written by `cargo run --example figdata`


def memo():
    """The step of `squares.rle` from generation 20,480 as the figure has it. Where the figure's data are not on this
    machine (they are made, not kept), the bundle's own are kept, held to the figure all the same."""
    if os.path.exists(FIGDATA):
        q = json.load(open(FIGDATA, encoding="utf-8"))
        z, t = q["zoom"], next(t for t in q["tables"] if t["level"] == q["table_level"])
        placed = {v["level"]: (v["placed"], v["distinct"]) for v in q["levels"]}
        m = dict(pattern="squares.rle", rule="Hutton32", generation=q["generation"], step=q["step"], asked=q["requests"],
                 node=dict(at=[z["x"] + 16, z["y"] + 16], side=32, id=z["node"], ids=z["ids"], result=z["result"]),
                 table=dict(level=t["level"], slots=t["slots"], nodes=t["nodes"], results=t["results"], far=[t[k] for k in ("home", "d1", "d2", "d3")],
                            bytes=t["bytes"], further=t["displacement"], first=q["table_map"]),
                 tables=[[v["level"], *placed.get(v["level"], (None, None)), v["nodes"], v["slots"], v["bytes"]] for v in q["tables"]])
    else:
        m = json.load(open(OUT, encoding="utf-8"))["memo"]
    said = re.sub(r"\s+", " ", html.unescape(re.sub(r"<[^>]+>", " ", open(FIGURE, encoding="utf-8").read())))
    n = lambda v: f"{v:,}"  # noqa: E731
    asked, found, new = sum(h + d + b for _, h, d, b in m["asked"]), sum(h for _, h, _, _ in m["asked"]), sum(b for *_, b in m["asked"])
    t = m["table"]
    for words in (f"at generation {n(m['generation'])} as the host's recursion holds it", f"The next step, {m['step']} generations, asked the memo {n(asked)} times and found {n(found)}",
                  f"{n(new)} windows of 16×16 cells at the floor were new", " ".join(str(m["node"]["ids"][i]) for i in (5, 6, 9, 10)) + f" {m['node']['result']} value",
                  "Cells become node IDs " + " ".join(map(str, m["node"]["ids"])),
                  f"The first {n(len(t['first']))} of {n(t['slots'])} slots of the table of {1 << t['level']}×{1 << t['level']} nodes after {n(m['generation'] + m['step'])}",
                  f"{1 + t['further'] / t['nodes']:.2f} slots per node", f"The {len(m['tables'])} levels hold {n(sum(v[3] for v in m['tables']))} nodes"):
        assert words in said, f"the figure does not say: {words}"
    return m


def bundle():
    def log(path, date, what):
        assert os.path.exists(path), path
        return dict(path=rel(path), date=date, what=what)
    logs = dict(
        suite=log(fr.SUITE, "2026-12-07", "the suite against Golly 5.1 at its best, the final states compared"),
        xl=log(fr.BENCH, "2026-12-07", "bench-xl against Golly 5.1 at its best, either program cut off after 30 s"),
        boxes=log(fr.BENCH_CELLS, "2026-12-02", "the box and the live cells of every pattern of bench-xl as it is loaded"),
        gpu=log(os.path.join(fr.LOGS_NOW, "ghl-gpubench.txt"), "2026-12-01", "random soups stepped on the GPU alone, by the grid's side"),
        forms_gpu=log(os.path.join(fg.LOGS, "2026-12-01", "rule-forms-gpu.txt"), "2026-12-01", "Hutton32b as a table and as a network on the GPU"),
        forms_cpu=log(os.path.join(fg.LOGS, "2026-12-01", "rule-forms-cpu.txt"), "2026-12-01", "Hutton32b as a table and as a network on one CPU core"),
        compile=log(os.path.join(fg.LOGS, "2026-12-01", "rule-compile.txt"), "2026-12-01", "the tables of von Neumann's family through ruletable2netlist"),
        run=log(os.path.join(fg.LOGS, "2026-11-29", "rule-optimise-jvn29.txt"), "2026-11-29", "the optimisation run from JvN29's table"),
        more=log(os.path.join(fg.LOGS, "2026-12-01", "circuits", "rule-optimise-jvn29-continued.txt"), "2026-12-01", "the run continued from its circuit"),
        batch=log(os.path.join(fr.LOGS_NOW, "circuits", "summary.json"), "2026-12-01", "every rule table compiled and optimised, each network proven equal to its table"),
        race=log(os.path.join(fg.LOGS, "2026-11-29", "ghl-squares-runlength.tsv"), "2026-11-29", "squares.rle at each run length: Golly 5.1, each engine alone and the race, the final states compared"),
        memo=log(FIGURE, "2026-11-30", "the recursion's memo in the step the figure takes apart, as its data have it"),
        race_long=log(os.path.join(fg.LOGS, "2026-11-30", "ghl-squares-runlength-4m.tsv"), "2026-11-30", "its longest run length, which Golly did not finish"),
    )
    return dict(machine=machine(), logs=logs, suite=cases(fr.suite_cases()), xl=cases(fr.bench_cases(), boxes()), gpu=gpu(), forms=forms(), compile=compile_(), batch=batch(), race=race(), memo=memo())


def text(b):
    """The bundle as it is kept: a case, a rule and a log a line, so that a change of one is one line's."""
    one = lambda v: json.dumps(v, ensure_ascii=False, separators=(", ", ": "))  # noqa: E731
    lines = lambda v: "[\n" + ",\n".join("  " + one(x) for x in v) + "\n]"  # noqa: E731
    pairs = lambda v: "{\n" + ",\n".join(f"  {one(k)}: {one(x)}" for k, x in v.items()) + "\n}"  # noqa: E731
    parts = [f'"machine": {one(b["machine"])}', f'"logs": {pairs(b["logs"])}', f'"suite": {lines(b["suite"])}', f'"xl": {lines(b["xl"])}',
             f'"gpu": {pairs(b["gpu"])}', f'"forms": {pairs(b["forms"])}', f'"compile": {pairs(b["compile"])}', f'"batch": {lines(b["batch"])}',
             f'"race": {pairs(b["race"])}', f'"memo": {pairs(b["memo"])}']
    return "{\n" + ",\n".join(parts) + "\n}\n"


def main():
    t = text(bundle())
    json.loads(t)
    if "--check" in sys.argv:
        have = open(OUT, encoding="utf-8").read() if os.path.exists(OUT) else ""
        print("results.json is what the logs give" if have == t else "results.json is not what the logs give: run python ui/tools/results.py")
        sys.exit(have != t)
    open(OUT, "w", encoding="utf-8", newline="\n").write(t)
    b = json.loads(t)
    print(f"results.json: {len(t):,} bytes; {len(b['suite'])} cases of the suite, {len(b['xl'])} of bench-xl, {len(b['batch'])} rules of the batch")


if __name__ == "__main__":
    main()
