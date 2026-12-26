"""Build README.md, the whitepaper of the crate, from research/whitepaper_src.md.

The source has one paragraph a line. This script

  - numbers the sections as a report in IEEE style does: `## Title {#label}` becomes `## III. Title`,
    `### Title {#label}` becomes `### A. Title`, and `{S:label}` in the text becomes `III-A`;
  - numbers equations `{E:label}`, tables `{T:label}` (Roman) and figures `{F:label}` in the order
    in which they come;
  - numbers the citations `[[KEY]]` in the order of first citation, and writes the list of
    references in IEEE style from the data at the end of the source, each entry marked by how the
    source was read, as research/literature.md records it;
  - wraps the prose to 100 columns.

It stops at a label, a key or a reading level that it cannot resolve.

Usage:  python -I -X utf8 research/tools/build_readme.py      (from the folder of the crate)
"""
import io
import os
import re
import sys

HERE = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SRC = os.path.join(HERE, "research", "whitepaper_src.md")
REVIEW = os.path.join(HERE, "research", "literature.md")
OUT = os.path.join(HERE, "README.md")
DATA_MARK = "<!-- reference data"
WIDTH = 100
PROCEEDINGS = re.compile(r"[Cc]onference|Symposium|Workshop|Proceedings|Congress|Colloquium|Lecture Notes|\((?:[A-Z-]+ )?\d{4}\)|^[A-Z]+ (?:\d{4}|[XVI]+)$"
                         r"|\((DATE|DAC|ICCAD|ICCD|FMCAD|CAV|NANO|ISCAS)\)|Complexity of Simple Programs")
# Entries that the general rule below would set wrongly, written out.
WRITTEN = {
    "LLS": 'LifeWiki, "Logic Life Search," as the page stood on 2026-12-24.',
    "Snark": 'LifeWiki, "Snark," as the page stood on 2026-12-24.',
    "Car20": 'N. Carlini, "Digital Logic Gates on Conway\'s Game of Life, Part 1," 2020.',
    "Car22": 'N. Carlini, "Multiplexing Circuits on the Game of Life, Part 5," 2022.',
    "Tha70": 'J. W. Thatcher, "Universality in the von Neumann cellular model," in *Essays on Cellular Automata*, A. W. Burks, Ed. University of Illinois Press, 1970, pp. 132–186.',
    "KPB90": 'V. B. Kudryavtsev, A. S. Podkolzin, and A. A. Bolotov, *Osnovy teorii odnorodnykh struktur*. Moscow: Nauka, 1990.',
    "FIC": 'Chair for Design Automation, Technical University of Munich, "fiction: design automation for field-coupled nanotechnologies," GitHub repository, '
           'version 0.8.0 and the main branch as it stood on 2026-12-26: README, upgrade notes, and the documentation in the source.',
}


