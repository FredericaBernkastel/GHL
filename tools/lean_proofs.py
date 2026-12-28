#!/usr/bin/env python3
"""The proof build: hax and Lean on the workspace's Rust code, and the listing of what is proved.

    python tools/lean_proofs.py           extract, build, and write the listing
    python tools/lean_proofs.py --check   the same, but exit 1 where the listing in the repository
                                          is not the one that comes out, and leave it as it is

Every crate of the root workspace whose code is proved has a `hax.toml`. hax
(https://github.com/pereq-dev/hax) carries the crate into a Lean package below its `proofs/`, but for
what the `hax.toml` leaves out, and states every contract on its functions
(`#[cfg_attr(hax, requires(..))]`, `#[cfg_attr(hax, ensures(..))]`) as a proposition to prove. hax
alone sets `cfg(hax)`: in every other build the contracts, and the crate `hax-lib` that reads them,
are not there. The proofs are written by hand in the package's `Verification/`, and Lean checks them
as it builds the package. What hax writes is not kept in the repository: it is written anew here,
from the code as it is.

That a package builds says less than it seems to. A contract may have no theorem, a theorem may say
less than its contract, its file may not be part of the build, and a proof may rest on `sorry` or on
an axiom of its own. So the listing is not made from the files but from Lean's environment after the
build (tools/lean-coverage/Theorems.lean): every contract, the theorem that states it for all
arguments, and the axioms and hand-written models that the theorem rests on.

The listing, tools/lean-coverage/theorems.tsv, also has a digest of the text of every item that hax
took. tools/lean_coverage.py reads it, on any machine, and sees by the digests whether the code is
still the code that was proved.

Needed: Linux, or macOS on Arm (on Windows: WSL, with the repository in its own file system), Rust,
`cargo-hax` in the version of the crates' `hax-lib`, `elan`, and 15 GB on the disk. hax fetches Charon
and Aeneas, and elan and Lake fetch Lean, Mathlib and the two libraries of the packages, all in the
versions that hax and the packages pin. The first run takes some minutes for that, the next ones one.
"""

import argparse
import difflib
import os
import re
import subprocess
import sys
import tempfile
import tomllib

import lean_coverage as coverage

THEOREMS = os.path.join(coverage.PAGE, "Theorems.lean")

HEAD = """\
# What is proved of the workspace's Rust code. Written by tools/lean_proofs.py, which runs hax and
# Lean; do not edit. The fields of a line are apart by tabs.
#
#   package   the crate, its Lean package, the versions of hax and Lean
#   taken     a file, a number of lines, a digest of their text, the item that hax took from there
#   contract  the function, its theorem or -, the axioms and models that the theorem rests on
"""


def run(*command, cwd=coverage.ROOT):
    """A command whose failure ends the build."""
    print(f"$ {' '.join(command)}", flush=True)
    # with `CI` set, Lake builds the library of Aeneas instead of fetching its release
    env = {k: v for k, v in os.environ.items() if k != "CI"}
    if subprocess.run(command, cwd=cwd, env=env).returncode:
        sys.exit(f"failed: {' '.join(command)} (in {os.path.relpath(cwd, coverage.ROOT)})")


def output(*command, cwd=coverage.ROOT):
    return subprocess.run(command, cwd=cwd, capture_output=True, text=True, check=True).stdout.strip()


# an item as Aeneas writes it: a comment with the Rust path in brackets and the place in the source,
# then a declaration
ITEM = re.compile(
    r"/--(?P<comment>(?:(?!-/).)*?Source: '(?P<file>[^'\n]+)', lines (?P<first>\d+):\d+-(?P<last>\d+):\d+(?:(?!-/).)*)-/"
    r"(?:\s*@\[[^\]]*\])*\s*(?:(?:noncomputable|private|protected|partial|unsafe|public)\s+)*"
    r"(?:def|impl_def|abbrev|inductive|structure|class|instance|theorem|axiom|opaque)\s+(?P<name>\S+)",
    re.S,
)


def rust_path(comment):
    """The path in the first brackets of a comment; the path of an impl may have brackets itself."""
    first, depth = comment.index("["), 0
    for i in range(first, len(comment)):
        depth += (comment[i] == "[") - (comment[i] == "]")
        if depth == 0:
            return " ".join(comment[first + 1:i].split())
    raise ValueError(f"brackets that are never closed: {comment}")


