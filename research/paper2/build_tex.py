"""Typeset paper_src.md as an IEEE paper (IEEEtran, journal, A4) for arXiv.

Usage, from the repository's root:

    python research/paper2/build_tex.py [--ref REF] [--no-figures] [--compile]

writes research/paper2/arxiv/paper.tex and, unless --no-figures, the figures as PDF into
research/paper2/arxiv/figures (fig_pdf.py, which needs Chrome or Edge). That folder is what goes
to arXiv. --compile builds it with pdflatex in research/out/latex, prints the warnings that matter,
copies the PDF to research/out/paper.pdf and packs research/out/ghl-arxiv.tar.gz.

The source is the same paper_src.md that build_paper.py turns into paper.md, read with the same
conventions: [@key] citations numbered in order of first use from build_paper.py's REFS, tables
numbered by {T:key}, display equations numbered "(n)" at their end. A link to a file of the
repository becomes a link to it on GitHub at REF (by default the commit checked out), a link into
a submodule a link to the pinned commit of that repository.
"""
import argparse
import ast
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tarfile

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SRC = HERE / "paper_src.md"
OUT = HERE / "arxiv"
BUILD = ROOT / "research" / "out" / "latex"
REPO_WEB = "https://github.com/FredericaBernkastel/GHL"


# ---------------------------------------------------------------------------------------------
# what build_paper.py knows: the references, the note above them, the submodules' web addresses


def from_build_paper():
    tree = ast.parse((HERE / "build_paper.py").read_text(encoding="utf-8"))
    found = {}
    for node in tree.body:
        if isinstance(node, ast.Assign) and len(node.targets) == 1 and isinstance(node.targets[0], ast.Name):
            name = node.targets[0].id
            if name in ("REFS", "PREAMBLE", "SUBMODULE_WEB"):
                found[name] = ast.literal_eval(node.value)
    return found["REFS"], found["PREAMBLE"], found["SUBMODULE_WEB"]


REFS, REF_NOTE, SUBMODULE_WEB = from_build_paper()


def git(*args):
    return subprocess.run(["git", "-C", str(ROOT), *args], capture_output=True, text=True, check=True).stdout.strip()


def pinned(sub):
    out = git("ls-files", "-s", "--", f"research/{sub}").split()
    assert out and out[0] == "160000", f"research/{sub} is not a submodule"
    return out[1]


# ---------------------------------------------------------------------------------------------
# text


UNICODE = {
    "\u00d7": r"$\times$", "\u2013": "--", "\u2014": "---", "\u2020": r"{\upshape\textdagger}", "\u00b5": r"\plexmicro{}",
    "\u2019": "'", "\u00fc": r"\"u", "\u00f6": r"\"o", "\u00a9": r"\textcopyright{}", "\u2192": r"$\rightarrow$",
    "\u2212": r"$-$", "\u00a0": "~",
}
SPECIAL = {
    "\\": r"\textbackslash{}", "&": r"\&", "%": r"\%", "$": r"\$", "#": r"\#", "_": r"\_", "{": r"\{",
    "}": r"\}", "~": r"\textasciitilde{}", "^": r"\textasciicircum{}", "<": r"\textless{}", ">": r"\textgreater{}",
    "|": r"\textbar{}",
}


def esc(s):
    """Plain text, LaTeX-escaped, with straight quotes turned the right way."""
    out = []
    for i, ch in enumerate(s):
        prev = s[i - 1] if i else " "
        if ch == '"':
            out.append("``" if prev.isspace() or prev in "([" else "''")
        elif ch == "'" and (prev.isspace() or prev in "(["):
            out.append("`")
        elif ch in SPECIAL:
            out.append(SPECIAL[ch])
        elif ch in UNICODE:
            out.append(UNICODE[ch])
        elif ord(ch) > 127:
            raise SystemExit(f"no LaTeX form for {ch!r} (U+{ord(ch):04X}); add it to UNICODE")
        else:
            out.append(ch)
    return "".join(out)


def tt(s):
    """Inline code: typewriter, breakable after separators so that long names fit a column."""
    out = []
    for i, ch in enumerate(s):
        if ch == "-" and i + 1 < len(s) and s[i + 1] == "-":
            out.append("-{}")
            continue
        out.append(SPECIAL.get(ch) or UNICODE.get(ch) or ch)
        if ch in "/_.:,=" and 0 < i < len(s) - 1:
            out.append(r"\allowbreak{}")
    return r"\texttt{" + "".join(out) + "}"


