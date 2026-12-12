r"""Build the "How in the hell?" section of ruletable2netlist/README.md from source.md.

    python ruletable2netlist/tools/readme_math/build.py [--width EM]

source.md holds the section as plain ```math blocks with markdown between them; this script turns
them into one GitHub math block per section, with no markdown between, syntax-highlighted
(highlight.py), and replaces the section in README.md in place.

GitHub runs MathJax 4 and lets the browser draw the MathML natively, which shapes what is written:
  - a '<' followed by a letter is read as an HTML tag, so source.md writes \lt;
  - a line ending in a bare \\ gets a backslash appended, read as a leading space in the next row,
    so rows end in \cr;
  - rowspacing is ignored (\\[6pt] adds nothing), so gaps are zero-width struts \rule{0pt}{h};
  - mathvariant is ignored (\textbf, \texttt, \mathcal draw plain), so section names are in
    Unicode mathematical bold and \mathcal U is the script letter itself;
  - MathJax refuses a block over 5 KB (maxBuffer), so each section is a block of its own, and
    Optimisation two; every block carries a zero-height row of the same width, so that, centred
    by GitHub, they share one left edge;
  - any length over 2 em is cut to 2 em (\rule{50em}{0pt} draws 2 em wide), so that row is made
    of \qquad (a fixed 2 em space, not a length), and no strut is taller than 2 em.

To check a change before pushing: run each block's text through a div's innerHTML (GitHub's
step that eats '<' + letter), then MathJax 4's tex2mmlPromise, insert the MathML in a 1012 px
column (GitHub's README width at a 1920 px window), copy each mtable's columnalign into its
cells' text-align and cut every mspace width or height over 2 em to 2 em, as GitHub does.
"""
import argparse
import re
from pathlib import Path

from highlight import NOTE, highlight

HERE = Path(__file__).resolve().parent
README = HERE.parent.parent / 'README.md'
SOURCE = HERE / 'source.md'
SECTION_START, SECTION_END = '## How in the hell?\n', '## Limitations\n'

ROW = r'\rule{0pt}{1.3em}'  # a row after a small gap (was \\[4pt] / \\[6pt])
SECTION_STRUT = '2em'       # gap above a section name, within a block (GitHub's most)
FIRST_STRUT = '1.65em'      # the same gap above a block's first name (the width row adds ~7 px)


def rows(block):
    out, strut = [], ''
    for line in block.split('\n'):
        line = strut + line
        strut = ''
        if line.endswith('\\\\'):
            line = line[:-2] + r'\cr'
        elif re.search(r'\\\\\[\d+pt\]$', line):
            line = re.sub(r'\\\\\[\d+pt\]$', r'\\cr', line)
            strut = ROW
        out.append(line)
    assert not strut
    return '\n'.join(out)


def paint(colour, tex):
    return r'{\color{' + colour + '}' + tex + '}'


def swap(block, old, new, count=1):
    assert block.count(old) == count, (old, block.count(old))
    return block.replace(old, new)


def note(block, space, remark):
    # a remark after its spacing, painted by hand (highlighting leaves painted groups alone);
    # the spacing stays outside the colour
    return swap(block, space + remark, space + paint(NOTE, remark))


def indent_array(block):
    # an empty first column, as aligned's rows that start with &: every block starts at one indent
    lines = block.split('\n')
    assert lines[0] == r'\begin{array}{ll}' and lines[-1] == r'\end{array}', block
    return '\n'.join([r'\begin{array}{rll}'] + ['&' + l for l in lines[1:-1]] + [lines[-1]])


def bold(s):
    # mathematical bold letters and digits: GitHub ignores \textbf
    def ch(c):
        if 'A' <= c <= 'Z':
            return chr(0x1D400 + ord(c) - ord('A'))
        if 'a' <= c <= 'z':
            return chr(0x1D41A + ord(c) - ord('a'))
        if '0' <= c <= '9':
            return chr(0x1D7CE + ord(c) - ord('0'))
        return c
    return ''.join(map(ch, s))


def section(name, strut=SECTION_STRUT):
    return (r'\rule{0pt}{' + strut + '}' if strut else '') + r'{\Large\text{' + bold(name) + '}}'


def subsection(name, strut=SECTION_STRUT):
    return r'\rule{0pt}{' + strut + r'}\text{' + bold(name) + '}'


