# ruletable2netlist

Compiles a Golly rule table (`@TABLE` in a `.rule` file, or a bare `.table`) to a netlist of NOT,
AND, OR and XOR gates that computes the next state of a cell from the bits of its neighbourhood:
the form a bit-sliced kernel evaluates, 32 or 64 cells per machine word. The netlist is checked
against the table on every neighbourhood of the rule and then made smaller without changing what
it computes. No manual step, and no dependency outside this workspace (`ca-rule`, which holds the
table parser and the netlist type).

```shell
ruletable2netlist Hutton32b.rule --seconds 300 --out circuits/
# rule Hutton32b | 32 states (5 bits), vonNeumann, symmetries none | 315 transitions, ... | checked on 33554432 neighbourhoods (all) | ...
```

writes `circuits/Hutton32b.netlist` (text), `.wgsl` (a function over `array<u32, bits>` per cell)
and `.rs` (the same on `u64`).  

As a library:
```rust
let table = ca_rule::Table::load(std::path::Path::new("Hutton32b.rule"))?;
let c = ruletable2netlist::compile(&table, &ruletable2netlist::Options { seconds: 30.0, ..Default::default() })?;
assert!(c.report.exhaustive);            // equal to the table on every neighbourhood
let wgsl = c.netlist.wgsl("step_planes", table.nbhd.table_order());
```

## What it supports

Every rule table Golly's RuleLoader reads: the von Neumann, Moore, hexagonal and one-dimensional
neighbourhoods; up to 256 states; variables, bound variables (a variable that occurs more than once
in a transition) and variables as the new state; the symmetries `none`, `rotate2/3/4/6/8` with and
without `reflect`, `reflect_horizontal`, `reflect` and `permute`; the comma-less form. Rule trees
(`@TREE`) are not read.

## How in the hell?

```math
\begin{array}{l}
\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\cr
{\Large\text{𝐍𝐨𝐭𝐚𝐭𝐢𝐨𝐧}}\cr
\begin{aligned}
&Q{\color{#1f74ed}=}\{{\color{#bc600f}0},\dots,n{\color{#1f74ed}-}{\color{#bc600f}1}\},\quad B{\color{#1f74ed}=}\lceil\mathop{\color{#9358e7}\log}\nolimits_2 n\rceil,\quad x{\color{#1f74ed}=}(x_0,\dots,x_{k-1}){\color{#1f74ed}\in} Q^k\ \ {\color{#717985}(x_0\text{: centre})},\quad N{\color{#1f74ed}=}n^k\cr
&x_{c,\beta}\text{: bit }{\color{#dd3c49}\beta}\text{ of }x_c;\ \text{codes }n,\dots,{\color{#bc600f}2}^B{\color{#1f74ed}-}{\color{#bc600f}1}\text{ are don't-cares}\cr
&T{\color{#1f74ed}=}(S_0,\dots,S_{k-1},E,r),\quad S_c{\color{#1f74ed}\subseteq} Q,\quad E\text{: groups of cells bound to one variable},\quad r{\color{#1f74ed}\in} Q{\color{#1f74ed}\cup}\{x_j\}\cr
&{\color{#9358e7}\mathrm{match}}_T(x){\color{#1f74ed}=}\mathop{\color{#1f74ed}\prod}_c[x_c{\color{#1f74ed}\in} S_c]{\color{#1f74ed}\cdot}\mathop{\color{#1f74ed}\prod}_{g\in E}[x\text{ constant on }g]\cr
&f(x){\color{#1f74ed}=}r_{T^*}(x),\ \ T^*{\color{#1f74ed}=}\text{first }T\text{ with }{\color{#9358e7}\mathrm{match}}_T(x);\ \ \text{none: }f(x){\color{#1f74ed}=}x_0;\qquad f_b{\color{#1f74ed}=}\text{bit }b\text{ of }f\cr
&({\color{#dd3c49}\tau} x)_c{\color{#1f74ed}=}{\color{#dd3c49}\tau}(x_c),\qquad({\color{#dd3c49}\pi} x)_{\pi(i)}{\color{#1f74ed}=}x_i\cr
&{\textstyle\mathop{\color{#1f74ed}\sum}},{\color{#1f74ed}+}{\color{#1f74ed}=}\text{OR}\qquad{\textstyle\mathop{\color{#1f74ed}\prod}},{\color{#1f74ed}\cdot}{\color{#1f74ed}=}\text{AND}\qquad{\color{#1f74ed}\oplus}{\color{#1f74ed}=}\text{XOR}\qquad{\color{#1f74ed}\lnot}{\color{#1f74ed}=}\text{NOT}\qquad a\,{\color{#1f74ed}?}\,b:c{\color{#1f74ed}=}\text{select}\qquad{\color{#9358e7}\mathrm{secs}}{\color{#1f74ed}=}\text{run time}
\end{aligned}\cr
\rule{0pt}{2em}{\Large\text{𝟏. 𝐓𝐫𝐚𝐧𝐬𝐢𝐭𝐢𝐨𝐧𝐬}}\cr
\begin{aligned}
&T_1,\dots,T_m{\color{#1f74ed}=}\text{table lines}{\color{#1f74ed}\times}\text{their symmetry images, in table order}
\end{aligned}
\end{array}
```

