r"""Syntax highlighting for the TeX of a GitHub ```math block (used by build.py).

Numbers, named functions, operators and relations, Greek letters and constants, and flags and
style names each get a colour; variables, brackets and prose keep the theme's text colour.
Indices (subscripts), \text{..}, environment arguments and groups already painted are left as
they are.

Colours sit at relative luminance ~0.19: ~4.3:1 on GitHub's light (#ffffff) and dark (#0d1117)
backgrounds alike, ~3.4:1 on dark dimmed (#22272e).

Every coloured piece keeps its TeX spacing (checked in MathJax 4 against native MathML):
  {\color{c}=}, {\color{c}+}, {\color{c}\mathrm{f}}, {\color{c}25}, {\color{c}-1}   (as uncoloured)
  \mathop{\color{c}\sum}                                                            (keeps its limits)
"""
import re

NUM = '#bc600f'    # numbers
FUNC = '#9358e7'   # named functions and procedures: \mathrm{..}, \max, \min, \log
OP = '#1f74ed'     # operators and relations
CONST = '#dd3c49'  # Greek letters and constants
CODE = '#238b45'   # flags and style names (\texttt, \mathtt)
NOTE = '#717985'   # remarks (painted by hand before highlighting)

REL = {r'\le', r'\ge', r'\lt', r'\gt', r'\ne', r'\in', r'\notin', r'\subseteq', r'\subset',
       r'\supsetneq', r'\supseteq', r'\equiv', r'\sim', r'\to', r'\mapsto', r'\Rightarrow',
       r'\iff', r'\mid'}
BIN = {r'\cup', r'\cap', r'\setminus', r'\oplus', r'\cdot', r'\times', r'\lor', r'\land', r'\circ'}
ORD_OP = {r'\lnot', r'\neg', r'\forall', r'\exists', r'\#'}
BIG = {r'\sum', r'\prod', r'\bigcup', r'\bigcap'}
NAMED = {r'\max', r'\min', r'\log'}
GREEK = {'\\' + g for g in (
    'alpha beta gamma delta epsilon varepsilon zeta eta theta iota kappa lambda mu nu xi pi rho '
    'sigma tau upsilon phi varphi chi psi omega Gamma Delta Theta Lambda Xi Pi Sigma Phi Psi Omega '
    'varnothing infty').split()}
CONST_CHARS = {'\U0001D4B0'}  # script U
CHAR_OP = set('=>+?')
VERBATIM = {r'\text': 1, r'\textbf': 1, r'\textit': 1, r'\mathit': 1, r'\color': 1, r'\end': 1,
            r'\rule': 2, r'\hphantom': 1, r'\phantom': 1}
CODE_MACROS = {r'\texttt', r'\mathtt'}
FUNC_MACROS = {r'\mathrm', r'\operatorname'}

TOKEN = re.compile(r'\\[A-Za-z]+|\\.|\\\n|[{}]|\s+|.', re.S)


def paint(colour, tex):
    return r'{\color{' + colour + '}' + tex + '}'


def parse(src):
    stack = [[]]
    for tok in TOKEN.findall(src):
        if tok == '{':
            stack.append([])
        elif tok == '}':
            group = stack.pop()
            stack[-1].append(group)
        else:
            stack[-1].append(tok)
    assert len(stack) == 1, 'unbalanced braces'
    return stack[0]


def raw(item):
    return '{' + ''.join(map(raw, item)) + '}' if isinstance(item, list) else item


def is_space(item):
    return isinstance(item, str) and item.isspace()


class Highlighter:
    def __init__(self, items):
        self.items, self.i, self.out = items, 0, []
        self.prev_operand = False  # does the last thing emitted end an operand (for unary minus)?

    def peek(self, k=0):
        j = self.i + k
        return self.items[j] if j < len(self.items) else None

    def take(self):
        item = self.items[self.i]
        self.i += 1
        return item

    def take_arg(self):
        # the next argument, raw, with the spaces TeX skips before it
        text = ''
        while is_space(self.peek()):
            text += self.take()
        item = self.take()
        text += raw(item)
        if isinstance(item, str) and item.startswith('\\') and item[1:].isalpha():
            for _ in range(VERBATIM.get(item, 0) + (1 if item in CODE_MACROS | FUNC_MACROS else 0)):
                text += self.take_arg()
        return text

    def emit(self, text, operand):
        self.out.append(text)
        self.prev_operand = operand

    def run(self):
        while self.peek() is not None:
            self.step()
        return ''.join(self.out)

    def step(self):
        item = self.take()
        if isinstance(item, list):
            if item and item[0] == r'\color':
                self.emit(raw(item), True)  # painted by hand
            else:
                self.emit('{' + Highlighter(item).run() + '}', True)
            return
        tok = item
        if tok.isspace():
            self.out.append(tok)
        elif tok == r'\\':
            text = tok
            if self.peek() == '[':
                while True:
                    t = self.take()
                    text += t
                    if t == ']':
                        break
            self.emit(text, False)
        elif tok == r'\begin':
            name = self.take_arg()
            text = tok + name
            if name.strip('{}') == 'array':
                text += self.take_arg()
            self.emit(text, False)
        elif tok in VERBATIM:
            text = tok + ''.join(self.take_arg() for _ in range(VERBATIM[tok]))
            self.emit(text, True)
        elif tok in CODE_MACROS:
            self.emit(paint(CODE, tok + self.take_arg()), True)
        elif tok in FUNC_MACROS:
            self.emit(paint(FUNC, tok + self.take_arg()), True)
        elif tok in NAMED:
            # \max and \min take limits in display style, \log does not
            limits = '' if tok in (r'\max', r'\min') else r'\nolimits'
            self.emit(r'\mathop{\color{' + FUNC + '}' + tok + '}' + limits, False)
        elif tok in BIG:
            self.emit(r'\mathop{\color{' + OP + '}' + tok + '}', False)
        elif tok in REL or tok in BIN:
            self.emit(paint(OP, tok), False)
        elif tok in ORD_OP:
            self.emit(paint(OP, tok), False)
        elif tok in GREEK or tok in CONST_CHARS:
            self.emit(paint(CONST, tok), True)
        elif tok == '_':
            self.emit(tok + self.take_arg(), True)  # indices stay plain
        elif tok == '^':
            nxt = self.take()
            while is_space(nxt):
                self.out.append(nxt)
                nxt = self.take()
            sup = Highlighter([nxt]).run()
            self.emit('^' + sup, True)
        elif tok.isdigit() or (tok == '-' and not self.prev_operand and str(self.peek()).isdigit()):
            text = tok
            while isinstance(self.peek(), str) and (self.peek().isdigit() or (
                    self.peek() == '.' and isinstance(self.peek(1), str) and self.peek(1).isdigit())):
                text += self.take()
            self.emit(paint(NUM, text), True)
        elif tok in CHAR_OP or tok == '-':
            self.emit(paint(OP, tok), False)
        elif tok in '([':
            self.emit(tok, False)
        elif tok in (r'\{', r'\lceil'):
            self.emit(tok, False)
        elif tok == '&' or tok == r'\cr':
            self.emit(tok, False)
        else:
            self.emit(tok, not tok.startswith('\\') or tok in (r'\}', r'\rceil', r'\dots', r'\cdots'))


def highlight(src):
    src = re.sub(r'\\tfrac(\d)(\d)', r'\\tfrac{\1}{\2}', src)
    return Highlighter(parse(src)).run()