def build(source, width):
    blocks = re.findall(r'```math\n(.*?)\n```', source, re.S)
    assert len(blocks) == 10, len(blocks)
    blocks = [re.sub(r'\\mathcal\s*\{?U\}?', '\U0001D4B0', b) for b in blocks]

    (notation, transitions, symmetry, simplification, network,
     styles, fold, check, optimisation, gates) = blocks

    notation = note(notation, r'\ \ ', r'(x_0\text{: centre})')

    symmetry = note(symmetry, r'\qquad', r'\text{(enumerated)}')

    network = note(network, r'\qquad', r'\text{bit free}')
    network = note(network, r'\qquad', r'\text{halves complementary}')
    network = note(network, r'\qquad', r'(\text{ISOP of Minato and Morreale; more than 2 cubes: }P_{0,S_0})')
    network = note(network, r'\qquad', r'(\text{of bit }b\text{ in }L_b)')
    network = note(network, r'\qquad', r'(\max\varnothing=-1)')

    styles = note(styles, r'\qquad', r'\text{("from the west, or from the south, ...": once)}')

    fold = note(fold, r'\qquad', r'(\text{free on }R)')
    fold = note(fold, r'\qquad', r'\text{("the cell I point at")}')
    fold = note(fold, r'\qquad', r'(\text{no }u\text{: no }\lnot o\text{ factor})')
    fold = note(fold, r'\ ', r'(\text{a }P\text{ over }O)')

    check = note(check, r'\ \ ', r'\text{(step 6)}')
    check = note(check, '& ', r'(\text{no }\Pi\text{ and a difference: }x_{\mathrm{bad}}\to W'
                              r'\text{, rebuild, optimise again, at most twice})')

    optimisation = swap(optimisation, r'p=\mathrm{restructure}/100\ (0.6)',
                        r'p=\texttt{--restructure}/100\ ' + paint(NOTE, '(0.6)'))
    optimisation = note(optimisation, r'\ \ ', r'(\Pi\le\tfrac14\text{ of the time})')
    optimisation = note(optimisation, r'that held }', r'(\Pi\text{: last proven})')

    # highlighting about doubles the TeX: Optimisation goes in two blocks, cut before `sweep`
    lines = optimisation.split('\n')
    cut = next(i for i, l in enumerate(lines) if l.startswith(r'\mathrm{sweep}&'))
    assert lines[cut - 1].endswith(r'\\[6pt]')
    optimisation_a = '\n'.join(lines[:cut - 1] + [lines[cut - 1][:-len(r'\\[6pt]')], r'\end{aligned}'])
    optimisation_b = '\n'.join([r'\begin{aligned}'] + lines[cut:])

    blocks = [highlight(b) for b in (notation, transitions, symmetry, simplification, network,
                                     styles, fold, check, optimisation_a, optimisation_b, gates)]
    (notation, transitions, symmetry, simplification, network,
     styles, fold, check, optimisation_a, optimisation_b, gates) = map(rows, blocks)

    styles, check = indent_array(styles), indent_array(check)
    transitions = '\\begin{aligned}\n&' + transitions + '\n\\end{aligned}'

    # a zero-height row: every block is exactly as wide; \qquad, as GitHub cuts lengths to 2 em
    assert width % 2 == 0, width
    width_row = r'\qquad' * (width // 2)

    def first(heading):
        return width_row + r'\cr' + '\n' + heading

    F = FIRST_STRUT
    docs = [
        [first(section('Notation', '')), notation,
         section('1. Transitions'), transitions],
        [first(section('2. Symmetry', F)),
         highlight(r'\text{if }N\le2^{25}\text{ and }n\le64;\ \ \texttt{--symmetry}\text{ prints it, }'
                   r'\texttt{--no-symmetry}\text{ skips it}'),
         symmetry],
        [first(section('3. Simplification', F)),
         highlight(r'\text{each list }\ell\text{ with its target }g\text{ and centres }D;\ \ '
                   r'\texttt{--no-simplify},\ \texttt{--no-unify}'),
         simplification],
        [first(section('4. Network', F)),
         highlight(r'\text{XAG: two-input AND and XOR nodes, complemented edges, structural hashing, '
                   r'constant folding}'),
         network],
        [first(subsection('Styles', F)), highlight(r'\texttt{--style}\text{ picks one}'), styles],
        [first(subsection('Style fold', F)), fold],
        [first(section('5. Check', F)), highlight(r'\texttt{--bdd-nodes}\text{ sets the store}'), check],
        [first(section('6. Optimisation', F)),
         highlight(r'\text{only where step 5 covers }Q^k;\ \ \texttt{--seconds},\ \texttt{--restructure},\ '
                   r'\texttt{--from}'),
         optimisation_a],
        [width_row, optimisation_b],
        [first(section('7. Gates', F)), gates],
    ]
    out = ''
    for parts in docs:
        body = '\\begin{array}{l}\n' + '\\cr\n'.join(parts) + '\n\\end{array}'
        units = len(body.encode('utf-16-le')) // 2  # MathJax counts UTF-16 units against maxBuffer (5120)
        assert units <= 4600, units
        for line in body.split('\n'):
            assert not line.endswith('\\\\'), line
        assert '<' not in body and '\\\\[' not in body
        out += '```math\n' + body + '\n```\n\n'
        print(units, 'UTF-16 units')
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('--width', type=int, default=52, help='common block width in em, even (default 52: the widest '
                    'row is 51.2 em on a 100%% screen, where text is widest)')
    args = ap.parse_args()
    section_tex = build(SOURCE.read_text(encoding='utf-8'), args.width)
    cur = README.read_text(encoding='utf-8')
    s, e = cur.index(SECTION_START), cur.index(SECTION_END)
    README.write_text(cur[:s] + SECTION_START + '\n' + section_tex + cur[e:], encoding='utf-8', newline='')
    print('wrote', README)


if __name__ == '__main__':
    main()