```math
\begin{array}{l}
\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\cr
\rule{0pt}{1.65em}{\Large\text{𝟐. 𝐒𝐲𝐦𝐦𝐞𝐭𝐫𝐲}}\cr
\text{if }N{\color{#1f74ed}\le}{\color{#bc600f}2}^{{\color{#bc600f}25}}\text{ and }n{\color{#1f74ed}\le}{\color{#bc600f}64};\ \ {\color{#238b45}\texttt{--symmetry}}\text{ prints it, }{\color{#238b45}\texttt{--no-symmetry}}\text{ skips it}\cr
\begin{aligned}
{\color{#dd3c49}\pi}&:\ \text{shift of the }k{\color{#1f74ed}-}{\color{#bc600f}1}\text{ neighbours by }\pm\tfrac{k{\color{#1f74ed}-}{\color{#bc600f}1}}{p},\ \ p{\color{#1f74ed}\mid} k{\color{#1f74ed}-}{\color{#bc600f}1},\ \ {\color{#dd3c49}\pi}({\color{#bc600f}0}){\color{#1f74ed}=}{\color{#bc600f}0}\cr
{\color{#dd3c49}\tau}&{\color{#1f74ed}\in}{\color{#9358e7}\mathrm{Sym}}(Q),\ {\color{#dd3c49}\tau}({\color{#bc600f}0}){\color{#1f74ed}=}{\color{#bc600f}0}:\ \text{greedy pairing, then swaps, maximising }{\color{#1f74ed}\#}\{x:{\color{#1f74ed}\le}{\color{#bc600f}1}\text{ neighbour}{\color{#1f74ed}\ne}{\color{#bc600f}0},\ f({\color{#dd3c49}\pi}{\color{#dd3c49}\tau} x){\color{#1f74ed}=}{\color{#dd3c49}\tau} f(x)\}\cr
C&{\color{#1f74ed}=}\{c:{\color{#1f74ed}\forall} x,\ x_0{\color{#1f74ed}=}c{\color{#1f74ed}\Rightarrow} f({\color{#dd3c49}\pi}{\color{#dd3c49}\tau} x){\color{#1f74ed}=}{\color{#dd3c49}\tau} f(x)\}\qquad{\color{#717985}\text{(enumerated)}}\cr
O&{\color{#1f74ed}=}\mathop{\color{#1f74ed}\bigcup}\{{\color{#dd3c49}\tau}\text{-orbits}{\color{#1f74ed}\subseteq} C\text{ of length }p\},\quad O_t{\color{#1f74ed}=}{\color{#dd3c49}\tau}^tO_0,\quad{\color{#9358e7}\mathrm{ori}}(c){\color{#1f74ed}=}t{\color{#1f74ed}\iff} c{\color{#1f74ed}\in} O_t,\quad R{\color{#1f74ed}=}Q{\color{#1f74ed}\setminus} O\cr
&\text{first }p{\color{#1f74ed}\in}({\color{#bc600f}4},{\color{#bc600f}6},{\color{#bc600f}2})\text{ and sign with }O{\color{#1f74ed}\ne}{\color{#dd3c49}\varnothing};\ \text{of its }{\color{#dd3c49}\tau}\text{, the greatest }(|O|,|C|)\cr
\rule{0pt}{1.3em}\text{lists}&:\ \ L\ \text{for}\ f,\qquad L_b\ \text{for}\ f_b\ \ (b{\color{#1f74ed}\lt} B)\cr
\text{with }{\color{#dd3c49}\tau}&:\ \ L_O\ \text{for}\ f\ \text{on}\ x_0{\color{#1f74ed}\in} O_0,\qquad L_{R,b}\ \text{for}\ f_b\ \text{on}\ x_0{\color{#1f74ed}\in} R,\qquad L_R\ \text{for}\ f\ \text{on}\ x_0{\color{#1f74ed}\in} R
\end{aligned}
\end{array}
```