def url_arg(u):
    return u.replace("\\", "/").replace("%", r"\%").replace("#", r"\#")


class Links:
    """Where a link of the source goes in the PDF."""

    def __init__(self, ref):
        self.ref = ref
        self.subs = {sub: pinned(sub) for sub in SUBMODULE_WEB}

    def target(self, href):
        if re.match(r"[a-z]+:", href):
            return href
        path = href.split("#")[0]
        for sub, web in SUBMODULE_WEB.items():
            if path.startswith(f"research/{sub}/"):
                return web.format(commit=self.subs[sub], path=path[len(f"research/{sub}/"):])
        local = ROOT / re.sub(r"%20", " ", path)
        assert local.exists(), f"link to a missing file: {href}"
        kind = "tree" if local.is_dir() else "blob"
        return f"{REPO_WEB}/{kind}/{self.ref}/{path.rstrip('/')}"


TOKEN = re.compile(
    r"(?P<code>`[^`]+`)"
    r"|(?P<cites>\[@\w+\](?:,\s*\[@\w+\])*)"
    r"|(?P<link>\[(?P<ltext>(?:[^\[\]]|\[[^\]]*\])+)\]\((?P<lhref>[^)\s]+)\))"
    r"|(?P<auto><(?P<aurl>https?://[^>\s]+)>)"
    r"|(?P<mail><(?P<maddr>[^@\s<>]+@[^@\s<>]+)>)"
    r"|(?P<math>\$(?P<mbody>[^$]+?)\$)"
    r"|(?P<bold>\*\*(?P<btext>.+?)\*\*)"
    r"|(?P<ital>\*(?P<itext>[^*\s](?:[^*]*[^*\s])?)\*)"
    r"|(?P<tref>\{T:(?P<tkey>\w+)\})"
    r"|(?P<ph>\x00(?P<phn>\d+)\x00)"
)


class Inline:
    def __init__(self, links, protected=None):
        self.links = links
        self.protected = protected if protected is not None else []

    def __call__(self, s):
        out, text, pos = [], [], 0
        while pos < len(s):
            m = TOKEN.match(s, pos)
            if not m:
                text.append(s[pos])
                pos += 1
                continue
            if text:
                out.append(esc("".join(text)))
                text = []
            k = m.lastgroup if m.lastgroup in ("code", "cites", "link", "auto", "mail", "math", "bold", "ital", "tref", "ph") else None
            g = m.groupdict()
            if g["code"]:
                out.append(tt(g["code"][1:-1]))
            elif g["cites"]:
                keys = re.findall(r"@(\w+)", g["cites"])
                for key in keys:
                    assert key in REFS, f"unknown reference {key}"
                if out and out[-1].endswith(" "):
                    out[-1] = out[-1][:-1] + "~"
                out.append(r"\cite{" + ",".join(keys) + "}")
            elif g["link"]:
                out.append(r"\href{" + url_arg(self.links.target(g["lhref"])) + "}{" + self(g["ltext"]) + "}")
            elif g["auto"]:
                out.append(r"\url{" + url_arg(g["aurl"]) + "}")
            elif g["mail"]:
                out.append(r"\href{mailto:" + g["maddr"] + r"}{\nolinkurl{" + g["maddr"] + "}}")
            elif g["math"]:
                out.append("$" + g["mbody"] + "$")
            elif g["bold"]:
                out.append(r"\textbf{" + self(g["btext"]) + "}")
            elif g["ital"]:
                out.append(r"\emph{" + self(g["itext"]) + "}")
            elif g["tref"]:
                if out and out[-1].endswith("Table "):
                    out[-1] = out[-1][:-1] + "~"
                out.append(r"\ref{tab:" + g["tkey"] + "}")
            elif g["ph"]:
                out.append(self.protected[int(g["phn"])])
            pos = m.end()
        if text:
            out.append(esc("".join(text)))
        return "".join(out)


# ---------------------------------------------------------------------------------------------
# blocks


# Display equations too wide for a column, broken where the source separates their parts by \qquad
# ("parts") or, within a part, before the operators listed ("breaks").
EQ_BREAKS = {
    "1": {"parts": True}, "7": {"parts": True}, "8": {"parts": True}, "12": {"parts": True},
    "13": {"breaks": [r"\lor"]}, "14": {"breaks": [r"\Rightarrow"]}, "16": {"parts": True},
    "17": {"parts": True}, "18": {"parts": True},
}


