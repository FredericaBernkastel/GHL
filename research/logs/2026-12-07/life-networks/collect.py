"""Best optimised network per Life-like rule against GHL's adder tree; copies the best netlist to
research/out/life/<rule>.netlist and writes life.tsv. usage: python collect.py"""
import glob
import io
import os
import re
import shutil

HERE = os.path.dirname(os.path.abspath(__file__))
SUITE = {  # the suite's rule -> the networks GHL runs for it (B0 rules: Golly's conversion)
    "B3/S23": ["B3/S23"], "B36/S23": ["B36/S23"], "B3678/S34678": ["B3678/S34678"], "B1357/S1357": ["B1357/S1357"],
    "B03/S23": ["B1245678/S0145678", "B56/S58"], "B0125/S0135": ["B34678/S24678", "B3578/S3678"],
    "B0123478/S01234678": ["B3/S23"], "B0/S": ["B12345678/S012345678", "B/S8"], "B0/S8": ["B12345678/S01234567"],
}


def stats(path):
    head = [l for l in io.open(path, encoding="utf-8") if l.startswith("#")]
    m = re.search(r"# (\d+) gates \(AND (\d+), OR (\d+), XOR (\d+), NOT (\d+)\), depth (\d+)", "".join(head))
    if m:
        g, a, o, x, n, d = map(int, m.groups())
        return g, d, f"AND {a}, OR {o}, XOR {x}, NOT {n}"
    gates = [l.split() for l in io.open(path, encoding="utf-8") if "=" in l.split("#")[0]]
    depth = {}
    for t in gates:
        depth[t[0]] = 1 + max(depth.get(x, 0) for x in t[3:])
    outs = [l.split()[2] for l in io.open(path, encoding="utf-8") if l.startswith("OUTPUT")]
    ops = {}
    for t in gates:
        ops[t[2]] = ops.get(t[2], 0) + 1
    return len(gates), max(depth.get(o, 0) for o in outs), ", ".join(f"{k} {ops.get(k, 0)}" for k in ("AND", "OR", "XOR", "NOT"))


rows = []
for net in sorted({n for v in SUITE.values() for n in v}, key=lambda r: list(SUITE).index(next(k for k, v in SUITE.items() if r in v))):
    name = net.replace("/", "_")
    ag, ad, aops = stats(os.path.join(HERE, "adder", "nets", name + ".netlist"))
    best = None
    for f in glob.glob(os.path.join(HERE, "runs", name, "*", name + ".netlist")):
        run = io.open(os.path.join(os.path.dirname(f), "run.txt"), encoding="utf-8").read()
        assert "(all)" in run, f  # checked on all 512 neighbourhoods
        g, d, ops = stats(f)
        start = os.path.basename(os.path.dirname(f)).split("_")[0]
        key = (g, d)
        if best is None or key < best[0]:
            best = (key, f, ops, start)
    (g, d), f, ops, start = best
    shutil.copy(f, os.path.join(HERE, name + ".netlist"))
    rows.append((net, ag, ad, aops, g, d, ops, start))
with io.open(os.path.join(HERE, "life.tsv"), "w", encoding="utf-8", newline="\n") as fh:
    fh.write("network\tsuite rules\tadder_gates\tadder_depth\tadder_ops\tcompiled_gates\tcompiled_depth\tcompiled_ops\tstarted_from\n")
    for r in rows:
        used = ", ".join(k for k, v in SUITE.items() if r[0] in v)
        fh.write(f"{r[0]}\t{used}\t{r[1]}\t{r[2]}\t{r[3]}\t{r[4]}\t{r[5]}\t{r[6]}\t{r[7]}\n")
for r in rows:
    print(f"{r[0]:22s} adder {r[1]:3d} gates depth {r[2]:2d} | compiled {r[4]:3d} gates depth {r[5]:2d} ({r[7]})")