```math
\begin{array}{l}
\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\cr
\rule{0pt}{1.65em}{\Large\text{𝟑. 𝐒𝐢𝐦𝐩𝐥𝐢𝐟𝐢𝐜𝐚𝐭𝐢𝐨𝐧}}\cr
\text{each list }\ell\text{ with its target }g\text{ and centres }D;\ \ {\color{#238b45}\texttt{--no-simplify}},\ {\color{#238b45}\texttt{--no-unify}}\cr
\begin{aligned}
&{\color{#9358e7}\mathrm{first}}_{>i}(x){\color{#1f74ed}=}\mathop{\color{#9358e7}\min}\{j{\color{#1f74ed}>}i:{\color{#9358e7}\mathrm{match}}_j(x)\}\cr
&\text{remove }T_i\ \text{ if }\ {\color{#1f74ed}\forall} x,\ x_0{\color{#1f74ed}\in} D,\ {\color{#9358e7}\mathrm{first}}(x){\color{#1f74ed}=}i:\ \ g(r_i(x)){\color{#1f74ed}=}g\big(r_{\mathrm{first}_{>i}(x)}(x)\big)\cr
&\text{widen }S_{i,c}{\color{#1f74ed}\to} S'{\color{#1f74ed}\supsetneq} S_{i,c},\quad S'{\color{#1f74ed}\in}\{Q\}{\color{#1f74ed}\cup}\{S_{j,c}:T_j{\color{#1f74ed}\in}\ell\}{\color{#1f74ed}\cup}\{{\textstyle\mathop{\color{#1f74ed}\bigcup}_t}{\color{#dd3c49}\tau}^tS_{i,c}\ \text{ if }\ell{\color{#1f74ed}=}L_O\}\cr
&\qquad\text{if }{\color{#1f74ed}\forall} x\text{ newly matched}:\ {\color{#9358e7}\mathrm{first}}(x){\color{#1f74ed}\ne} i\ {\color{#1f74ed}\lor}\ g(r_i(x)){\color{#1f74ed}=}g(x)\cr
&\text{each step enumerates only the }x\text{ it touches;}\ \text{budget }{\color{#bc600f}0.2}\,{\color{#9358e7}\mathrm{secs}}{\color{#1f74ed}\in}[{\color{#bc600f}2},{\color{#bc600f}120}]\text{ s}\cr
\rule{0pt}{1.3em}&\text{unify: }V{\color{#1f74ed}=}\{(c,S)\}\text{ tested by the lists built together;}\ \text{with }{\color{#dd3c49}\tau}\text{: }(c,S){\color{#1f74ed}\equiv}({\color{#dd3c49}\pi}^tc,{\color{#dd3c49}\tau}^tS)\cr
&\qquad\text{drop }(c,S){\color{#1f74ed}\in} V\text{, rarest first, if every use takes some }(c,S'){\color{#1f74ed}\in} V\text{ or }Q\text{ with every }g\text{ unchanged}\cr
&\qquad\text{budget }{\color{#bc600f}0.2}\,{\color{#9358e7}\mathrm{secs}}{\color{#1f74ed}\in}[{\color{#bc600f}2},{\color{#bc600f}240}]\text{ s; then simplify again}
\end{aligned}
\end{array}
```

```math
\begin{array}{l}
\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\cr
\rule{0pt}{1.65em}{\Large\text{𝟒. 𝐍𝐞𝐭𝐰𝐨𝐫𝐤}}\cr
\text{XAG: two-input AND and XOR nodes, complemented edges, structural hashing, constant folding}\cr
\begin{aligned}
&P_{c,S}{\color{#1f74ed}=}[x_c{\color{#1f74ed}\in} S]:\ \text{Shannon expansion over the bit order with fewest gates for all }S;\cr
&\quad P(\mathit{on},\mathit{care})\text{ at bit }{\color{#dd3c49}\beta},\ \text{halves }\mathit{on}_h,\mathit{care}_h,\ \mathit{off}_h{\color{#1f74ed}=}\mathit{care}_h{\color{#1f74ed}\setminus}\mathit{on}_h:\cr
&\qquad\begin{array}{ll}
\mathit{care}_1{\color{#1f74ed}=}{\color{#dd3c49}\varnothing} & P(\mathit{on}_0)\cr
\mathit{care}_0{\color{#1f74ed}=}{\color{#dd3c49}\varnothing} & P(\mathit{on}_1)\cr
\mathit{on}_0{\color{#1f74ed}\cap}\mathit{off}_1{\color{#1f74ed}=}\mathit{on}_1{\color{#1f74ed}\cap}\mathit{off}_0{\color{#1f74ed}=}{\color{#dd3c49}\varnothing} & P(\mathit{on}_0{\color{#1f74ed}\cup}\mathit{on}_1)\qquad{\color{#717985}\text{bit free}}\cr
\mathit{on}_0{\color{#1f74ed}\cap}\mathit{on}_1{\color{#1f74ed}=}\mathit{off}_0{\color{#1f74ed}\cap}\mathit{off}_1{\color{#1f74ed}=}{\color{#dd3c49}\varnothing} & x_\beta{\color{#1f74ed}\oplus} P(\mathit{on}_0{\color{#1f74ed}\cup}\mathit{off}_1)\qquad{\color{#717985}\text{halves complementary}}\cr
\text{else} & x_\beta\,{\color{#1f74ed}?}\,P(\mathit{on}_1):P(\mathit{on}_0)
\end{array}\cr
&P_{c,S}{\color{#1f74ed}\equiv}{\color{#1f74ed}\lnot} P_{c,Q\setminus S},\qquad{\color{#9358e7}\mathrm{Eq}}_{i,j}{\color{#1f74ed}=}\mathop{\color{#1f74ed}\prod}_\beta{\color{#1f74ed}\lnot}(x_{i,\beta}{\color{#1f74ed}\oplus} x_{j,\beta})\cr
&{\color{#9358e7}\mathrm{cube}}_T{\color{#1f74ed}=}{\color{#9358e7}\mathrm{ISOP}}_{x_0}(S_0){\color{#1f74ed}\cdot}\mathop{\color{#1f74ed}\prod}_{c\ge1}P_{c,S_c}{\color{#1f74ed}\cdot}\mathop{\color{#1f74ed}\prod}{\color{#9358e7}\mathrm{Eq}}\qquad{\color{#717985}(\text{ISOP of Minato and Morreale; more than 2 cubes: }P_{0,S_0})}\cr
\rule{0pt}{1.3em}&e_T{\color{#1f74ed}\in}\{{\color{#9358e7}\mathrm{keep}},\ v,\ {\color{#9358e7}\mathrm{copy}}\ j\}\qquad{\color{#717985}(\text{of bit }b\text{ in }L_b)}\cr
&{\color{#9358e7}\mathrm{group}}(T_i){\color{#1f74ed}=}\text{first }G\text{ with }e_G{\color{#1f74ed}=}e_i,\cr
&\qquad G{\color{#1f74ed}\ge}{\color{#bc600f}1}{\color{#1f74ed}+}\mathop{\color{#9358e7}\max}\{{\color{#9358e7}\mathrm{group}}(T_j):j{\color{#1f74ed}\lt} i,\ e_j{\color{#1f74ed}\ne} e_i,\ T_i,T_j\text{ overlap and may differ}\}\qquad{\color{#717985}(\max\varnothing=-1)}\cr
&m_G{\color{#1f74ed}=}\mathop{\color{#1f74ed}\sum}_{T\in G}{\color{#9358e7}\mathrm{cube}}_T,\qquad{\color{#9358e7}\mathrm{chain}}(G_1,\dots,G_q;z){\color{#1f74ed}=}m_{G_1}\,{\color{#1f74ed}?}\,r_{G_1}:\big(m_{G_2}\,{\color{#1f74ed}?}\,r_{G_2}:\cdots z\big)
\end{aligned}
\end{array}
```