def top_level_split(tex, seps):
    """Split tex at the separators that lie outside braces and \\left...\\right pairs."""
    parts, depth, cur, i = [], 0, "", 0
    while i < len(tex):
        if tex.startswith(r"\left", i) and not tex[i + 5:i + 6].isalpha():
            depth += 1
        elif tex.startswith(r"\right", i) and not tex[i + 6:i + 7].isalpha():
            depth -= 1
        ch = tex[i]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        hit = next((sep for sep in seps if depth == 0 and tex.startswith(sep, i)), None)
        if hit:
            parts.append(cur.strip())
            cur = hit if hit.strip() != r"\qquad" else ""
            i += len(hit)
            continue
        cur += ch
        i += 1
    parts.append(cur.strip())
    return [p for p in parts if p]


def equation(body, tag):
    plan = EQ_BREAKS.get(tag)
    if not plan:
        return "\\begin{equation}\n" + body + "\n\\tag{" + tag + "}\n\\end{equation}"
    lines = []
    for part in top_level_split(body, [r"\qquad"]) if plan.get("parts") else [body]:
        part = part.rstrip(",").rstrip() + ("," if part.rstrip().endswith(",") else "")
        pieces = top_level_split(part, plan.get("breaks", [])) if plan.get("breaks") else [part]
        lines.append("&" + pieces[0])
        lines += ["&\\quad " + p for p in pieces[1:]]
    return ("\\begin{equation}\n\\begin{aligned}\n" + " \\\\\n".join(lines) + "\n\\end{aligned}\n\\tag{" + tag
            + "}\n\\end{equation}")


TABLES = {
    # key: (environment width weights or a tabular spec, font size)
    "circuits": ("tabular", "l r l r r l r r", r"\footnotesize"),
    "sets": ("tabularx", [1.0, 1.5, 1.5, 0.9, 0.45], r"\footnotesize"),
    "ablation": ("tabularx", [1.7, 1.5, 1.0, 0.55], r"\footnotesize"),
    "reproduce": ("tabularx", [0.45, 3.0], r"\small"),
}
# Tables set in the text where they stand, across both columns (cuted's strip), not floated: the
# appendix's table, which as a float would land among the references that follow the appendix.
TABLES_IN_PLACE = {"reproduce"}

# Fig. 1 in three parts, a page each: (file, what it shows, float placement). Each part is as large as
# the page allows: the text width, or the height left beside its caption, whichever binds first.
FIG1_PARTS = [
    ("ghl_overview_1", "the terms, panels 1 and 2", "p"),
    ("ghl_overview_2", "panel 3 and the GPU's tiles of panel 4", "p"),
    ("ghl_overview_3", "the GPU's block diagram of panel 4, and panel 5", "!tp"),
]


def table_tex(key, caption, rows, inline):
    kind, spec, size = TABLES[key]
    head, body = rows[0], rows[1:]
    ncols = len(head)
    if kind == "tabular":
        cols = spec.split()
        begin, end = r"\begin{tabular}{" + "".join(cols) + "}", r"\end{tabular}"
    else:
        total = sum(spec)
        cols = [r">{\raggedright\arraybackslash\hsize=" + f"{len(spec) * w / total:.3f}" + r"\hsize}X" for w in spec]
        begin, end = r"\begin{tabularx}{\textwidth}{" + "".join(cols) + "}", r"\end{tabularx}"
    assert len(cols) == ncols, f"table {key}: {ncols} columns, layout for {len(cols)}"
    in_place = key in TABLES_IN_PLACE
    lines = [r"\begin{strip}" if in_place else r"\begin{table*}[!tp]",
             (r"\tablecaption{" if in_place else r"\caption{") + caption + "}", r"\label{tab:" + key + "}",
             # a table set in place closes its page (the appendix's): one size larger and roomier rows
             r"\centering", size, r"\setlength{\tabcolsep}{4pt}",
             r"\renewcommand{\arraystretch}{" + ("1.6" if in_place else "1.1") + "}", begin,
             r"\toprule", " & ".join(inline(c) for c in head) + r" \\", r"\midrule"]
    for r in body:
        assert len(r) == ncols, f"table {key}: row of {len(r)} cells"
        lines.append(" & ".join(inline(c) for c in r) + r" \\")
    lines += [r"\bottomrule", end, r"\end{strip}" if in_place else r"\end{table*}"]
    return "\n".join(lines)


def split_row(line):
    cells = line.strip().strip("|").split("|")
    return [c.strip() for c in cells]


