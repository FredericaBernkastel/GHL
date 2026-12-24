"""The visuals' own settings as the program declares them, for the drawings and the tables of ui/spec.html.

    python ui/tools/vis_settings.py       # prints them, a visual a line

Read from the source (ui/src/vis_set.rs, and the visuals' items and names in ui/src/vis.rs), so that what the
specification shows of them is what the program has.
"""
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "..", "src")
GROUPS = {"Shows": "What it shows", "Scales": "Scales", "Labels": "Labels", "Colours": "Colours", "Rate": "Rate", "Detail": "Detail"}


class Decl:
    def __init__(self, ident, key, group, name, about, kind, options, shipped):
        self.ident, self.key, self.group, self.name, self.about = ident, key, GROUPS[group], name, about
        self.kind, self.options, self.shipped = kind, options, shipped

    def words(self, v):
        """A value of it in words, as the program writes one."""
        if self.kind == "switch":
            return "on" if v else "off"
        if self.kind == "choice":
            return self.options[v]
        return f"{v} {self.options[2]}"


def _strings(t):
    return re.findall(r'"((?:[^"\\]|\\.)*)"', t)


def declared():
    """The settings by the visual's item in the registry, each visual's in the order of its section."""
    s = open(os.path.join(SRC, "vis_set.rs"), encoding="utf-8").read()
    s = s[:s.index("#[cfg(test)]")]
    # (a bound with a name of its own)
    named = {m[1]: int(m[2]) for m in re.finditer(r"const (\w+): i32 = (\d+);", s)}
    lists = {m[1]: _strings(m[2]) for m in re.finditer(r"const (\w+): \[&str; \d+\] = \[(.*?)\];", s, flags=re.S)}
    d = {}
    for m in re.finditer(r'switch!\(\s*(?:///[^\n]*\n\s*)*(\w+),\s*"([^"]*)",\s*(\w+),\s*"([^"]*)",\s*"([^"]*)",\s*(\d),?\s*\);', s):
        d[m[1]] = Decl(m[1], m[2], m[3], m[4], m[5], "switch", None, int(m[6]))
    for m in re.finditer(r'choice!\(\s*(?:///[^\n]*\n\s*)*(\w+),\s*"([^"]*)",\s*(\w+),\s*"([^"]*)",\s*"([^"]*)",\s*(\[.*?\]|\w+),\s*(\d+),?\s*\);', s, flags=re.S):
        d[m[1]] = Decl(m[1], m[2], m[3], m[4], m[5], "choice", _strings(m[6]) if m[6].startswith("[") else lists[m[6]], int(m[7]))
    for m in re.finditer(r'pub static (\w+): Decl = Decl \{\s*key: "([^"]*)",\s*group: Group::(\w+),\s*name: "([^"]*)",\s*about: "([^"]*)",\s*'
                         r'kind: Kind::Number \{ min: (\w+), max: (\w+), unit: "([^"]*)" \},\s*shipped: (\d+),\s*\};', s):
        d[m[1]] = Decl(m[1], m[2], m[3], m[4], m[5], "number", (*(int(b) if b.isdigit() else named[b] for b in (m[6], m[7])), m[8]), int(m[9]))
    want = len(re.findall(r"^(?:switch|choice)!\(", s, flags=re.M)) + len(re.findall(r"^pub static \w+: Decl", s, flags=re.M))
    assert len(d) == want, f"vis_set.rs declares {want} settings and {len(d)} were read"
    v = open(os.path.join(SRC, "vis.rs"), encoding="utf-8").read()
    items = {m[1]: (m[2], m[3]) for m in re.finditer(r'info\(VisId::(\w+), "([\w.-]+)", "([^"]*)"', v)}
    of = s[s.index("pub fn of("):]
    out = {}
    for m in re.finditer(r"VisId::(\w+) => vec!\[(.*?)\],", of, flags=re.S):
        out[m[1]] = [d[x] for x in re.findall(r"&(\w+)", m[2])]
    every = [d[x] for x in re.findall(r"&(\w+)", re.search(r"d\.extend\(\[(.*?)\]\)", of)[1])]
    none = set(re.findall(r"VisId::(\w+)", re.search(r"((?:VisId::\w+(?: \| )?)+) => \{\}", of)[1]))
    session = set(re.findall(r"VisId::(\w+)", re.search(r"((?:VisId::\w+(?: \| )?)+) => d\.push\(&RATE_SESSION\)", of)[1]))
    order = list(GROUPS.values())
    res = {}
    for vid, own in out.items():
        l = own + every + ([] if vid in none else [d["RATE_SESSION"]] if vid in session else [d["RATE"]])
        l.sort(key=lambda x: order.index(x.group))
        res[items[vid][0]] = l
    return res


def shared():
    """What every visual has, whatever it is of: these are said once."""
    of = declared()
    return [x for x in next(iter(of.values())) if sum(any(y.ident == x.ident for y in l) for l in of.values()) >= len(of) - 1 or x.key == "rate"]


if __name__ == "__main__":
    for item, l in declared().items():
        print(f"{item}: " + "; ".join(f"{x.group}: {x.name} = {x.words(x.shipped)}" for x in l))