```math
\begin{array}{l}
\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\cr
\rule{0pt}{1.65em}\text{𝐒𝐭𝐲𝐥𝐞𝐬}\cr
{\color{#238b45}\texttt{--style}}\text{ picks one}\cr
\begin{array}{rll}
&{\color{#238b45}\mathtt{flat}} & {\color{#9358e7}\mathrm{fire}}_i{\color{#1f74ed}=}{\color{#9358e7}\mathrm{match}}_i{\color{#1f74ed}\cdot}{\color{#1f74ed}\lnot}\mathop{\color{#1f74ed}\sum}\{{\color{#9358e7}\mathrm{match}}_j:j{\color{#1f74ed}\lt} i,\text{ overlap, may differ}\}\cr
&& {\color{#9358e7}\mathrm{out}}_b{\color{#1f74ed}=}x_{0,b}{\color{#1f74ed}\oplus}\mathop{\color{#1f74ed}\sum}_i{\color{#9358e7}\mathrm{fire}}_i{\color{#1f74ed}\cdot}(r_{i,b}{\color{#1f74ed}\oplus} x_{0,b})\cr
&\rule{0pt}{1.3em}{\color{#238b45}\mathtt{chain}} & {\color{#9358e7}\mathrm{out}}{\color{#1f74ed}=}{\color{#9358e7}\mathrm{chain}}(\text{groups of }L;\ x_0)\cr
&\rule{0pt}{1.3em}{\color{#238b45}\mathtt{bits}} & {\color{#9358e7}\mathrm{out}}_b{\color{#1f74ed}=}{\color{#9358e7}\mathrm{chain}}(\text{groups of }L_b;\ x_{0,b})\cr
&\rule{0pt}{1.3em}{\color{#238b45}\mathtt{factor}} & {\color{#238b45}\mathtt{bits}}\text{, the }m_G\text{ factored together (fast extract), most gain first:}\cr
&& ab\text{ in}{\color{#1f74ed}\ge}{\color{#bc600f}2}\text{ cubes}\ {\color{#1f74ed}\to}\ v{\color{#1f74ed}=}ab\cr
&& bd_1{\color{#1f74ed}+}bd_2\ {\color{#1f74ed}\to}\ bv,\ \ v{\color{#1f74ed}=}d_1{\color{#1f74ed}+}d_2\qquad{\color{#717985}\text{("from the west, or from the south, ...": once)}}\cr
&& \text{node}{\color{#1f74ed}=}\textstyle\mathop{\color{#1f74ed}\sum}\text{cubes},\ \text{cube}{\color{#1f74ed}=}\mathop{\color{#1f74ed}\prod}\text{literals, shared pairs first}\cr
&\rule{0pt}{1.3em}{\color{#238b45}\mathtt{fold}} & {\color{#dd3c49}\tau}\text{ found; below}\cr
&\rule{0pt}{1.3em}{\color{#238b45}\mathtt{cover}} & {\color{#238b45}\mathtt{fold}}\text{ over lists made from }f\text{, not from the table's text (only when chosen):}\cr
&& \text{states of a cell in one class if no context tells them apart;}\ f\text{ over }(x_0,\text{classes})\cr
&& \text{cubes grown from uncovered points: whole cells (no gate), then more centres, then single classes}\cr
&& {\color{#dd3c49}\pi}\text{-images added; no overlap with other results, so no priority}
\end{array}
\end{array}
```