# Pseudocode, highlighted: "for", "if", "else", "unless" and "while" only where they start a statement
# (after the line number and indent, a ": " or a "; "), so that "for" or "if" inside a sentence stays plain;
# "not" after "if"; "return" and "continue" wherever they occur; comments (# ...) and notes of sections
# ("(Section IV)") and other notes set off at the end of a line as remarks; "Input:" as a label; line
# numbers dimmed.
ALG_STATEMENT = re.compile(r"(?:(?:(?<=^)|(?<=: )|(?<=; ))(?:for|if|else|unless|while)\b(?: not\b)?)"
                           r"|\b(?:return|continue)\b")
ALG_REMARK = re.compile(r"#.*$|\(Sections? [^)]*\)|(?<=  )\([^()]*\)\s*$")  # also a note set off at a line's end


def alltt_esc(s):
    return s.replace("\\", r"\textbackslash{}").replace("{", r"\{").replace("}", r"\}")


def highlight_code(code):
    """One line of pseudocode after its number and indent, as alltt text with colour commands."""
    out, pos = [], 0
    marks = [(m.start(), m.end(), "rem") for m in ALG_REMARK.finditer(code)]
    for m in ALG_STATEMENT.finditer(code):
        if not any(a <= m.start() < b for a, b, _ in marks):
            marks.append((m.start(), m.end(), "kw"))
    for a, b, kind in sorted(marks):
        out.append(alltt_esc(code[pos:a]))
        piece = alltt_esc(code[a:b])
        out.append(r"\textcolor{algkw}{\textbf{" + piece + "}}" if kind == "kw" else r"\textcolor{algrem}{\textit{" + piece + "}}")
        pos = b
    out.append(alltt_esc(code[pos:]))
    return "".join(out)


def highlight_line(line):
    if m := re.match(r"^(Input:)(.*)$", line):
        return r"\textbf{" + m[1] + "}" + alltt_esc(m[2])
    if m := re.match(r"^(\s*)(\d+)(\s+)(.*)$", line):
        return m[1] + r"\textcolor{algnum}{" + m[2] + "}" + m[3] + highlight_code(m[4])
    if m := re.match(r"^(\s+)(.*)$", line):  # a statement continued from the line before
        return m[1] + highlight_code(m[2])
    return highlight_code(line)


def algorithm_tex(lines):
    title = lines[0].strip()
    m = re.match(r"(Algorithm \d+)\s+(.*)", title)
    body = "\n".join(highlight_line(l) for l in lines[1:]).strip("\n")
    return ("\\begin{figure*}[!tp]\n\\hrule\\vspace{4pt}\n\\noindent{\\footnotesize\\textbf{" + m[1] + "}\\quad "
            + esc(m[2]) + "}\n\\vspace{2pt}\\hrule\n{\\scriptsize\n\\begin{alltt}\n" + body
            + "\n\\end{alltt}}\n\\vspace{-2pt}\\hrule\n\\end{figure*}")


def figure_tex(path, caption, inline):
    name = pathlib.Path(path).stem
    cap = re.sub(r"^\*\*Fig\. \d+\.\*\*\s*", "", caption)
    if name == "ghl_overview":
        out = []
        n = len(FIG1_PARTS)
        for i, (part, what, place) in enumerate(FIG1_PARTS):
            if i == 0:
                text = inline(cap) + f" Part 1 of {n}: {what}."
                room = r"\textheight-5\baselineskip"
            else:
                text = f"GHL at a glance (continued), part {i + 1} of {n}: {what}."
                room = r"\textheight-3\baselineskip"
            out.append("\\begin{figure*}[" + place + "]\n\\centering\n\\includegraphics[width=\\textwidth,height=\\dimexpr "
                       + room + "\\relax,keepaspectratio]{figures/" + part + ".pdf}\n"
                       + ("" if i == 0 else "\\addtocounter{figure}{-1}\n") + "\\caption{" + text + "}\n"
                       + ("\\label{fig:overview}\n" if i == 0 else "") + "\\end{figure*}")
        return "\n\n".join(out)
    return ("\\begin{figure*}[!tp]\n\\centering\n\\includegraphics[width=\\textwidth]{figures/" + name + ".pdf}\n"
            "\\caption{" + inline(cap) + "}\n\\end{figure*}")