def roman(n):
    out = ""
    for v, s in ((10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")):
        while n >= v:
            out += s
            n -= v
    return out


# ---- references ------------------------------------------------------------------------------------

def split_authors(text):
    """The authors of an entry and what follows them. The authors end at the first full stop that
    does not follow an initial."""
    for m in re.finditer(r"\. ", text):
        word = text[:m.start()].split(" ")[-1]
        if not re.fullmatch(r"(?:[A-Z]\.-)?[A-Z]", word):
            return text[:m.start()], text[m.end():]
    raise SystemExit("no end of the authors found: " + text[:80])


def ieee_authors(a):
    a = a.replace(" and others", ", et al.").replace(", ,", ",")
    names = [n.strip() for n in a.split(",") if n.strip()]
    if names and names[-1] == "et al.":
        return ", ".join(names[:-1]) + " *et al.*"
    if len(names) == 1:
        return names[0]
    if len(names) == 2:
        return names[0] + " and " + names[1]
    return ", ".join(names[:-1]) + ", and " + names[-1]


def ieee(key, text, url):
    """An entry of the source ('Authors. Title. *Container* 12 (3), pp. 1-9, 1999.') in IEEE style."""
    text = " ".join(text.split())
    tail = ""
    if url.startswith("https://doi.org/"):
        tail = ", doi: " + url[len("https://doi.org/"):] + "."
    elif url:
        tail = ". [Online]. Available: " + url
    if key in WRITTEN:
        return WRITTEN[key] + (tail[1:] if tail.startswith(". ") else " " + tail[2:].replace("doi: ", "doi: ", 1) if tail else "")
    authors, rest = split_authors(text)
    authors = ieee_authors(authors)
    if rest.startswith("*"):                                   # a thesis, a book or a repository: the title itself in italics
        m = re.match(r"\*(.+?)\.?\*\.?\s*(.*)$", rest)
        title, more = m.group(1), m.group(2).rstrip(".")
        out = '%s, *%s*' % (authors, title) + (", " + more if more else "")
        return out + (tail if tail else ".")
    m = re.match(r"(.+?)\. \*(.+?)\*(.*)$", rest)
    if not m:                                                  # a preprint: 'Title. arXiv:1234.5678, 2021. Also ...'
        m2 = re.match(r"(.+?)\. (arXiv:\S+), (\d{4})\.\s*(.*)$", rest)
        if not m2:
            raise SystemExit("an entry of a shape that the build does not know: " + key)
        out = '%s, "%s," %s, %s.' % (authors, m2.group(1), m2.group(2), m2.group(3))
        return out + (" " + m2.group(4) if m2.group(4) else "")
    title, cont, loc = m.group(1), m.group(2), m.group(3).strip().rstrip(".")
    parts = []
    year = None
    for part in [x.strip() for x in loc.split(",") if x.strip()]:
        if re.fullmatch(r"\d{4}", part):
            year = part
        elif part.startswith("pp. "):
            parts.append("pp. " + part[4:].replace("-", "–"))
        elif part.startswith("art. "):
            parts.append("Art. no. " + part[5:])
        elif re.fullmatch(r"(?:[A-Z]+-)?\d+[a-z]?(?: \([^)]+\))?", part):
            vol = re.match(r"((?:[A-Z]+-)?\d+[a-z]?)(?: \(([^)]+)\))?", part)
            parts.append("vol. " + vol.group(1))
            if vol.group(2):
                parts.append("no. " + vol.group(2))
        else:
            parts.append(part)
    if year:
        parts.append(year)
    out = '%s, "%s," %s*%s*' % (authors, title, "in " if PROCEEDINGS.search(cont) else "", cont)
    out += (", " + ", ".join(parts) if parts else "")
    return out + (tail if tail else ".")


def surnames(text):
    """The authors of an entry as a sentence names them: 'Leiserson and Saxe', 'Walter *et al.*'."""
    authors, _ = split_authors(" ".join(text.split()))
    names = []
    for a in authors.replace(" and others", "").split(","):
        words = [w for w in a.split() if not re.fullmatch(r"(?:[A-Z]\.-?)+", w)]
        if words:
            names.append(" ".join(words))
    if len(names) == 1:
        return names[0]
    if len(names) == 2:
        return names[0] + " and " + names[1]
    return names[0] + " *et al.*"


def reading_levels():
    """How each source was read, from the list of the review: '- [[KEY]] ... Read: abstract.'"""
    text = io.open(REVIEW, encoding="utf-8").read()
    h = text.index("## 8. References")
    out = {}
    for m in re.finditer(r"(?ms)^- \[\[(\w+)\]\] (.*?)(?=^- \[\[|^\[\w+\]: )", text[h:]):
        got = re.search(r"Read: ([^.]*)\.\s*$", " ".join(m.group(2).split()))
        if got:
            out[m.group(1)] = got.group(1)
    return out


def mark(level):
    if level == "record":
        return "‡ "
    if level == "abstract" or level.startswith("summary") or level.startswith("review"):
        return "† "
    if level in ("full text", "parts") or level.startswith("full text of") or level.startswith("web page"):
        return ""
    raise SystemExit("a reading level that the build does not know: " + level)


# ---- wrapping --------------------------------------------------------------------------------------

SP = "\u2420"


def wrap(par):
    lead = ""
    if par.startswith("> "):
        lead, par = "> ", par[2:]
    par = re.sub(r"\$`.*?`\$|`[^`]*`|\]\([^)]*\)", lambda m: m.group(0).replace(" ", SP), par)
    m = re.match(r"(- |\d+\. )", par)
    indent = " " * len(m.group(1)) if m else ""
    lines, cur = [], ""
    for w in par.split(" "):
        pre = indent if lines else ""
        if cur and len(lead + pre + cur + " " + w) > WIDTH:
            lines.append(lead + pre + cur)
            cur = w
        else:
            cur = (cur + " " + w) if cur else w
    lines.append(lead + (indent if lines else "") + cur)
    return "\n".join(lines).replace(SP, " ")


def wrap_all(text):
    out, code = [], False
    for line in text.split("\n"):
        if line.startswith("```"):
            code = not code
            out.append(line)
        elif code or not line.strip() or line.startswith(("#", "|", "![", "---", "<!--")) or re.match(r"\[[^\]]+\]: ", line):
            out.append(line)
        else:
            out.append(wrap(line))
    return "\n".join(out)


# ---- the build -------------------------------------------------------------------------------------

def main():
    src = io.open(SRC, encoding="utf-8").read()
    body, data = src.split(DATA_MARK, 1)
    entries = {m.group(1): m.group(2) for m in re.finditer(r"(?m)^- \[\[(\w+)\]\] (.+)$", data)}
    links = dict(re.findall(r"(?m)^\[(\w+)\]: (\S+)$", data))

    # sections
    label, n2, n3, lines = {}, 0, 0, []
    for line in body.split("\n"):
        m = re.match(r"(##|###) (.+?) \{(#[\w-]+|-)\}$", line)
        if not m:
            if re.match(r"#{2,3} ", line):
                raise SystemExit("a heading without a label: " + line)
            lines.append(line)
            continue
        level, title, tag = m.groups()
        if tag == "-":
            lines.append("%s %s" % (level, title))
            continue
        if level == "##":
            n2, n3 = n2 + 1, 0
            label[tag[1:]] = roman(n2)
            lines.append("## %s. %s" % (roman(n2), title))
        else:
            n3 += 1
            label[tag[1:]] = "%s-%s" % (roman(n2), chr(64 + n3))
            lines.append("### %s. %s" % (chr(64 + n3), title))
    body = "\n".join(lines)
    unknown = sorted(set(re.findall(r"\{S:([\w-]+)\}", body)) - set(label))
    if unknown:
        raise SystemExit("sections that are not defined: %s" % unknown)
    body = re.sub(r"\{S:([\w-]+)\}", lambda m: label[m.group(1)], body)

    # equations, tables, figures
    eqs = []
    for block in re.findall(r"(?s)```math\n(.*?)```", body):
        for k in re.findall(r"\{E:(\w+)\}", block):
            if k in eqs:
                raise SystemExit("an equation label used twice: " + k)
            eqs.append(k)
    tabs = re.findall(r"\*\*TABLE \{T:(\w+)\}\.\*\*", body)
    figs = re.findall(r"\*\*Fig\. \{F:(\w+)\}\.\*\*", body)
    for kind, order, show in (("E", eqs, str), ("T", tabs, roman), ("F", figs, str)):
        used = set(re.findall(r"\{%s:(\w+)\}" % kind, body))
        if used - set(order):
            raise SystemExit("%s labels that are not defined: %s" % (kind, sorted(used - set(order))))
        body = re.sub(r"\{%s:(\w+)\}" % kind, lambda m: show(order.index(m.group(1)) + 1), body)

    # citations
    order = []
    for k in re.findall(r"\[\[@?(\w+)\]\]", body):
        if k not in order:
            order.append(k)
    missing = [k for k in order if k not in entries or k not in links]
    if missing:
        raise SystemExit("cited without an entry or a link: %s" % missing)
    unused = [k for k in entries if k not in order]
    levels = dict(re.findall(r"(?m)^@read (\w+) (.+)$", data))      # sources that the review does not list
    levels.update(reading_levels())
    no_level = [k for k in order if k not in levels]
    if no_level:
        raise SystemExit("cited here and not in the review, so that how they were read is not on record: %s" % no_level)
    num = {k: i + 1 for i, k in enumerate(order)}
    body = re.sub(r"\[\[@(\w+)\]\]", lambda m: "%s [\\[%d\\]]" % (surnames(entries[m.group(1)]), num[m.group(1)]), body)
    body = re.sub(r"\[\[(\w+)\]\]", lambda m: "[\\[%d\\]]" % num[m.group(1)], body)
    refs = ["[%d] %s%s" % (num[k], mark(levels[k]), ieee(k, entries[k], links[k])) for k in order]
    body = body.replace("{REFERENCES}", "\n\n".join(refs))
    # a number that the paper takes from the review: how many references the review has
    review = io.open(REVIEW, encoding="utf-8").read()
    n_review = len(re.findall(r"(?m)^- \[\[\w+\]\] ", review[review.index("## 8. References"):]))
    said = set(re.findall(r"review of (?:the literature with )?(\d+) (?:sources|references)", body))
    if said != {str(n_review)}:
        raise SystemExit("the paper gives the review %s references; it has %d" % (sorted(said), n_review))
    left = sorted(set(re.findall(r"\{(?:[SETF]:[\w-]+|REFERENCES)\}", body)))
    if left:
        raise SystemExit("placeholders left: %s" % left)

    text = wrap_all(body).rstrip("\n") + "\n\n<!-- citations -->\n" + "\n".join("[\\[%d\\]]: #references" % n for n in range(1, len(order) + 1)) + "\n"
    text = "\n".join(l.rstrip() for l in text.split("\n"))
    io.open(OUT, "w", encoding="utf-8", newline="\n").write(text)
    long = [i + 1 for i, l in enumerate(text.split("\n")) if len(l) > WIDTH and not l.startswith(("|", "[", "![")) and "](" not in l]
    marks = {m: sum(1 for k in order if mark(levels[k]).strip() == m) for m in ("†", "‡", "")}
    print("sections: %d, with %d subsections | equations %d, tables %d, figures %d" % (n2, len(label) - n2, len(eqs), len(tabs), len(figs)))
    print("references: %d (%d read in abstract, summary or review; %d by record; %d in full or in part) | entries never cited: %s"
          % (len(order), marks["†"], marks["‡"], marks[""], unused))
    print("lines: %d | over %d columns: %s" % (text.count("\n"), WIDTH, long[:8]))


if __name__ == "__main__":
    main()
