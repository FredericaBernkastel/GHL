# ruletable2netlist

Compiles a Golly rule table (`@TABLE` in a `.rule` file, or a bare `.table`) to a netlist of NOT,
AND, OR and XOR gates that computes the next state of a cell from the bits of its neighbourhood:
the form a bit-sliced kernel evaluates, 32 or 64 cells per machine word. The netlist is checked
against the table on every neighbourhood of the rule and then made smaller without changing what
it computes. No manual step, and no dependency outside this workspace (`ca-rule`, which holds the
table parser and the netlist type).

```text
ruletable2netlist Hutton32b.rule --seconds 300 --out circuits/
rule Hutton32b | 32 states (5 bits), vonNeumann, symmetries none | 315 transitions, ... | checked on 33554432 neighbourhoods (all) | ...
```

writes `circuits/Hutton32b.netlist` (text), `.wgsl` (a function over `array<u32, bits>` per cell)
and `.rs` (the same on `u64`). As a library:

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
\begin{aligned}
&Q=\{0,\dots,n-1\},\quad B=\lceil\log_2 n\rceil,\quad x=(x_0,\dots,x_{k-1})\in Q^k\ \ (x_0\text{: centre}),\quad N=n^k\\
&x_{c,\beta}\text{: bit }\beta\text{ of }x_c;\ \text{codes }n,\dots,2^B-1\text{ are don't-cares}\\
&T=(S_0,\dots,S_{k-1},E,r),\quad S_c\subseteq Q,\quad E\text{: groups of cells bound to one variable},\quad r\in Q\cup\{x_j\}\\
&\mathrm{match}_T(x)=\prod_c[x_c\in S_c]\cdot\prod_{g\in E}[x\text{ constant on }g]\\
&f(x)=r_{T^*}(x),\ \ T^*=\text{first }T\text{ with }\mathrm{match}_T(x);\ \ \text{none: }f(x)=x_0;\qquad f_b=\text{bit }b\text{ of }f\\
&(\tau x)_c=\tau(x_c),\qquad(\pi x)_{\pi(i)}=x_i\\
&{\textstyle\sum},+=\text{OR}\qquad{\textstyle\prod},\cdot=\text{AND}\qquad\oplus=\text{XOR}\qquad\lnot=\text{NOT}\qquad a\,?\,b:c=\text{select}\qquad\mathrm{secs}=\text{run time}
\end{aligned}
```

**1. Transitions**

```math
T_1,\dots,T_m=\text{table lines}\times\text{their symmetry images, in table order}
```

**2. Symmetry** (if $`N\le2^{25}`$, $`n\le64`$; `--symmetry` prints it, `--no-symmetry` skips it)

```math
\begin{aligned}
\pi&:\ \text{shift of the }k-1\text{ neighbours by }\pm\tfrac{k-1}{p},\ \ p\mid k-1,\ \ \pi(0)=0\\
\tau&\in\mathrm{Sym}(Q),\ \tau(0)=0:\ \text{greedy pairing, then swaps, maximising }\#\{x:\le1\text{ neighbour}\ne0,\ f(\pi\tau x)=\tau f(x)\}\\
C&=\{c:\forall x,\ x_0=c\Rightarrow f(\pi\tau x)=\tau f(x)\}\qquad\text{(enumerated)}\\
O&=\bigcup\{\tau\text{-orbits}\subseteq C\text{ of length }p\},\quad O_t=\tau^tO_0,\quad\mathrm{ori}(c)=t\iff c\in O_t,\quad R=Q\setminus O\\
&\text{first }p\in(4,6,2)\text{ and sign with }O\ne\varnothing;\ \text{of its }\tau\text{, the greatest }(|O|,|C|)\\[6pt]
\text{lists}&:\ \ L\ \text{for}\ f,\qquad L_b\ \text{for}\ f_b\ \ (b\lt B)\\
\text{with }\tau&:\ \ L_O\ \text{for}\ f\ \text{on}\ x_0\in O_0,\qquad L_{R,b}\ \text{for}\ f_b\ \text{on}\ x_0\in R,\qquad L_R\ \text{for}\ f\ \text{on}\ x_0\in R
\end{aligned}
```

**3. Simplification** (each list $`\ell`$ with its target $`g`$ and centres $`D`$; `--no-simplify`, `--no-unify`)

```math
\begin{aligned}
&\mathrm{first}_{>i}(x)=\min\{j>i:\mathrm{match}_j(x)\}\\
&\text{remove }T_i\ \text{ if }\ \forall x,\ x_0\in D,\ \mathrm{first}(x)=i:\ \ g(r_i(x))=g\big(r_{\mathrm{first}_{>i}(x)}(x)\big)\\
&\text{widen }S_{i,c}\to S'\supsetneq S_{i,c},\quad S'\in\{Q\}\cup\{S_{j,c}:T_j\in\ell\}\cup\{{\textstyle\bigcup_t}\tau^tS_{i,c}\ \text{ if }\ell=L_O\}\\
&\qquad\text{if }\forall x\text{ newly matched}:\ \mathrm{first}(x)\ne i\ \lor\ g(r_i(x))=g(x)\\
&\text{each step enumerates only the }x\text{ it touches;}\ \text{budget }0.2\,\mathrm{secs}\in[2,120]\text{ s}\\[6pt]
&\text{unify: }V=\{(c,S)\}\text{ tested by the lists built together;}\ \text{with }\tau\text{: }(c,S)\equiv(\pi^tc,\tau^tS)\\
&\qquad\text{drop }(c,S)\in V\text{, rarest first, if every use takes some }(c,S')\in V\text{ or }Q\text{ with every }g\text{ unchanged}\\
&\qquad\text{budget }0.2\,\mathrm{secs}\in[2,240]\text{ s; then simplify again}
\end{aligned}
```

**4. Network** (XAG: two-input AND and XOR nodes, complemented edges, structural hashing, constant folding)

```math
\begin{aligned}
&P_{c,S}=[x_c\in S]:\ \text{Shannon expansion over the bit order with fewest gates for all }S;\\
&\quad P(\mathit{on},\mathit{care})\text{ at bit }\beta,\ \text{halves }\mathit{on}_h,\mathit{care}_h,\ \mathit{off}_h=\mathit{care}_h\setminus\mathit{on}_h:\\
&\qquad\begin{array}{ll}
\mathit{care}_1=\varnothing & P(\mathit{on}_0)\\
\mathit{care}_0=\varnothing & P(\mathit{on}_1)\\
\mathit{on}_0\cap\mathit{off}_1=\mathit{on}_1\cap\mathit{off}_0=\varnothing & P(\mathit{on}_0\cup\mathit{on}_1)\qquad\text{bit free}\\
\mathit{on}_0\cap\mathit{on}_1=\mathit{off}_0\cap\mathit{off}_1=\varnothing & x_\beta\oplus P(\mathit{on}_0\cup\mathit{off}_1)\qquad\text{halves complementary}\\
\text{else} & x_\beta\,?\,P(\mathit{on}_1):P(\mathit{on}_0)
\end{array}\\
&P_{c,S}\equiv\lnot P_{c,Q\setminus S},\qquad\mathrm{Eq}_{i,j}=\prod_\beta\lnot(x_{i,\beta}\oplus x_{j,\beta})\\
&\mathrm{cube}_T=\mathrm{ISOP}_{x_0}(S_0)\cdot\prod_{c\ge1}P_{c,S_c}\cdot\prod\mathrm{Eq}\qquad(\text{ISOP of Minato and Morreale; more than 2 cubes: }P_{0,S_0})\\[6pt]
&e_T\in\{\mathrm{keep},\ v,\ \mathrm{copy}\ j\}\qquad(\text{of bit }b\text{ in }L_b)\\
&\mathrm{group}(T_i)=\text{first }G\text{ with }e_G=e_i,\\
&\qquad G\ge1+\max\{\mathrm{group}(T_j):j\lt i,\ e_j\ne e_i,\ T_i,T_j\text{ overlap and may differ}\}\qquad(\max\varnothing=-1)\\
&m_G=\sum_{T\in G}\mathrm{cube}_T,\qquad\mathrm{chain}(G_1,\dots,G_q;z)=m_{G_1}\,?\,r_{G_1}:\big(m_{G_2}\,?\,r_{G_2}:\cdots z\big)
\end{aligned}
```

Styles (`--style` picks one):

```math
\begin{array}{ll}
\mathtt{flat} & \mathrm{fire}_i=\mathrm{match}_i\cdot\lnot\sum\{\mathrm{match}_j:j\lt i,\text{ overlap, may differ}\}\\
& \mathrm{out}_b=x_{0,b}\oplus\sum_i\mathrm{fire}_i\cdot(r_{i,b}\oplus x_{0,b})\\[4pt]
\mathtt{chain} & \mathrm{out}=\mathrm{chain}(\text{groups of }L;\ x_0)\\[4pt]
\mathtt{bits} & \mathrm{out}_b=\mathrm{chain}(\text{groups of }L_b;\ x_{0,b})\\[4pt]
\mathtt{factor} & \mathtt{bits}\text{, the }m_G\text{ factored together (fast extract), most gain first:}\\
& ab\text{ in}\ge2\text{ cubes}\ \to\ v=ab\\
& bd_1+bd_2\ \to\ bv,\ \ v=d_1+d_2\qquad\text{("from the west, or from the south, ...": once)}\\
& \text{node}=\textstyle\sum\text{cubes},\ \text{cube}=\prod\text{literals, shared pairs first}\\[4pt]
\mathtt{fold} & \tau\text{ found; below}\\[4pt]
\mathtt{cover} & \mathtt{fold}\text{ over lists made from }f\text{, not from the table's text (only when chosen):}\\
& \text{states of a cell in one class if no context tells them apart;}\ f\text{ over }(x_0,\text{classes})\\
& \text{cubes grown from uncovered points: whole cells (no gate), then more centres, then single classes}\\
& \pi\text{-images added; no overlap with other results, so no priority}
\end{array}
```

$`\mathtt{fold}`$:

```math
\begin{aligned}
&o_t=P_{0,O_t}\qquad(\text{free on }R)\\
&\text{select cell }i\text{ if}\ge h\ \tau\text{-invariant sets }(\tau S=S)\text{ are tested at }i\text{ in }L_O,\ \ h\in\{3,\infty\}:\\
&\qquad y_{i,\beta}=\sum_to_t\,x_{\pi^ti,\beta}\qquad\text{("the cell I point at")}\\[6pt]
&T\in L_O:\quad D_T={\textstyle\bigcup_t}\,\tau^t(S_0\cap O_0)\\
&\qquad F_T=\prod_{i\text{ selected},\ \tau S_i=S_i}P_{y_i,S_i}\qquad M_T=\{(i,S_i):\text{the other }S_i\ne Q\}\\
&\qquad m_T=\mathrm{ISOP}(D_T)\cdot F_T\cdot\sum_to_t\prod_{(i,S)\in M_T}P_{\pi^ti,\,\tau^tS}\cdot\prod\mathrm{Eq}\circ\pi^t\\[6pt]
&\text{cycle }Z=\{\pi^tz\},\ \text{"any side (but the one at place }u\text{)"}:\\
&\qquad A(z,K,u)=\sum_tP_{\pi^tz,\,\tau^tK}\cdot\lnot o_{t'},\ \ \pi^{t'}u=\pi^tz\qquad(\text{no }u\text{: no }\lnot o\text{ factor})\\
&\qquad\prod_{z'\in Z\setminus\{u\}}\lnot P_{z',\,K\text{ as seen at }z'}\ \to\ \lnot A(z,K,u)\\
&\qquad T_1,\dots,T_q\text{ equal but for }P_{z_j,K},\ \{z_j\}=Z\setminus\{u\}\ \to\ \text{one }T\text{ with }A(z,K,u)\\[6pt]
&\text{result first, groups }G_1,\dots,G_q\text{ of }L_O:\\
&\qquad\mathrm{before}_g=\sum_{g'\lt g}m_{g'},\qquad w_r=\sum_{g:\,e_g=r}m_g\cdot\lnot\mathrm{before}_g\\
&\qquad r_b:\ \ v\mapsto\big[\tau^{\mathrm{ori}(x_0)}v\big]_b\ (\text{a }P\text{ over }O),\quad\mathrm{copy}\ j\mapsto y_{j,b},\quad\mathrm{keep}\mapsto x_{0,b}\\
&\qquad\mathrm{out}_b=\lnot\mathrm{before}_{q+1}\cdot\mathrm{chain}(\text{groups of }L_{R,b};\ x_{0,b})+\sum_{v\in\{r_b\}}v\cdot\sum_{r:\,r_b=v}w_r\\[6pt]
&\text{offered, not outputs: }A(z,K)\text{ and }A(z,K,i)\ (i\text{ selected})\text{ for every tested }(z,K);\ \text{dropped if unused}
\end{aligned}
```

**5. Check** (`--bdd-nodes` sets the store)

```math
\begin{array}{ll}
N\le2^{25} & W=Q^k\text{, enumerated, }f\text{ cached}\\[4pt]
N>2^{25} & W=2^{22}\text{ random }x\ \cup\ X\ \ \text{(step 6)}\\
& \Pi=\mathrm{ROBDD}(f_b)\ \forall b:\ \text{complemented edges, levels = input bits, centre on top or at the bottom,}\\
& \qquad\text{codes}\ge n\text{ free},\ \le2^{24}\text{ nodes}\\
& g\equiv f\iff\Pi(g_b)=\Pi(f_b)\ \forall b;\ \ \text{else counterexamples}\sim\mathcal U\big(\Pi(g_b\oplus f_b)\big)\\[4pt]
N>2^{30},\ \text{no }\Pi & \text{not optimised; }g\text{ as built, tested on }W\\[4pt]
\text{final} & g\text{ on }W;\ \ \Pi(g)=\Pi(f);\ \ N\le2^{30}\text{: }g\text{ on }Q^k\text{ too}\\
& (\text{no }\Pi\text{ and a difference: }x_{\mathrm{bad}}\to W\text{, rebuild, optimise again, at most twice})
\end{array}
```

**6. Optimisation** (only where step 5 covers $`Q^k`$; `--seconds`, `--restructure`, `--from`)

```math
\begin{aligned}
&\mathrm{starts}=\{\mathtt{fold}_{h=3},\ \mathtt{fold}_{h=\infty},\ \mathtt{factor},\ \mathtt{chain},\ \mathtt{bits},\ \mathtt{flat}\}\text{ by size};\ \ |g|\le2\min;\ \ \text{first }3\\
&\text{each: }\mathrm{descend}(g\text{ with offered},\ 0.15\,\mathrm{secs})\to\text{drop offered}\to\mathrm{descend}(\ge0.05\,\mathrm{secs})\\
&\text{best: }\mathrm{walk}(g)\text{ until secs}\\[6pt]
&X=Q^k\text{ if }N\le2^{12};\ \text{else }4096\text{ random }x\ \cup\ \forall T\text{: up to 6 }x\text{ with }\mathrm{match}_T(x)\text{, each with a copy, one cell random}\\
&v_u\in\{0,1\}^X\text{ per node, bit-parallel};\qquad\mathrm{care}_t=\{x\in X:\text{flipping }v_t(x)\text{ changes an output}\}\\
&\rho=v_t\text{ on }\mathrm{care}_t\text{, over nodes not depending on }t:\\
&\qquad\begin{array}{ll}
0,\ 1,\ u,\ \lnot u,\ ab,\ a+b,\ a\oplus b & \text{effort 1}\\
abc,\ a(b+c),\ a(b\oplus c),\ a\oplus bc,\ a\oplus b\oplus c,\ s\,?\,a:b\quad & \text{effort 2, 3}
\end{array}
\qquad\text{effort}=\begin{cases}3 & |g|\le1500\\ 2 & |g|\le6000\\ 1 & \text{else}\end{cases}\\
&\text{accept }t\to\rho:\ |g'|\lt|g|;\qquad\text{sideways: }|g'|=|g|,\ g'\ne g\\[6pt]
\mathrm{sweep}&:\ \text{every }t\text{ once, topological order, every other sweep reversed}\\
&\qquad\text{batches of }1,2,4,\dots,64:\ \text{check on }2^{18}\subset W\text{, then }W\text{, then }\Pi\ \ (\Pi\le\tfrac14\text{ of the time})\\
&\qquad\text{fail: undo to the last that held }(\Pi\text{: last proven});\ x_{\mathrm{bad}}\to X\ \ (\Pi\text{: up to }256\ x_{\mathrm{bad}}\sim\mathcal U\to X,W)\\
&\qquad\text{never ends unproven}\\
\mathrm{descend}&:\ \text{sweep until }|g|\text{ stops falling}\\
\mathrm{walk}&:\ \text{loop: descend};\ \ |g|\lt|\mathrm{best}|\Rightarrow\mathrm{best}=g;\ \ |g|>|\mathrm{best}|\Rightarrow g=\mathrm{best};\ \ \mathrm{stale}\ge600\Rightarrow\text{stop}\\
&\qquad p=\mathrm{restructure}/100\ (0.6):\ g=\mathrm{restructure}(g);\qquad1-p:\ \text{sideways sweep at }\tfrac13\text{ of the nodes}\\
&\qquad\text{nodes for}\le\tfrac12\text{ of the time left; then, if }|\mathrm{best}|\le3000\text{, the same loop on}\\
&\qquad\text{nodes + inverters (step 7)},\ \mathrm{stale}\ge400\\
\mathrm{restructure}&:\ \tfrac13\text{ regroup: maximal AND and XOR trees (inner nodes read once) paired again,}\\
&\qquad\text{most-shared pairs first, ties random};\ \ |g'|\le|g|\\
&\ \ \tfrac23\text{ recut: }k\in\{4,5,6\},\ \le8\text{ cuts a node, jitter }j\in\{\tfrac14,\tfrac14,0.6,1.5\}\\
&\qquad\text{outputs covered by cuts }C,\ |C|\le k,\text{ least logic, each cut's cost}\times\mathcal U[1,1+j]\\
&\qquad\text{each chosen node: truth table }F\text{ over }C\text{, built by the smallest first step over one }x\in C:\\
&\qquad\quad xF_1,\ \ \lnot xF_0,\ \ \lnot x+F_1,\ \ x+F_0,\ \ x\oplus F_0,\ \ x\,?\,F_1:F_0,\ \ F_0\oplus x(F_0\oplus F_1),\ \ F_1\oplus\lnot x(F_0\oplus F_1)\\
&\qquad\text{same function by construction (checked on }W)
\end{aligned}
```

**7. Gates**

```math
\begin{aligned}
\text{AND node }u&:\ \ \mathrm{AND}(a,b)\to u\quad\text{or}\quad\mathrm{OR}(\lnot a,\lnot b)\to\lnot u\\
\text{XOR node }u&:\ \ a\oplus b\to u\quad\text{or}\quad\lnot a\oplus b\to\lnot u\quad\text{or}\quad a\oplus\lnot b\to\lnot u\\
\text{NOT}&:\ \ \text{one per node read in the polarity it does not give, shared by its readers}\\
\text{forms}&:\ \ \min\#\mathrm{NOT}\text{; descents over one node's form at a time, restarts with a few forms changed, fixed work}
\end{aligned}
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