def bibliography(order, links):
    items = []
    for key in order:
        protected = []
        text = REFS[key]

        def keep(tex):
            protected.append(tex)
            return f"\x00{len(protected) - 1}\x00"

        # bare URLs and DOIs become links before the Markdown is read (a DOI may hold parentheses)
        text = re.sub(r"doi: (10\.\S+?)(?=[.,]?(?:\s|$))", lambda m: "doi: " + keep(
            r"\href{https://doi.org/" + url_arg(m[1]) + "}{" + esc(m[1]) + "}"), text)
        text = re.sub(r"(?<![(<])(https?://\S+?)(?=[.,]?(?:\s|$))", lambda m: keep(r"\url{" + url_arg(m[1]) + "}"), text)
        items.append(r"\bibitem{" + key + "}\n" + Inline(links, protected)(text))
    return ("\\begin{thebibliography}{" + str(len(order)) + "}\n\\item[] {\\footnotesize " + esc(REF_NOTE) + "}\n\n"
            + "\n\n".join(items) + "\n\\end{thebibliography}")


PREAMBLE = r"""\documentclass[journal,a4paper,9pt]{IEEEtran}
%% Fonts: IBM Plex Sans for the text, IBM Plex Mono for code, and for mathematics newtxsf's sans
%% symbols with the letters, digits, Greek and operator names taken from Plex Sans by mathastext.
\usepackage[LGR,T1]{fontenc}
\usepackage{amsmath}
\usepackage{newtxsf}
\usepackage[sfdefault]{plex-sans}
\usepackage[scale=0.88]{plex-mono}
\usepackage[italic,LGRgreek,defaultmathsizes]{mathastext}
%% the micro sign from Plex Sans's own Greek (LGR "m" is mu), not from a companion font Plex lacks
\newcommand{\plexmicro}{{\fontencoding{LGR}\selectfont m}}
%% Headings in bold: sections larger and centred (in place of the small capitals Plex lacks), subsections
%% in bold italics; the spacing is IEEEtran's own for journals.
\makeatletter
\def\section{\@startsection{section}{1}{\z@}{3.0ex plus 1.5ex minus 1.5ex}{0.7ex plus 1ex minus 0ex}%%
  {\normalfont\large\bfseries\centering}}
\def\subsection{\@startsection{subsection}{2}{\z@}{3.5ex plus 1.5ex minus 1.5ex}{0.7ex plus .5ex minus 0ex}%%
  {\normalfont\normalsize\bfseries\itshape}}
%% Figure captions in italics, one size below IEEEtran's; table captions as the class sets them. The
%% class's own caption macro for journals, with the figure branch's font replaced.
\newcommand{\figcapfont}{\normalfont\scriptsize\itshape}
\long\def\@makecaption#1#2{%%
\ifx\@captype\@IEEEtablestring%%
\footnotesize\bgroup\par\centering\@IEEEtabletopskipstrut{\normalfont\footnotesize #1}\\{\normalfont\footnotesize\scshape #2}\par\addvspace{0.5\baselineskip}\egroup%%
\@IEEEtablecaptionsepspace
\else
\@IEEEfigurecaptionsepspace
\setbox\@tempboxa\hbox{\figcapfont {#1.}\nobreakspace\nobreakspace #2}%%
\ifdim \wd\@tempboxa >\hsize%%
\setbox\@tempboxa\hbox{\figcapfont {#1.}\nobreakspace\nobreakspace}%%
\parbox[t]{\hsize}{\figcapfont\noindent\unhbox\@tempboxa#2}%%
\else%%
\hbox to\hsize{\figcapfont\box\@tempboxa\hfil}%%
\fi\fi}
\makeatother
\usepackage{graphicx}
%% citations as superscript numbers in brackets, one pair to a group ([13--16], [17,18]), in the monospace
%% font, so that they do not read as powers; set after any punctuation that follows them
\usepackage[superscript]{cite}
\makeatletter
\def\@citess#1{\mbox{$\m@th^{\hbox{\OverciteFont\ttfamily[#1]}}$}}
\makeatother
%% IEEEtran separates bracketed numbers by "], [" and "]--["; within one pair, a comma and a dash
\AtBeginDocument{\renewcommand{\citepunct}{,\penalty\citepunctpenalty}\renewcommand{\citedash}{--}}
\usepackage{array,tabularx,booktabs}
%% a table set across both columns where it stands in the text, with a numbered caption (as capt-of does)
\usepackage{cuted}
\makeatletter
\newcommand{\tablecaption}{\def\@captype{table}\caption}
\makeatother
%% pseudocode: alltt keeps the spacing, xcolor the highlighting (keywords, remarks, line numbers)
\usepackage{alltt}
\usepackage{xcolor}
\definecolor{algkw}{rgb}{0.0,0.2,0.55}
\definecolor{algrem}{gray}{0.42}
\definecolor{algnum}{gray}{0.55}
\usepackage{xurl}
%% xurl may break a URL after any character: prefer its slashes and colons, and do not letter-space it
\Urlmuskip=0mu plus 0.3mu
\def\UrlBreakPenalty{4000}
\def\UrlBigBreakPenalty{50}
\usepackage{hyperref}
\hypersetup{colorlinks=true,linkcolor=black,citecolor=black,urlcolor=[rgb]{0.0,0.2,0.55},
  pdftitle={%(pdftitle)s},pdfauthor={%(pdfauthor)s}}
\providecommand{\lt}{<}
\providecommand{\gt}{>}
\interdisplaylinepenalty=2500
\setlength{\emergencystretch}{1.5em}
"""


