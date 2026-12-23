# Commercial licensing

GHL is dual-licensed: you can use it under an open-source license, or buy a commercial license
from its author.

## Open source: AGPL-3.0 and MIT

| Crates | License |
|---|---|
| `ca-rule`, `ruletable2netlist`, `logic-synthesis` | MIT ([`ca-rule/LICENSE`](ca-rule/LICENSE), [`ruletable2netlist/LICENSE`](ruletable2netlist/LICENSE), [`logic-synthesis/LICENSE`](logic-synthesis/LICENSE)) |
| All other crates and code in this repository, among them `ghl` and `ghl-ui` | GNU AGPL-3.0-only ([`LICENSE`](LICENSE)) |
| The paper: [`paper.md`](paper.md), its source `research/paper2/paper_src.md` and its figures in `research/figures` | CC BY 4.0 ([`research/paper2/LICENSE`](research/paper2/LICENSE)) |

Under the AGPL anyone may use GHL for any purpose, commercial ones included, free of charge.
In return, if you distribute a program that includes GHL, or let users interact with it over a
network, you must release that program's complete source code under the AGPL-3.0 as well.

The MIT crates need no commercial license.

## Commercial license

You need a commercial license if you want to use the AGPL-licensed parts of GHL in a product or
service and keep its source code closed. It is a separate written agreement with the author that
grants you rights to use, modify and ship GHL without the AGPL's obligations. Scope, term and fees
are agreed for each license.

This page is a summary. The license texts and the written agreement are what count.

## What a commercial license does not cover

A commercial license only covers code whose copyright the author holds. Work by other authors keeps
its own license, among it:

- the crates GHL depends on (permissive licenses: MIT, Apache-2.0, BSD, Zlib and similar);
- the fonts of `ghl-ui` (SIL Open Font License 1.1, [`ui/fonts`](ui/fonts)) and its icons (Lucide, ISC);
- the rule tables of other authors that `ghl` embeds (`Hutton32`, `JvN29`, `Nobili32`, from Golly and
  the Rule Table Repository), and the patterns and rules of the submodules under `research/`.

## Contact

To ask for a commercial license, write to <bernkastel.frederica@protonmail.com>. Say what your
product is, how it uses GHL, and where it will run.