```math
\begin{array}{l}
\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\cr
\rule{0pt}{1.65em}\text{𝐒𝐭𝐲𝐥𝐞 𝐟𝐨𝐥𝐝}\cr
\begin{aligned}
&o_t{\color{#1f74ed}=}P_{0,O_t}\qquad{\color{#717985}(\text{free on }R)}\cr
&\text{select cell }i\text{ if}{\color{#1f74ed}\ge} h\ {\color{#dd3c49}\tau}\text{-invariant sets }({\color{#dd3c49}\tau} S{\color{#1f74ed}=}S)\text{ are tested at }i\text{ in }L_O,\ \ h{\color{#1f74ed}\in}\{{\color{#bc600f}3},{\color{#dd3c49}\infty}\}:\cr
&\qquad y_{i,\beta}{\color{#1f74ed}=}\mathop{\color{#1f74ed}\sum}_to_t\,x_{\pi^ti,\beta}\qquad{\color{#717985}\text{("the cell I point at")}}\cr
\rule{0pt}{1.3em}&T{\color{#1f74ed}\in} L_O:\quad D_T{\color{#1f74ed}=}{\textstyle\mathop{\color{#1f74ed}\bigcup}_t}\,{\color{#dd3c49}\tau}^t(S_0{\color{#1f74ed}\cap} O_0)\cr
&\qquad F_T{\color{#1f74ed}=}\mathop{\color{#1f74ed}\prod}_{i\text{ selected},\ \tau S_i=S_i}P_{y_i,S_i}\qquad M_T{\color{#1f74ed}=}\{(i,S_i):\text{the other }S_i{\color{#1f74ed}\ne} Q\}\cr
&\qquad m_T{\color{#1f74ed}=}{\color{#9358e7}\mathrm{ISOP}}(D_T){\color{#1f74ed}\cdot} F_T{\color{#1f74ed}\cdot}\mathop{\color{#1f74ed}\sum}_to_t\mathop{\color{#1f74ed}\prod}_{(i,S)\in M_T}P_{\pi^ti,\,\tau^tS}{\color{#1f74ed}\cdot}\mathop{\color{#1f74ed}\prod}{\color{#9358e7}\mathrm{Eq}}{\color{#1f74ed}\circ}{\color{#dd3c49}\pi}^t\cr
\rule{0pt}{1.3em}&\text{cycle }Z{\color{#1f74ed}=}\{{\color{#dd3c49}\pi}^tz\},\ \text{"any side (but the one at place }u\text{)"}:\cr
&\qquad A(z,K,u){\color{#1f74ed}=}\mathop{\color{#1f74ed}\sum}_tP_{\pi^tz,\,\tau^tK}{\color{#1f74ed}\cdot}{\color{#1f74ed}\lnot} o_{t'},\ \ {\color{#dd3c49}\pi}^{t'}u{\color{#1f74ed}=}{\color{#dd3c49}\pi}^tz\qquad{\color{#717985}(\text{no }u\text{: no }\lnot o\text{ factor})}\cr
&\qquad\mathop{\color{#1f74ed}\prod}_{z'\in Z\setminus\{u\}}{\color{#1f74ed}\lnot} P_{z',\,K\text{ as seen at }z'}\ {\color{#1f74ed}\to}\ {\color{#1f74ed}\lnot} A(z,K,u)\cr
&\qquad T_1,\dots,T_q\text{ equal but for }P_{z_j,K},\ \{z_j\}{\color{#1f74ed}=}Z{\color{#1f74ed}\setminus}\{u\}\ {\color{#1f74ed}\to}\ \text{one }T\text{ with }A(z,K,u)\cr
\rule{0pt}{1.3em}&\text{result first, groups }G_1,\dots,G_q\text{ of }L_O:\cr
&\qquad{\color{#9358e7}\mathrm{before}}_g{\color{#1f74ed}=}\mathop{\color{#1f74ed}\sum}_{g'\lt g}m_{g'},\qquad w_r{\color{#1f74ed}=}\mathop{\color{#1f74ed}\sum}_{g:\,e_g=r}m_g{\color{#1f74ed}\cdot}{\color{#1f74ed}\lnot}{\color{#9358e7}\mathrm{before}}_g\cr
&\qquad r_b:\ \ v{\color{#1f74ed}\mapsto}\big[{\color{#dd3c49}\tau}^{{\color{#9358e7}\mathrm{ori}}(x_0)}v\big]_b\ {\color{#717985}(\text{a }P\text{ over }O)},\quad{\color{#9358e7}\mathrm{copy}}\ j{\color{#1f74ed}\mapsto} y_{j,b},\quad{\color{#9358e7}\mathrm{keep}}{\color{#1f74ed}\mapsto} x_{0,b}\cr
&\qquad{\color{#9358e7}\mathrm{out}}_b{\color{#1f74ed}=}{\color{#1f74ed}\lnot}{\color{#9358e7}\mathrm{before}}_{q+1}{\color{#1f74ed}\cdot}{\color{#9358e7}\mathrm{chain}}(\text{groups of }L_{R,b};\ x_{0,b}){\color{#1f74ed}+}\mathop{\color{#1f74ed}\sum}_{v\in\{r_b\}}v{\color{#1f74ed}\cdot}\mathop{\color{#1f74ed}\sum}_{r:\,r_b=v}w_r\cr
\rule{0pt}{1.3em}&\text{offered, not outputs: }A(z,K)\text{ and }A(z,K,i)\ (i\text{ selected})\text{ for every tested }(z,K);\ \text{dropped if unused}
\end{aligned}
\end{array}
```