def extracted(folder):
    """What hax wrote into a folder: the items [(path of the source, first line, last line, Rust
    path)] that lie in this repository, in the order of the sources, each text once, and the Rust
    path of every Lean name. The sources of a workspace are named from its root, those of Rust's own
    library by absolute paths."""
    items, names = {}, {}
    for file in sorted(os.listdir(folder)):
        if not file.endswith(".lean") or file.endswith("_Template.lean") or file == "ProofObligations.lean":
            continue
        with open(os.path.join(folder, file), encoding="utf-8") as f:
            text = f.read()
        namespace = re.search(r"^namespace (\S+)", text, re.M)
        for m in ITEM.finditer(text):
            path = rust_path(m["comment"])
            names[f"{namespace[1]}.{m['name']}"] = path
            if not m["file"].startswith("/") and coverage.source_lines(m["file"]):
                place = (m["file"], int(m["first"]), int(m["last"]))
                items[place] = min(items.get(place, path), path, key=lambda p: (len(p), p))
    return [(*place, path) for place, path in sorted(items.items())], names


def camel_case(name):
    """The name of the Lean library that hax makes of the name of a scenario."""
    return "".join(part[:1].upper() + part[1:] for part in re.split("[-_]", name))


def contracts(package, library):
    """[(function, theorem or -, what it rests on)] by the environment of a package that is built."""
    with tempfile.TemporaryDirectory() as folder:
        out, program = os.path.join(folder, "contracts"), os.path.join(folder, "Theorems.lean")
        with open(THEOREMS, encoding="utf-8") as f:
            text = f.read()
        with open(program, "w", encoding="utf-8") as f:
            f.write(f'import Lean\nimport {library}\n\n{text}\nrun_meta Proofs.list `{library} "{out}"\n')
        run("lake", "env", "lean", program, cwd=package)
        with open(out, encoding="utf-8") as f:
            return [tuple(line.split("\t")) for line in f.read().splitlines()]


def listing_of(crate, scenario, keys, hax):
    """The lines of the listing for one package: it is built, then asked what it has proved."""
    library = camel_case(scenario)
    package = os.path.join(coverage.ROOT, crate, *keys.get("output-dir", f"proofs/{scenario}/lean").split("/"))
    run("lake", "exe", "cache", "get", cwd=package)
    run("lake", "build", cwd=package)
    with open(os.path.join(package, "lean-toolchain"), encoding="utf-8") as f:
        lean = f.read().strip().rpartition(":")[2].removeprefix("v")
    lines = [("package", crate, library, f"hax {hax}, Lean {lean}")]
    items, names = extracted(os.path.join(package, library, "Extraction"))
    for path, first, last, item in items:
        text = coverage.source_lines(path)[first - 1:last]
        lines.append(("taken", path, str(len(text)), coverage.digest(text), item))
    for function, theorem, rests in contracts(package, library):
        lines.append(("contract", names[function], theorem, rests))
    return ["\t".join(line) for line in lines]


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--check", action="store_true", help="compare with the listing in the repository, do not write it")
    args = ap.parse_args()

    with open(os.path.join(coverage.ROOT, "Cargo.toml"), "rb") as f:
        crates = tomllib.load(f)["workspace"]["members"]
    scenarios = []
    for crate in crates:
        config = os.path.join(coverage.ROOT, crate, "hax.toml")
        if os.path.exists(config):
            with open(config, "rb") as f:
                scenarios += [(crate, name, keys) for name, keys in tomllib.load(f).get("scenario", {}).items()]

    version = output("cargo", "hax", "--version")
    hax = re.search(r"\d+\.\d+\.\d+\S*", version)
    if not hax:
        sys.exit(f"cargo hax --version says no version: {version}")
    run("cargo", "hax", "extract", "--locked")
    lines = [line for scenario in scenarios for line in listing_of(*scenario, hax[0])]
    new = HEAD + "\n" + "\n".join(lines) + "\n"

    proved = [line for line in lines if line.startswith("contract\t") and "\t-\t" not in line]
    print(f"{sum(line.startswith('contract') for line in lines)} contracts, {len(proved)} with a theorem")
    old = ""
    if os.path.exists(coverage.LISTING):
        with open(coverage.LISTING, encoding="utf-8") as f:
            old = f.read()
    if args.check:
        if old != new:
            sys.stdout.writelines(difflib.unified_diff(old.splitlines(True), new.splitlines(True), "in the repository", "as proved now"))
            sys.exit("the listing is out of date: run python tools/lean_proofs.py, then python tools/lean_coverage.py")
        print("the listing is what the proof build gives")
        return 0
    with open(coverage.LISTING, "w", encoding="utf-8", newline="\n") as f:
        f.write(new)
    print(f"written: {os.path.relpath(coverage.LISTING, coverage.ROOT)}; now python tools/lean_coverage.py")
    return 0


if __name__ == "__main__":
    sys.exit(main())