def convert(ref):
    links = Links(ref)
    inline = Inline(links)
    lines = SRC.read_text(encoding="utf-8").split("\n")

    # citation order as build_paper.py numbers them
    order = []
    for grp in re.findall(r"\[(@[^\]]+)\]", "\n".join(lines)):
        for k in re.findall(r"@(\w+)", grp):
            if k not in order:
                order.append(k)

    title = author = email = affil = abstract = keywords = license_ = doi = None
    body, appendix, acknowledgment = [], [], []
    held = []  # tables set in place, with the part of the paper each closes
    target = body
    para = []
    i = 0
    first_section = True
    pending_parstart = False
    section_kind = None

    def flush():
        nonlocal para, pending_parstart
        if para:
            text = inline(" ".join(para))
            if pending_parstart:
                m = re.match(r"(\w)(\S*)\s", text)
                text = r"\IEEEPARstart{" + m[1] + "}{" + m[2] + "} " + text[m.end():]
                pending_parstart = False
            target.append(text)
            para = []

    while i < len(lines):
        line = lines[i]
        s = line.strip()
        if not s:
            flush()
            i += 1
            continue
        if line.startswith("# ") and title is None:
            title = s[2:]
        elif m := re.match(r"\*\*(.+?)\*\*\s+<(.+?)>\s+\((.+?)\)$", s):
            author, email, affil = m.groups()
        elif s.startswith("**Abstract**:"):
            abstract = s.split(":", 1)[1].strip()
        elif s.startswith("**Index Terms**:"):
            keywords = s.split(":", 1)[1].strip().rstrip(".")
        elif s.startswith("**License**:"):
            license_ = s.split(":", 1)[1].strip()
        elif s.startswith("**DOI**:"):
            doi = s.split(":", 1)[1].strip()
        elif s == "---":
            pass
        elif s.startswith("## "):
            flush()
            head = s[3:]
            if head == "References":
                target = body
                section_kind = "refs"
            elif head.startswith("Appendix"):
                target = appendix
                appendix.append(r"\section{" + esc(re.sub(r"^Appendix [A-Z]\.\s*", "", head)) + "}")
                section_kind = "appendix"
            elif head == "Acknowledgment":
                target = acknowledgment
                acknowledgment.append(r"\section*{Acknowledgment}")
                section_kind = "ack"
            elif m := re.match(r"[IVX]+\.\s+(.*)", head):
                target = body
                body.append(r"\section{" + esc(m[1]) + "}")
                if first_section:
                    pending_parstart = True
                    first_section = False
                section_kind = "numbered"
            else:
                target = body
                body.append(r"\section*{" + esc(head) + "}")
                section_kind = "unnumbered"
        elif s.startswith("### "):
            flush()
            head = s[4:]
            if m := re.match(r"[A-Z]\.\s+(.*)", head):
                target.append(r"\subsection{" + esc(m[1]) + "}")
            else:
                target.append(r"\subsection*{" + esc(head) + "}")
        elif s == "{REFERENCES}":
            pass
        elif s.startswith("```"):
            flush()
            j = i + 1
            block = []
            while not lines[j].startswith("```"):
                block.append(lines[j])
                j += 1
            target.append(algorithm_tex(block))
            i = j
        elif m := re.match(r"^\$\$(.+)\$\$$", s):
            flush()
            eq = m[1].strip()
            mt = re.search(r"\s*\\qquad\s*\((\d+)\)\s*$", eq)
            assert mt, f"display equation without a number: {s[:60]}"
            target.append(equation(eq[:mt.start()].strip(), mt[1]))
        elif m := re.match(r"^!\[[^\]]*\]\(([^)]+)\)$", s):
            flush()
            j = i + 1
            while not lines[j].strip():
                j += 1
            caption = lines[j].strip()
            assert caption.startswith("**Fig."), f"figure without a caption: {s}"
            target.append(figure_tex(m[1], caption, inline))
            i = j
        elif m := re.match(r"^\*\*TABLE \{T:(\w+)\}\.\*\*\s*(.*)$", s):
            flush()
            key, caption = m[1], m[2]
            j = i + 1
            while not lines[j].strip():
                j += 1
            rows = []
            while j < len(lines) and lines[j].strip().startswith("|"):
                row = split_row(lines[j])
                if not all(re.fullmatch(r":?-+:?", c) for c in row):
                    rows.append(row)
                j += 1
            if key in TABLES_IN_PLACE:
                held.append((target, table_tex(key, inline(caption), rows, inline)))
            else:
                target.append(table_tex(key, inline(caption), rows, inline))
            i = j - 1
        elif re.match(r"^[-*] ", s) or re.match(r"^\d+\. ", s):
            flush()
            numbered = bool(re.match(r"^\d+\. ", s))
            items = []
            while i < len(lines) and (re.match(r"^\s*[-*] ", lines[i]) if not numbered else re.match(r"^\s*\d+\. ", lines[i])):
                items.append(re.sub(r"^\s*(?:[-*]|\d+\.)\s+", "", lines[i]).strip())
                i += 1
            env = "enumerate" if numbered else "itemize"
            target.append("\\begin{" + env + "}\n" + "\n".join(r"\item " + inline(it) for it in items) + "\n\\end{" + env + "}")
            continue
        else:
            para.append(s)
            if line.endswith("  "):
                flush()
        i += 1
    flush()
    # a table set in place goes after the last paragraph of its part of the paper (the appendix), so that
    # the text above it fills both columns and the table closes the page
    for tgt, tex in held:
        tgt.append(tex)

    assert title and author and abstract and keywords and license_, "front matter incomplete"
    pre = PREAMBLE % {"pdftitle": esc(title), "pdfauthor": esc(author)}
    # the title's last three words kept on one line, so that none is left alone on the last
    words = esc(title).split(" ")
    title_tex = " ".join(words[:-3] + ["~".join(words[-3:])])
    doc = [pre, r"\begin{document}", r"\title{" + title_tex + "}",
           r"\author{" + esc(author).replace(" ", "~") + "%\n\\thanks{" + esc(author) + " is an " + esc(affil)
           # "(e-mail: ...)." kept whole on one line; where it has to go to the next line, the line before it
           # ends ragged instead of being stretched to the margin
           + r"\hfil\penalty50\hfilneg\ \mbox{(e-mail: \href{mailto:" + email + r"}{\nolinkurl{" + email + "}}).}}%\n\\thanks{"
           + inline(license_) + "}"
           # the paper's DOI, if it has one, on a line of its own under the author
           + ("\\\\[2pt]{\\footnotesize DOI: " + inline(doi) + "}" if doi else "") + "}",
           # the abstract and the index terms under the title, across both columns, centred on 75 % of the
           # text width, at the size the class gives them in a 9pt paper; each heading in bold italics and
           # followed by a colon, the text after it in the regular weight
           "\\IEEEaftertitletext{\\vspace{0.4\\baselineskip}\\centering\n\\begin{minipage}{0.75\\textwidth}"
           "\\footnotesize\n\\textbf{\\textit{\\abstractname:}}\\ " + inline(abstract)
           + "\\par\\vspace{0.6\\baselineskip}\n\\textbf{\\textit{\\IEEEkeywordsname:}}\\ " + inline(keywords)
           + "\n\\end{minipage}\\par\\vspace{1.4\\baselineskip}}",
           r"\maketitle", r"\IEEEpeerreviewmaketitle", ""]
    doc += ["\n\n".join(body)]
    if appendix:
        doc += [r"\appendices", "\n\n".join(appendix)]
    # the acknowledgment and the references begin a page of their own
    doc += [r"\clearpage", "\n\n".join(acknowledgment), bibliography(order, links), r"\end{document}", ""]
    tex = "\n".join(doc)
    # the repository's address on a line of its own after "Code and data:", never broken across lines
    tex, n = re.subn(r"(\\textbf\{Code and data\}):\s*(\\url\{[^}]*\})\.\s*",
                     lambda m: m[1] + ":\\\\\n\\mbox{" + m[2] + "}.\\\\\n", tex, count=1)
    assert n == 1, "the Code and data paragraph no longer starts with the repository's address"
    return tex, title, abstract, order