```math
\begin{array}{l}
\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\cr
\rule{0pt}{1.65em}{\Large\text{𝟓. 𝐂𝐡𝐞𝐜𝐤}}\cr
{\color{#238b45}\texttt{--bdd-nodes}}\text{ sets the store}\cr
\begin{array}{rll}
&N{\color{#1f74ed}\le}{\color{#bc600f}2}^{{\color{#bc600f}25}} & W{\color{#1f74ed}=}Q^k\text{, enumerated, }f\text{ cached}\cr
&\rule{0pt}{1.3em}N{\color{#1f74ed}>}{\color{#bc600f}2}^{{\color{#bc600f}25}} & W{\color{#1f74ed}=}{\color{#bc600f}2}^{{\color{#bc600f}22}}\text{ random }x\ {\color{#1f74ed}\cup}\ X\ \ {\color{#717985}\text{(step 6)}}\cr
&& {\color{#dd3c49}\Pi}{\color{#1f74ed}=}{\color{#9358e7}\mathrm{ROBDD}}(f_b)\ {\color{#1f74ed}\forall} b:\ \text{complemented edges, levels = input bits, centre on top or at the bottom,}\cr
&& \qquad\text{codes}{\color{#1f74ed}\ge} n\text{ free},\ {\color{#1f74ed}\le}{\color{#bc600f}2}^{{\color{#bc600f}24}}\text{ nodes}\cr
&& g{\color{#1f74ed}\equiv} f{\color{#1f74ed}\iff}{\color{#dd3c49}\Pi}(g_b){\color{#1f74ed}=}{\color{#dd3c49}\Pi}(f_b)\ {\color{#1f74ed}\forall} b;\ \ \text{else counterexamples}{\color{#1f74ed}\sim}{\color{#dd3c49}𝒰}\big({\color{#dd3c49}\Pi}(g_b{\color{#1f74ed}\oplus} f_b)\big)\cr
&\rule{0pt}{1.3em}N{\color{#1f74ed}>}{\color{#bc600f}2}^{{\color{#bc600f}30}},\ \text{no }{\color{#dd3c49}\Pi} & \text{not optimised; }g\text{ as built, tested on }W\cr
&\rule{0pt}{1.3em}\text{final} & g\text{ on }W;\ \ {\color{#dd3c49}\Pi}(g){\color{#1f74ed}=}{\color{#dd3c49}\Pi}(f);\ \ N{\color{#1f74ed}\le}{\color{#bc600f}2}^{{\color{#bc600f}30}}\text{: }g\text{ on }Q^k\text{ too}\cr
&& {\color{#717985}(\text{no }\Pi\text{ and a difference: }x_{\mathrm{bad}}\to W\text{, rebuild, optimise again, at most twice})}
\end{array}
\end{array}
```

```math
\begin{array}{l}
\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\cr
\rule{0pt}{1.65em}{\Large\text{𝟔. 𝐎𝐩𝐭𝐢𝐦𝐢𝐬𝐚𝐭𝐢𝐨𝐧}}\cr
\text{only where step 5 covers }Q^k;\ \ {\color{#238b45}\texttt{--seconds}},\ {\color{#238b45}\texttt{--restructure}},\ {\color{#238b45}\texttt{--from}}\cr
\begin{aligned}
&{\color{#9358e7}\mathrm{starts}}{\color{#1f74ed}=}\{{\color{#238b45}\mathtt{fold}}_{h=3},\ {\color{#238b45}\mathtt{fold}}_{h=\infty},\ {\color{#238b45}\mathtt{factor}},\ {\color{#238b45}\mathtt{chain}},\ {\color{#238b45}\mathtt{bits}},\ {\color{#238b45}\mathtt{flat}}\}\text{ by size};\ \ |g|{\color{#1f74ed}\le}{\color{#bc600f}2}\mathop{\color{#9358e7}\min};\ \ \text{first }{\color{#bc600f}3}\cr
&\text{each: }{\color{#9358e7}\mathrm{descend}}(g\text{ with offered},\ {\color{#bc600f}0.15}\,{\color{#9358e7}\mathrm{secs}}){\color{#1f74ed}\to}\text{drop offered}{\color{#1f74ed}\to}{\color{#9358e7}\mathrm{descend}}({\color{#1f74ed}\ge}{\color{#bc600f}0.05}\,{\color{#9358e7}\mathrm{secs}})\cr
&\text{best: }{\color{#9358e7}\mathrm{walk}}(g)\text{ until secs}\cr
\rule{0pt}{1.3em}&X{\color{#1f74ed}=}Q^k\text{ if }N{\color{#1f74ed}\le}{\color{#bc600f}2}^{{\color{#bc600f}12}};\ \text{else }{\color{#bc600f}4096}\text{ random }x\ {\color{#1f74ed}\cup}\ {\color{#1f74ed}\forall} T\text{: up to 6 }x\text{ with }{\color{#9358e7}\mathrm{match}}_T(x)\text{, each with a copy, one cell random}\cr
&v_u{\color{#1f74ed}\in}\{{\color{#bc600f}0},{\color{#bc600f}1}\}^X\text{ per node, bit-parallel};\qquad{\color{#9358e7}\mathrm{care}}_t{\color{#1f74ed}=}\{x{\color{#1f74ed}\in} X:\text{flipping }v_t(x)\text{ changes an output}\}\cr
&{\color{#dd3c49}\rho}{\color{#1f74ed}=}v_t\text{ on }{\color{#9358e7}\mathrm{care}}_t\text{, over nodes not depending on }t:\cr
&\qquad\begin{array}{ll}
{\color{#bc600f}0},\ {\color{#bc600f}1},\ u,\ {\color{#1f74ed}\lnot} u,\ ab,\ a{\color{#1f74ed}+}b,\ a{\color{#1f74ed}\oplus} b & \text{effort 1}\cr
abc,\ a(b{\color{#1f74ed}+}c),\ a(b{\color{#1f74ed}\oplus} c),\ a{\color{#1f74ed}\oplus} bc,\ a{\color{#1f74ed}\oplus} b{\color{#1f74ed}\oplus} c,\ s\,{\color{#1f74ed}?}\,a:b\quad & \text{effort 2, 3}
\end{array}
\qquad\text{effort}{\color{#1f74ed}=}\begin{cases}{\color{#bc600f}3} & |g|{\color{#1f74ed}\le}{\color{#bc600f}1500}\\ {\color{#bc600f}2} & |g|{\color{#1f74ed}\le}{\color{#bc600f}6000}\\ {\color{#bc600f}1} & \text{else}\end{cases}\cr
&\text{accept }t{\color{#1f74ed}\to}{\color{#dd3c49}\rho}:\ |g'|{\color{#1f74ed}\lt}|g|;\qquad\text{sideways: }|g'|{\color{#1f74ed}=}|g|,\ g'{\color{#1f74ed}\ne} g
\end{aligned}
\end{array}
```

```math
\begin{array}{l}
\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\cr
\begin{aligned}
{\color{#9358e7}\mathrm{sweep}}&:\ \text{every }t\text{ once, topological order, every other sweep reversed}\cr
&\qquad\text{batches of }{\color{#bc600f}1},{\color{#bc600f}2},{\color{#bc600f}4},\dots,{\color{#bc600f}64}:\ \text{check on }{\color{#bc600f}2}^{{\color{#bc600f}18}}{\color{#1f74ed}\subset} W\text{, then }W\text{, then }{\color{#dd3c49}\Pi}\ \ {\color{#717985}(\Pi\le\tfrac{1}{4}\text{ of the time})}\cr
&\qquad\text{fail: undo to the last that held }{\color{#717985}(\Pi\text{: last proven})};\ x_{\mathrm{bad}}{\color{#1f74ed}\to} X\ \ ({\color{#dd3c49}\Pi}\text{: up to }{\color{#bc600f}256}\ x_{\mathrm{bad}}{\color{#1f74ed}\sim}{\color{#dd3c49}𝒰}{\color{#1f74ed}\to} X,W)\cr
&\qquad\text{never ends unproven}\cr
{\color{#9358e7}\mathrm{descend}}&:\ \text{sweep until }|g|\text{ stops falling}\cr
{\color{#9358e7}\mathrm{walk}}&:\ \text{loop: descend};\ \ |g|{\color{#1f74ed}\lt}|{\color{#9358e7}\mathrm{best}}|{\color{#1f74ed}\Rightarrow}{\color{#9358e7}\mathrm{best}}{\color{#1f74ed}=}g;\ \ |g|{\color{#1f74ed}>}|{\color{#9358e7}\mathrm{best}}|{\color{#1f74ed}\Rightarrow} g{\color{#1f74ed}=}{\color{#9358e7}\mathrm{best}};\ \ {\color{#9358e7}\mathrm{stale}}{\color{#1f74ed}\ge}{\color{#bc600f}600}{\color{#1f74ed}\Rightarrow}\text{stop}\cr
&\qquad p{\color{#1f74ed}=}{\color{#238b45}\texttt{--restructure}}/{\color{#bc600f}100}\ {\color{#717985}(0.6)}:\ g{\color{#1f74ed}=}{\color{#9358e7}\mathrm{restructure}}(g);\qquad{\color{#bc600f}1}{\color{#1f74ed}-}p:\ \text{sideways sweep at }\tfrac{{\color{#bc600f}1}}{{\color{#bc600f}3}}\text{ of the nodes}\cr
&\qquad\text{nodes for}{\color{#1f74ed}\le}\tfrac{{\color{#bc600f}1}}{{\color{#bc600f}2}}\text{ of the time left; then, if }|{\color{#9358e7}\mathrm{best}}|{\color{#1f74ed}\le}{\color{#bc600f}3000}\text{, the same loop on}\cr
&\qquad\text{nodes + inverters (step 7)},\ {\color{#9358e7}\mathrm{stale}}{\color{#1f74ed}\ge}{\color{#bc600f}400}\cr
{\color{#9358e7}\mathrm{restructure}}&:\ \tfrac{{\color{#bc600f}1}}{{\color{#bc600f}3}}\text{ regroup: maximal AND and XOR trees (inner nodes read once) paired again,}\cr
&\qquad\text{most-shared pairs first, ties random};\ \ |g'|{\color{#1f74ed}\le}|g|\cr
&\ \ \tfrac{{\color{#bc600f}2}}{{\color{#bc600f}3}}\text{ recut: }k{\color{#1f74ed}\in}\{{\color{#bc600f}4},{\color{#bc600f}5},{\color{#bc600f}6}\},\ {\color{#1f74ed}\le}{\color{#bc600f}8}\text{ cuts a node, jitter }j{\color{#1f74ed}\in}\{\tfrac{{\color{#bc600f}1}}{{\color{#bc600f}4}},\tfrac{{\color{#bc600f}1}}{{\color{#bc600f}4}},{\color{#bc600f}0.6},{\color{#bc600f}1.5}\}\cr
&\qquad\text{outputs covered by cuts }C,\ |C|{\color{#1f74ed}\le} k,\text{ least logic, each cut's cost}{\color{#1f74ed}\times}{\color{#dd3c49}𝒰}[{\color{#bc600f}1},{\color{#bc600f}1}{\color{#1f74ed}+}j]\cr
&\qquad\text{each chosen node: truth table }F\text{ over }C\text{, built by the smallest first step over one }x{\color{#1f74ed}\in} C:\cr
&\qquad\quad xF_1,\ \ {\color{#1f74ed}\lnot} xF_0,\ \ {\color{#1f74ed}\lnot} x{\color{#1f74ed}+}F_1,\ \ x{\color{#1f74ed}+}F_0,\ \ x{\color{#1f74ed}\oplus} F_0,\ \ x\,{\color{#1f74ed}?}\,F_1:F_0,\ \ F_0{\color{#1f74ed}\oplus} x(F_0{\color{#1f74ed}\oplus} F_1),\ \ F_1{\color{#1f74ed}\oplus}{\color{#1f74ed}\lnot} x(F_0{\color{#1f74ed}\oplus} F_1)\cr
&\qquad\text{same function by construction (checked on }W)
\end{aligned}
\end{array}
```