def run_pdflatex(passes):
    log = ""
    for _ in range(passes):
        r = subprocess.run(["pdflatex", "-interaction=nonstopmode", "-halt-on-error", "paper.tex"], cwd=BUILD,
                           capture_output=True, text=True, encoding="utf-8", errors="replace")
        log = (BUILD / "paper.log").read_text(encoding="utf-8", errors="replace")
        if r.returncode:
            print(log[-3000:])
            sys.exit("pdflatex failed")
    return log


def balance_last_page():
    """The reference where the last page's second column should begin, by lines of text; None if the
    last page is not references alone. IEEEtran then breaks the column there (\\IEEEtriggeratref)."""
    pdf = BUILD / "paper.pdf"
    pages = int(re.search(r"Pages:\s+(\d+)", subprocess.run(["pdfinfo", str(pdf)], capture_output=True,
                                                                text=True).stdout)[1])
    text = subprocess.run(["pdftotext", "-f", str(pages), "-l", str(pages), str(pdf), "-"], capture_output=True,
                          text=True, encoding="utf-8", errors="replace").stdout
    lines = [l for l in text.splitlines() if l.strip() and not re.fullmatch(r"\s*\d+\s*", l)]
    if not lines or not re.match(r"\[\d+\]", lines[0]):
        return None
    starts = [(i, int(m[1])) for i, l in enumerate(lines) if (m := re.match(r"\[(\d+)\]", l))]
    if len(starts) < 2:
        return None
    half = len(lines) / 2
    for i, n in starts[1:]:
        if i >= half:
            return n
    return starts[-1][1]