```math
\begin{array}{l}
\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\qquad\cr
\rule{0pt}{1.65em}{\Large\text{𝟕. 𝐆𝐚𝐭𝐞𝐬}}\cr
\begin{aligned}
\text{AND node }u&:\ \ {\color{#9358e7}\mathrm{AND}}(a,b){\color{#1f74ed}\to} u\quad\text{or}\quad{\color{#9358e7}\mathrm{OR}}({\color{#1f74ed}\lnot} a,{\color{#1f74ed}\lnot} b){\color{#1f74ed}\to}{\color{#1f74ed}\lnot} u\cr
\text{XOR node }u&:\ \ a{\color{#1f74ed}\oplus} b{\color{#1f74ed}\to} u\quad\text{or}\quad{\color{#1f74ed}\lnot} a{\color{#1f74ed}\oplus} b{\color{#1f74ed}\to}{\color{#1f74ed}\lnot} u\quad\text{or}\quad a{\color{#1f74ed}\oplus}{\color{#1f74ed}\lnot} b{\color{#1f74ed}\to}{\color{#1f74ed}\lnot} u\cr
\text{NOT}&:\ \ \text{one per node read in the polarity it does not give, shared by its readers}\cr
\text{forms}&:\ \ \mathop{\color{#9358e7}\min}{\color{#1f74ed}\#}{\color{#9358e7}\mathrm{NOT}}\text{; descents over one node's form at a time, restarts with a few forms changed, fixed work}
\end{aligned}
\end{array}
```

## Limitations

A rule whose decision diagrams outgrow `--bdd-nodes` (2^24 by default; of the 45 rules tried, the
largest, WWEJ3 with 18 states on the Moore neighbourhood, needs 2^24) and that has more than 2^30
neighbourhoods cannot be checked on all of them. Its network is built as for any rule, follows the
table's transitions one to one and is tested on a sample, but the optimiser is not run on it: a
replacement that is right on every sampled neighbourhood can be wrong on others, and for one such
rule an optimised netlist passed the sample and then differed from the table on a random soup.
`report.optimised` and `report.exhaustive` say what was done. `Options { raw: true, .. }` skips the
optimiser for any rule.

The optimiser is a local search bounded by time: two runs give different netlists, a longer run
gives a smaller one, and so does a further run that starts from the result (`--from` with another
`--seed`). For Hutton32b one run of 40 minutes from the table gave 367 gates, and runs of ten
minutes from results of that kind gave the 353 gates of the circuit kept in
`research/bitslice/compiled/`; a circuit designed by hand around the meaning of the states and
then optimised with resubstitution and ABC has 367. The times are those of a loaded machine and
say nothing more than the order of magnitude.

## Gate order

`netlist-schedule [--registers N] [--effort N] [--seed N] [--out DIR] FILE...` puts the gates of
netlist files in an order that needs fewer moves between registers and memory when the netlist runs
as straight-line code (16 registers by default: AVX2), and proves each result the same function as
its file by decision diagrams (or, where those do not fit, finds it to be the same gates in another
order). The model: a gate's value is live from the gate that makes it to its last reader, the inputs
are read from memory, and a value that finds no free register is spilled by the rule that evicts
the value needed furthest ahead. The search starts from the order as given, a depth-first order, a
greedy one and bottom-up list schedules, and moves single gates and gates with their cones while
the model's spills and reloads go down (`ruletable2netlist::schedule`). A compiler may reorder the
code itself: LLVM's machine scheduler does so in large functions, which undoes the order there
unless it is switched off (`-C llvm-args=-enable-misched=false`).

## Checking a netlist

`--check FILE` compares a netlist written earlier (or elsewhere) with the table, without changing
it: every neighbourhood where they can be enumerated. `--lut FILE` compares with a table of next
states (one byte per neighbourhood, the centre the highest digit), and `--golly BGOLLY` runs a
random soup for 16 generations by the table, by the netlist and by Golly and compares the three.