def compile_pdf():
    if BUILD.exists():
        shutil.rmtree(BUILD, ignore_errors=True)
    shutil.copytree(OUT, BUILD, dirs_exist_ok=True)
    log = run_pdflatex(3)
    # columns of the last page balanced: a column break before the reference that starts its second half
    if (n := balance_last_page()) is not None:
        for d in (OUT, BUILD):
            p = d / "paper.tex"
            p.write_text(p.read_text(encoding="utf-8").replace(
                "\\begin{thebibliography}", f"\\IEEEtriggeratref{{{n}}}\n\\begin{{thebibliography}}", 1),
                encoding="utf-8", newline="\n")
        log = run_pdflatex(2)
        print(f"last page balanced: second column from reference [{n}]")
    for pat in (r"Overfull \\hbox \(([\d.]+)pt too wide\)[^\n]*lines? (\d+)", r"LaTeX Warning: [^\n]*",
                r"Package \w+ Warning: [^\n]*"):
        for m in re.finditer(pat, log):
            if m.lastindex == 2:
                if float(m[1]) > 1.0:
                    print(f"overfull {m[1]}pt at paper.tex:{m[2]}")
            else:
                print(m[0])
    pages = re.search(r"Output written on paper\.pdf \((\d+) pages?", log)
    print(f"{pages[1] if pages else '?'} pages")
    shutil.copy(BUILD / "paper.pdf", ROOT / "research" / "out" / "paper.pdf")
    tar = ROOT / "research" / "out" / "ghl-arxiv.tar.gz"
    with tarfile.open(tar, "w:gz") as t:
        for p in sorted(OUT.rglob("*")):
            if p.is_file():
                t.add(p, arcname=p.relative_to(OUT).as_posix())
    print(f"arXiv source: {tar} ({tar.stat().st_size / 1e6:.1f} MB)")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--ref", default=None, help="commit, tag or branch the repository's links point to")
    ap.add_argument("--no-figures", action="store_true")
    ap.add_argument("--compile", action="store_true")
    a = ap.parse_args()
    ref = a.ref or git("rev-parse", "HEAD")
    tex, title, abstract, order = convert(ref)
    OUT.mkdir(exist_ok=True)
    (OUT / "paper.tex").write_text(tex, encoding="utf-8", newline="\n")
    print(f"paper.tex: {len(tex) / 1000:.0f} kB, {len(order)} references, links at {ref}")
    if not a.no_figures:
        subprocess.run([sys.executable, str(HERE / "fig_pdf.py"), str(OUT / "figures")], check=True)
    # what the arXiv form asks for, in the plain text it accepts
    meta = ROOT / "research" / "out" / "arxiv-metadata.txt"
    meta.parent.mkdir(parents=True, exist_ok=True)
    assert all(ord(c) < 128 for c in title + abstract), "title and abstract must be ASCII for arXiv's form"
    assert len(abstract) <= 1920, f"abstract has {len(abstract)} characters; arXiv takes 1,920"
    meta.write_text(f"Title: {title}\n\nAbstract ({len(abstract)} characters):\n{abstract}\n", encoding="utf-8")
    if a.compile:
        compile_pdf()


if __name__ == "__main__":
    main()
