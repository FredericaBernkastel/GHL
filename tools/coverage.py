#!/usr/bin/env python3
"""Line coverage of the repository's Rust code, and the badge `tools/coverage/badge.svg`.

    python tools/coverage.py               build, test, report, badge
    python tools/coverage.py --only root   one workspace: root (ca-rule, ruletable2netlist, ghl) or ui
    python tools/coverage.py --report      the report and badge again, from the last run's profiles
    python tools/coverage.py --heavy       with the circuit proofs too (about 15 min more)
    python tools/coverage.py --resume      run only the test binaries the last run did not finish,
                                           or that left no profile

Test binaries run one at a time (--jobs 2 runs two, but the tests that time frames then fail
under the load), the longest of the last run first; one still running after 15 min (--timeout) is
stopped and the others go on.

Needs the LLVM tools that match the compiler, once:

    rustup component add llvm-tools

The tests of both Cargo workspaces run as `cargo test --offline` builds them: the root workspace
(ca-rule, ruletable2netlist, ghl, with ghl's `compile` and `png` features on) and the
interface's (`ui/`, ghl-ui). This repository's crates are compiled with `-C instrument-coverage`
(through a small compiler wrapper the script builds); the dependencies are not, so they run at
full speed. On Windows a small hook linked into the test executables writes the profile of a
binary with a failing test too (it ends through ExitProcess, which skips the usual write). Each workspace builds into its own folder under `target/coverage/`, beside the
ordinary builds, so nothing else is rebuilt. The profiles of all test processes are merged; a
line counts as covered when any test reached it.

Counted: every line of a crate's `src/` that is compiled into a test build. Not counted: the
tests themselves (`tests/`, `examples/`, `benches/`), doc tests (stable Rust cannot measure them),
`#[ignore]`d tests (long runs and the windowed timing tests, run by hand), the WGSL shaders (they
run on the GPU, where nothing counts lines), build scripts, the measurement harness (`research/`),
the archived application (`archive/`), the toolkit spikes (`ui/spike/`) and the small tools under
`ui/tools/`, none of which have tests. A crate's `src/` files that no test build compiles (code
behind other features) are listed after the table.

Written:
    tools/coverage/badge.svg           the badge, coloured by the total
    tools/coverage/README.md           the table per crate, and how it was made
    target/coverage/html/index.html    the report, line by line
    target/coverage/lcov.info          the same as lcov, for editors
    target/coverage/summary.json       the numbers
    target/coverage/test-<ws>.log      what the tests printed
"""

import argparse
import datetime
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
import tomllib

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
OUT = os.path.join(ROOT, "target", "coverage")
# what the run leaves in the repository, for the README: the badge and the page behind it
PAGE = os.path.join(HERE, "coverage")

# name -> (manifest folder, crates as (name, folder), extra cargo arguments)
WORKSPACES = {
    "root": (
        ROOT,
        [("ca-rule", "ca-rule"), ("ruletable2netlist", "ruletable2netlist"), ("ghl", "ghl")],
        ["--workspace", "--features", "ghl/compile,ghl/png"],
    ),
    "ui": (os.path.join(ROOT, "ui"), [("ghl-ui", "ui")], []),
}

# tests left out unless --heavy: the proofs of every rule's gate network against its table.
# table_circuits takes about 3.5 min uninstrumented and more than 15 min instrumented, so under
# --heavy it is stopped at --timeout and its binary runs again without it
HEAVY = {"root": ["rule::tests::table_circuits", "rule::tests::canonical_circuits_and_hashes"]}

# what llvm-cov leaves out of the report: the standard library, crates from the registry and from
# git, and the tests' own code
IGNORE = r"[\/]\.cargo[\/]|[\/]\.rustup[\/]|[\/]rustc[\/][0-9a-f]+[\/]|[\/](tests|examples|benches)[\/]"


def log(msg):
    print(f"[{datetime.datetime.now():%H:%M:%S}] {msg}", flush=True)


def run(cmd, **kw):
    return subprocess.run(cmd, check=True, text=True, encoding="utf-8", errors="replace", **kw)


def host_and_tools():
    """The host triple, and the paths of llvm-profdata and llvm-cov (None when not installed)."""
    vv = run(["rustc", "-vV"], capture_output=True).stdout
    host = re.search(r"^host: (\S+)", vv, re.M).group(1)
    sysroot = run(["rustc", "--print", "sysroot"], capture_output=True).stdout.strip()
    bin_dir = os.path.join(sysroot, "lib", "rustlib", host, "bin")
    exe = ".exe" if os.name == "nt" else ""
    tools = [os.path.join(bin_dir, f"llvm-{t}{exe}") for t in ("profdata", "cov")]
    return host, (tools if all(os.path.exists(t) for t in tools) else None)


# What the wrapper adds to this repository's crates.
INSTRUMENT = ["-C", "instrument-coverage"]

# A test binary with a failing test ends through `process::exit(101)`, which on Windows is
# ExitProcess: the C runtime's atexit, where the profile runtime writes the profile, does not run,
# and the binary's lines would not count. ExitProcess still calls the executable's TLS callbacks,
# so this object, linked into every instrumented executable, writes the profile from one when the
# atexit did not run. (Continuous mode, `%c` with `-runtime-counter-relocation`, keeps the profile
# too, but made the engines' tests 3 to 12 times slower.) A binary stopped at --timeout still
# leaves none; it runs again without the tests that had not ended.
HOOK_RS = r'''
#![no_std]
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, Ordering};

extern "C" {
    fn __llvm_profile_write_file() -> i32;
    fn atexit(f: extern "C" fn()) -> i32;
}

static AT_EXIT: AtomicBool = AtomicBool::new(false);

extern "C" fn at_exit() {
    AT_EXIT.store(true, Ordering::SeqCst);
}

extern "C" fn init() {
    unsafe { atexit(at_exit) };
}

unsafe extern "system" fn on_tls(_module: *mut c_void, reason: u32, _reserved: *mut c_void) {
    const DLL_PROCESS_DETACH: u32 = 0;
    if reason == DLL_PROCESS_DETACH && !AT_EXIT.load(Ordering::SeqCst) {
        __llvm_profile_write_file();
    }
}

// run by the C runtime before main, after its atexit table exists
#[used]
#[link_section = ".CRT$XCU"]
static INIT: extern "C" fn() = init;

// a TLS callback of the executable
#[used]
#[link_section = ".CRT$XLB"]
static ON_TLS: unsafe extern "system" fn(*mut c_void, u32, *mut c_void) = on_tls;
'''

# The compiler wrapper: INSTRUMENT for this repository's crates only, built for the target (not
# build scripts or proc macros), and the hook (COVERAGE_HOOK) linked into those that are
# executables. Instrumenting the dependencies too (egui, naga, wgpu) would make the interface's
# tests several times slower, for lines the report leaves out anyway.
WRAPPER_RS = r'''
use std::{env, path::PathBuf, process::{exit, Command}};

fn norm(p: &std::path::Path) -> String {
    p.to_string_lossy().replace('/', "\\").to_lowercase()
}

fn main() {
    let mut args = env::args_os().skip(1);
    let rustc = args.next().expect("the compiler, as cargo passes it");
    let rest: Vec<_> = args.collect();
    let root = norm(&PathBuf::from(env::var_os("COVERAGE_ROOT").expect("COVERAGE_ROOT"))) + "\\";
    let text: Vec<String> = rest.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    let for_target = text.iter().any(|a| a == "--target");
    let build_script = text.windows(2).any(|w| w[0] == "--crate-name" && w[1].starts_with("build_script_"));
    let executable = text.iter().any(|a| a == "--test")
        || text.windows(2).any(|w| w[0] == "--crate-type" && w[1] == "bin");
    let ours = text.iter().filter(|a| a.ends_with(".rs") && !a.starts_with('-')).any(|a| {
        let p = env::current_dir().unwrap().join(a);
        let p = norm(&p);
        p.starts_with(&root) && !p.starts_with(&(root.clone() + "target\\"))
    });
    let mut cmd = Command::new(rustc);
    cmd.args(&rest);
    if for_target && ours && !build_script {
        cmd.args(INSTRUMENT);
        if let (true, Some(hook)) = (executable, env::var_os("COVERAGE_HOOK")) {
            let mut arg = std::ffi::OsString::from("-Clink-arg=");
            arg.push(hook);
            cmd.arg(arg);
        }
    }
    let status = cmd.status().expect("the compiler runs");
    exit(status.code().unwrap_or(1));
}
'''.replace("INSTRUMENT", json.dumps(INSTRUMENT))

# what the builds under target/coverage were made with; cargo does not see what the wrapper adds
FLAGS = json.dumps({"instrument": INSTRUMENT,
                    "hook": hashlib.sha1(HOOK_RS.encode()).hexdigest() if os.name == "nt" else None})


def wrapper():
    """The wrapper's executable, and on Windows the hook's object file (else None), built with
    rustc on first use and when their source changes."""
    os.makedirs(OUT, exist_ok=True)

    def build(name, source, out, args):
        src = os.path.join(OUT, name)
        old = open(src, encoding="utf-8").read() if os.path.exists(src) else None
        if old != source or not os.path.exists(out):
            with open(src, "w", encoding="utf-8", newline="\n") as f:
                f.write(source)
            run(["rustc", "-O", "--edition", "2021", *args, src, "-o", out])
        return out

    exe = build("rustc_coverage_wrapper.rs", WRAPPER_RS,
                os.path.join(OUT, "rustc-coverage-wrapper" + (".exe" if os.name == "nt" else "")), [])
    hook = None
    if os.name == "nt":
        hook = build("coverage_exit_hook.rs", HOOK_RS, os.path.join(OUT, "coverage_exit_hook.obj"),
                     ["--crate-type", "lib", "--emit", "obj", "-C", "panic=abort"])
    return exe, hook


def cargo_env(ws):
    env = dict(os.environ)
    env["RUSTC_WRAPPER"], hook = wrapper()
    env["COVERAGE_ROOT"] = ROOT
    if hook:
        env["COVERAGE_HOOK"] = hook
    env["CARGO_TARGET_DIR"] = os.path.join(OUT, ws)
    env["CARGO_INCREMENTAL"] = "0"
    # line counts need no debug information (both release profiles say so already)
    env["CARGO_PROFILE_RELEASE_DEBUG"] = "false"
    # one file a process, named from its id
    env["LLVM_PROFILE_FILE"] = os.path.join(OUT, "prof", ws, "%p-%m.profraw")
    env.setdefault("PYTHONIOENCODING", "utf-8")
    return env


def kill_tree(proc):
    if os.name == "nt":
        subprocess.run(["taskkill", "/T", "/F", "/PID", str(proc.pid)], capture_output=True)
    else:
        proc.kill()


def build_workspace(ws, host):
    """Builds one workspace's tests with coverage; returns every binary, and the test binaries to
    run as {name, exe, cwd, env}."""
    folder, _, extra = WORKSPACES[ws]
    env = cargo_env(ws)
    # --release, as the READMEs test: the test profile's overflow checks and debug assertions make
    # the engines' inner loops ten to a hundred times slower, too slow for a run of minutes
    args = ["cargo", "test", "--release", "--offline", "--target", host, "--lib", "--bins", "--tests",
            *extra, "--no-run", "--message-format=json-render-diagnostics"]

    t0 = time.monotonic()
    # cargo does not see what the wrapper adds: when FLAGS changed since the last build, this
    # repository's crates are cleaned so that they build again (the dependencies stay)
    stamp = os.path.join(env["CARGO_TARGET_DIR"], "coverage-flags.json")
    old = open(stamp, encoding="utf-8").read() if os.path.exists(stamp) else None
    if old != FLAGS and os.path.isdir(os.path.join(env["CARGO_TARGET_DIR"], host)):
        log(f"{ws}: the instrumentation changed, this repository's crates build again")
        for pkg in ("ca-rule", "ruletable2netlist", "ghl", "ghl-ui"):
            # a package outside this workspace's graph is refused, and has nothing to clean
            subprocess.run(["cargo", "clean", "--offline", "--release", "--target", host, "-p", pkg],
                           cwd=folder, env=env, capture_output=True)
    log(f"{ws}: building ({os.path.relpath(env['CARGO_TARGET_DIR'], ROOT)})")
    build = subprocess.run(args, cwd=folder, env=env, stdout=subprocess.PIPE, text=True, encoding="utf-8",
                           errors="replace")
    if build.returncode != 0:
        raise SystemExit(f"{ws}: the build failed")
    with open(stamp, "w", encoding="utf-8", newline="\n") as f:
        f.write(FLAGS)
    objects, tests = [], []
    deps = os.path.join(env["CARGO_TARGET_DIR"], host, "release", "deps")
    # what `cargo test` gives a test process: the package's folder as the working folder, the
    # CARGO_* variables, the [env] of the workspace's .cargo/config.toml, and the deps on PATH
    run_env = dict(env)
    run_env["CARGO"] = shutil.which("cargo") or "cargo"
    run_env["PATH"] = deps + os.pathsep + run_env.get("PATH", "")
    config = os.path.join(folder, ".cargo", "config.toml")
    if os.path.exists(config):
        with open(config, "rb") as f:
            for k, v in tomllib.load(f).get("env", {}).items():
                value, force = (v, True) if isinstance(v, str) else (v["value"], v.get("force", False))
                if force or k not in run_env:
                    run_env[k] = value
    for line in build.stdout.splitlines():
        if not line.startswith("{"):
            continue
        msg = json.loads(line)
        if msg.get("reason") != "compiler-artifact" or not msg.get("executable"):
            continue
        objects.append(msg["executable"])
        if not msg["profile"]["test"]:
            continue
        with open(msg["manifest_path"], "rb") as f:
            pkg = tomllib.load(f)["package"]
        target = msg["target"]
        kind = "unittests" if set(target["kind"]) & {"lib", "bin"} else target["kind"][0]
        if "bin" in target["kind"]:
            kind = "unittests-bin"
        cwd = os.path.dirname(msg["manifest_path"])
        tests.append({
            "ws": ws,
            "name": f"{pkg['name']} {kind} {target['name']}",
            "exe": msg["executable"],
            "cwd": cwd,
            "env": {**run_env, "CARGO_MANIFEST_DIR": cwd, "CARGO_PKG_NAME": pkg["name"],
                    "CARGO_PKG_VERSION": pkg.get("version", "0.0.0"),
                    "CARGO_CRATE_NAME": target["name"].replace("-", "_")},
        })
    built = time.monotonic() - t0
    log(f"{ws}: built in {built / 60:.1f} min, {len(objects)} binaries, {len(tests)} of them tests")
    # every source file the compiler read, from its dep-info files: a file of types and constants
    # alone has nothing to count, and must not look as if no build compiled it
    sources = set()
    for n in os.listdir(deps):
        if n.endswith(".d"):
            with open(os.path.join(deps, n), encoding="utf-8", errors="replace") as f:
                for line in f:
                    head, sep, rest = line.partition(": ")
                    if sep:
                        sources.update(os.path.normcase(os.path.abspath(os.path.join(folder, p)))
                                       for p in rest.split() if p.endswith(".rs"))
    with open(os.path.join(OUT, f"sources-{ws}.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(sorted(sources), f, indent=0)
    with open(os.path.join(OUT, f"objects-{ws}.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(objects, f, indent=1)
    return tests, built


RESULT = re.compile(r"test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored")


def slug(t):
    return re.sub(r"[^\w.-]+", "_", f"{t['ws']}-{t['name']}")


def read_log(path):
    """What a test binary printed: whether it reached its result, the counts (passed, failed,
    ignored), the tests that failed, and those that ran over a minute and never ended."""
    text = open(path, encoding="utf-8", errors="replace").read() if os.path.exists(path) else ""
    m = RESULT.search(text)
    if m:
        counts = [int(g) for g in m.groups()]
    else:
        counts = [len(re.findall(r" \.\.\. ok$", text, re.M)), len(re.findall(r" \.\.\. FAILED$", text, re.M)),
                  len(re.findall(r" \.\.\. ignored$", text, re.M))]
    failures = sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED", text, re.M)))
    ended = set(re.findall(r"^test (\S+) \.\.\. (?:ok|FAILED|ignored)", text, re.M))
    unfinished = [n for n in re.findall(r"^test (\S+) has been running for over", text, re.M) if n not in ended]
    return bool(m), counts, failures, unfinished


def run_tests(tests, jobs, timeout_min, heavy, resume):
    """Runs the test binaries, `jobs` at a time, the longest of the last run first. A binary still
    running after `timeout_min` is stopped and run once more without the tests that had not ended,
    so that the rest of it counts. Each binary that ends leaves a record beside its log; with
    `resume` those are kept and only the others run. Returns the tally per workspace."""
    durations_file = os.path.join(OUT, "durations.json")
    last = {}
    if os.path.exists(durations_file):
        with open(durations_file, encoding="utf-8") as f:
            last = json.load(f)
    logs = os.path.join(OUT, "logs")
    if not resume:
        shutil.rmtree(logs, ignore_errors=True)
        for ws in {t["ws"] for t in tests}:
            shutil.rmtree(os.path.join(OUT, "prof", ws), ignore_errors=True)
    os.makedirs(logs, exist_ok=True)
    for ws in {t["ws"] for t in tests}:
        os.makedirs(os.path.join(OUT, "prof", ws), exist_ok=True)

    def save(rec):
        with open(os.path.join(logs, rec["slug"] + ".json"), "w", encoding="utf-8", newline="\n") as f:
            json.dump(rec, f, indent=1)

    todo, lost = [], 0
    for t in tests:
        t["slug"], t["log"] = slug(t), os.path.join(logs, slug(t) + ".log")
        hung_file = os.path.join(logs, t["slug"] + ".hung.json")
        if resume and os.path.exists(hung_file):
            with open(hung_file, encoding="utf-8") as f:
                t["hung"] = json.load(f)
        record = os.path.join(logs, t["slug"] + ".json")
        if resume and os.path.exists(record):
            with open(record, encoding="utf-8") as f:
                if json.load(f)["profile"]:
                    continue
            # it ended, but its lines were not counted: it runs again
            lost += 1
            todo.append(t)
            continue
        reached, counts, failures, _ = read_log(t["log"])
        if resume and reached and not failures:
            # ended in a run that left no record: it reached its result and passed, so it exited
            # through the runtime's write at exit, profile and all
            save({"slug": t["slug"], "ws": t["ws"], "name": t["name"], "counts": counts, "failures": failures,
                  "took": last.get(t["name"], 0), "code": None, "profile": True, "timed_out": False,
                  "hung": []})
            continue
        todo.append(t)
    if resume:
        log(f"resuming: {len(tests) - len(todo)} binaries ended before, {len(todo)} to run"
            + (f" ({lost} of them again, as they left no profile)" if lost else ""))
    pending = sorted(todo, key=lambda t: -last.get(t["name"], 1e9))
    running = []
    while pending or running:
        while pending and len(running) < jobs:
            t = pending.pop(0)
            args = [] if heavy else [a for n in HEAVY.get(t["ws"], []) for a in ("--skip", n)]
            if t.get("hung"):
                args += [a for n in t["hung"] for a in ("--skip", n)] + ["--exact"]
            t["file"] = open(t["log"], "w", encoding="utf-8", newline="\n")
            t["proc"] = subprocess.Popen([t["exe"], *args], cwd=t["cwd"], env=t["env"], stdout=t["file"],
                                         stderr=subprocess.STDOUT)
            t["start"] = time.monotonic()
            t["timed_out"] = False
            running.append(t)
        time.sleep(0.5)
        for t in list(running):
            if t["proc"].poll() is None and time.monotonic() - t["start"] > timeout_min * 60:
                kill_tree(t["proc"])
                t["proc"].wait()
                t["timed_out"] = True
                log(f"{t['ws']}: {t['name']} stopped after {timeout_min:g} min")
            if t["proc"].poll() is None:
                continue
            t["file"].close()
            running.remove(t)
            took = time.monotonic() - t["start"]
            reached, counts, failures, unfinished = read_log(t["log"])
            if t["timed_out"] and unfinished and not t.get("hung"):
                t["hung"] = unfinished
                with open(os.path.join(logs, t["slug"] + ".hung.json"), "w", encoding="utf-8", newline="\n") as f:
                    json.dump(unfinished, f)
                log(f"{t['ws']}: {t['name']} again, without " + ", ".join(unfinished))
                pending.insert(0, t)
                continue
            # a process that was stopped, or crashed, wrote no profile: its lines are not counted
            # (one with a failing test writes it, through the hook)
            prof = os.path.join(OUT, "prof", t["ws"])
            rec = {"slug": t["slug"], "ws": t["ws"], "name": t["name"], "counts": counts, "failures": failures,
                   "took": round(took), "code": t["proc"].returncode,
                   "profile": any(n.startswith(f"{t['proc'].pid}-") and os.path.getsize(os.path.join(prof, n))
                                  for n in os.listdir(prof)),
                   "timed_out": t["timed_out"], "hung": t.get("hung", [])}
            save(rec)
            mark = " (stopped)" if t["timed_out"] else ""
            if not reached and not t["timed_out"]:
                mark += f" (ended with code {rec['code']:#x} before its result)"
            if not rec["profile"]:
                mark += " (no profile)"
            if rec["hung"]:
                mark += " (without " + ", ".join(rec["hung"]) + ")"
            log(f"{t['ws']}: {t['name']}: {counts[0]} passed, {counts[1]} failed in {took / 60:.1f} min{mark}"
                + "".join(f"\n    FAILED {n}" for n in failures))

    records = []
    for n in sorted(os.listdir(logs)):
        if n.endswith(".json") and not n.endswith(".hung.json"):
            with open(os.path.join(logs, n), encoding="utf-8") as f:
                records.append(json.load(f))
    names = {t["name"] for t in tests}
    records = [r for r in records if r["name"] in names]
    with open(durations_file, "w", encoding="utf-8", newline="\n") as f:
        json.dump({**last, **{r["name"]: r["took"] for r in records if r["took"]}}, f, indent=1)
    tallies = {}
    for ws in sorted({t["ws"] for t in tests}):
        mine = [r for r in records if r["ws"] == ws]
        with open(os.path.join(OUT, f"test-{ws}.log"), "w", encoding="utf-8", newline="\n") as f:
            for r in mine:
                f.write(f"===== {r['name']} ({r['took']} s)\n")
                f.write(open(os.path.join(logs, r["slug"] + ".log"), encoding="utf-8", errors="replace").read())
        tallies[ws] = {
            "passed": sum(r["counts"][0] for r in mine),
            "failed": sum(r["counts"][1] for r in mine),
            "ignored": sum(r["counts"][2] for r in mine),
            "failures": sorted(n for r in mine for n in r["failures"]),
            "timed_out": sorted(r["name"] for r in mine if r["timed_out"]),
            "hung": sorted(n for r in mine for n in r["hung"]),
            "no_profile": sorted(r["name"] for r in mine if not r["profile"]),
            "heavy_skipped": [] if heavy else HEAVY.get(ws, []),
        }
        with open(os.path.join(OUT, f"tally-{ws}.json"), "w", encoding="utf-8", newline="\n") as f:
            json.dump(tallies[ws], f, indent=1)
    return tallies


def merge(profdata, inputs, out):
    raws = []
    for d in inputs:
        raws += [os.path.join(d, n) for n in os.listdir(d) if n.endswith((".profraw", ".profdata"))] \
            if os.path.isdir(d) else [d]
    if not raws:
        raise SystemExit(f"no profiles for {os.path.basename(out)}: run the tests first")
    lst = out + ".inputs"
    with open(lst, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(raws) + "\n")
    # a profile cut short (a process stopped while writing it) is left out with a warning
    run([profdata, "merge", "-sparse", "-failure-mode=all", "-f", lst, "-o", out])
    return out


def cov_args(profile, objects):
    out = ["-instr-profile", profile, "-ignore-filename-regex", IGNORE, objects[0]]
    for o in objects[1:]:
        out += ["-object", o]
    return out


def file_summaries(cov, profile, objects):
    """{absolute path: (lines, covered)} for the repository's files in the report."""
    res = subprocess.run([cov, "export", "-summary-only", *cov_args(profile, objects)], capture_output=True,
                         text=True, encoding="utf-8", errors="replace")
    if res.returncode != 0:
        raise SystemExit(f"llvm-cov export failed:\n{res.stderr}")
    files = {}
    for data in json.loads(res.stdout)["data"]:
        for f in data["files"]:
            path = os.path.normcase(os.path.abspath(f["filename"]))
            lines = f["summary"]["lines"]
            files[path] = (lines["count"], lines["covered"])
    return files


def crate_of(path):
    """The crate a source path belongs to, when it is under a crate's `src/`."""
    for _, crates, _ in WORKSPACES.values():
        for name, folder in crates:
            src = os.path.normcase(os.path.join(ROOT, folder, "src")) + os.sep
            if path.startswith(src):
                return name
    return None


def by_crate(files):
    out = {}
    for path, (n, c) in files.items():
        crate = crate_of(path)
        if crate:
            t = out.setdefault(crate, [0, 0, 0])
            t[0] += n
            t[1] += c
            t[2] += 1
    return out


def pct(c, n):
    return 100.0 * c / n if n else 0.0


def colour(p):
    for limit, hexa in ((90, "#4c1"), (80, "#97ca00"), (70, "#a4a61d"), (60, "#dfb317"), (50, "#fe7d37")):
        if p >= limit:
            return hexa
    return "#e05d44"


# advance widths of Verdana at 11 px (units of 1/2048 em, from the font's hmtx table), for the
# characters a badge uses; others take the width of a digit
_VERDANA = {**{d: 1302 for d in "0123456789"}, ".": 748, "%": 2275, " ": 720, "c": 1066, "o": 1255,
            "v": 1212, "e": 1219, "r": 874, "a": 1229, "g": 1276, "n": 1300, "/": 1042}


def text_width(s):
    return sum(_VERDANA.get(ch, 1302) for ch in s) * 11 / 2048


def badge_svg(label, value, fill):
    """A flat badge in the common layout (grey label, coloured value), drawn here, not fetched."""
    lw, vw = text_width(label), text_width(value)
    left, right = round(lw + 10), round(vw + 10)
    w = left + right

    def text(x, s, tw):
        x10, tw10 = round(x * 10), round(tw * 10)
        return (f'<text aria-hidden="true" x="{x10}" y="150" fill="#010101" fill-opacity=".3" '
                f'transform="scale(.1)" textLength="{tw10}">{s}</text>'
                f'<text x="{x10}" y="140" transform="scale(.1)" fill="#fff" textLength="{tw10}">{s}</text>')

    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="20" role="img" '
        f'aria-label="{label}: {value}"><title>{label}: {value}</title>'
        f'<linearGradient id="s" x2="0" y2="100%"><stop offset="0" stop-color="#bbb" stop-opacity=".1"/>'
        f'<stop offset="1" stop-opacity=".1"/></linearGradient>'
        f'<clipPath id="r"><rect width="{w}" height="20" rx="3" fill="#fff"/></clipPath>'
        f'<g clip-path="url(#r)"><rect width="{left}" height="20" fill="#555"/>'
        f'<rect x="{left}" width="{right}" height="20" fill="{fill}"/>'
        f'<rect width="{w}" height="20" fill="url(#s)"/></g>'
        f'<g fill="#fff" text-anchor="middle" font-family="Verdana,Geneva,DejaVu Sans,sans-serif" '
        f'text-rendering="geometricPrecision" font-size="110">'
        f'{text(left / 2, label, lw)}{text(left + right / 2, value, vw)}</g></svg>\n'
    )


def unbuilt_sources(measured):
    """The `src/` files of the measured crates that no test build compiled."""
    seen = set()
    for ws in measured:
        with open(os.path.join(OUT, f"sources-{ws}.json"), encoding="utf-8") as f:
            seen.update(json.load(f))
    out = []
    for ws in measured:
        for _, folder in WORKSPACES[ws][1]:
            src = os.path.join(ROOT, folder, "src")
            for d, _, names in os.walk(src):
                for n in names:
                    p = os.path.normcase(os.path.abspath(os.path.join(d, n)))
                    if n.endswith(".rs") and p not in seen:
                        out.append(os.path.relpath(p, ROOT).replace(os.sep, "/"))
    return sorted(out)


def git(*args):
    return run(["git", *args], cwd=ROOT, capture_output=True).stdout.strip()


def report(cov, profdata, measured, minutes):
    """Merges the profiles, writes the reports and the badge, and prints the table."""
    objects, tallies = {}, {}
    for ws in measured:
        with open(os.path.join(OUT, f"objects-{ws}.json"), encoding="utf-8") as f:
            objects[ws] = json.load(f)
        with open(os.path.join(OUT, f"tally-{ws}.json"), encoding="utf-8") as f:
            tallies[ws] = json.load(f)

    log("merging the profiles")
    own = {ws: merge(profdata, [os.path.join(OUT, "prof", ws)], os.path.join(OUT, f"{ws}.profdata"))
           for ws in measured}
    every = [o for ws in measured for o in objects[ws]]
    allprof = merge(profdata, list(own.values()), os.path.join(OUT, "all.profdata"))

    log("reading the coverage")
    files = file_summaries(cov, allprof, every)
    total = by_crate(files)
    own_crate = {}
    for ws in measured:
        own_crate.update({k: v for k, v in by_crate(file_summaries(cov, own[ws], objects[ws])).items()
                          if any(k == name for name, _ in WORKSPACES[ws][1])})

    log("writing lcov and html")
    with open(os.path.join(OUT, "lcov.info"), "w", encoding="utf-8", newline="\n") as f:
        subprocess.run([cov, "export", "-format=lcov", *cov_args(allprof, every)], stdout=f, check=True)
    html = os.path.join(OUT, "html")
    shutil.rmtree(html, ignore_errors=True)
    subprocess.run([cov, "show", "-format=html", "-output-dir", html, "-show-line-counts-or-regions",
                    "-show-instantiations=false", "-project-title", "GHL", *cov_args(allprof, every)],
                   check=True, capture_output=True)

    order = [name for ws in measured for name, _ in WORKSPACES[ws][1]]
    n_all = sum(total[c][0] for c in order if c in total)
    c_all = sum(total[c][1] for c in order if c in total)
    p_all = pct(c_all, n_all)
    unbuilt = unbuilt_sources(measured)

    rows = []
    print()
    print(f"{'crate':<20}{'files':>6}{'lines':>9}{'own tests':>12}{'all tests':>12}")
    for c in order:
        n, cv, nf = total.get(c, [0, 0, 0])
        on, oc, _ = own_crate.get(c, [0, 0, 0])
        rows.append((c, nf, n, cv, pct(oc, on), pct(cv, n)))
        print(f"{c:<20}{nf:>6}{n:>9}{pct(oc, on):>11.1f}%{pct(cv, n):>11.1f}%")
    print(f"{'total':<20}{sum(r[1] for r in rows):>6}{n_all:>9}{'':>12}{p_all:>11.1f}%")
    print()

    passed = sum(t["passed"] for t in tallies.values())
    failed = sum(t["failed"] for t in tallies.values())
    ignored = sum(t["ignored"] for t in tallies.values())
    failures = [f"{ws}: {name}" for ws, t in tallies.items() for name in t["failures"]]
    timed_out = [f"{ws}: {name}" for ws, t in tallies.items() for name in t.get("timed_out") or []]
    heavy_skipped = [name for t in tallies.values() for name in t.get("heavy_skipped", [])]
    no_profile = [f"{ws}: {name}" for ws, t in tallies.items() for name in t.get("no_profile", [])]
    hung = [f"{ws}: {name}" for ws, t in tallies.items() for name in t.get("hung", [])]

    summary = {
        "date": datetime.datetime.now().astimezone().isoformat(timespec="seconds"),
        "commit": git("rev-parse", "HEAD"),
        "changed": bool(git("status", "--porcelain", "--", "ca-rule", "ruletable2netlist", "ghl", "ui/src")),
        "rustc": run(["rustc", "--version"], capture_output=True).stdout.strip(),
        "workspaces": measured,
        "minutes": minutes,
        "tests": {"passed": passed, "failed": failed, "ignored": ignored, "failures": failures,
                  "timed_out": timed_out, "heavy_skipped": heavy_skipped, "no_profile": no_profile,
                  "hung": hung},
        "crates": {r[0]: {"files": r[1], "lines": r[2], "covered": r[3], "own_tests_pct": round(r[4], 2),
                          "all_tests_pct": round(r[5], 2)} for r in rows},
        "total": {"lines": n_all, "covered": c_all, "pct": round(p_all, 2)},
        "not_built": unbuilt,
    }
    with open(os.path.join(OUT, "summary.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(summary, f, indent=1)

    if set(measured) != set(WORKSPACES):
        log("one workspace only: tools/coverage/ left as it is")
        return summary

    os.makedirs(PAGE, exist_ok=True)
    with open(os.path.join(PAGE, "badge.svg"), "w", encoding="utf-8", newline="\n") as f:
        f.write(badge_svg("coverage", f"{p_all:.1f}%", colour(p_all)))
    write_page(summary)
    log("wrote tools/coverage/badge.svg and tools/coverage/README.md")
    return summary


def write_page(s):
    day = s["date"][:10]
    state = " with uncommitted changes" if s["changed"] else ""
    took = f"{s['minutes']:.0f} min" if s["minutes"] else "an earlier run"
    t = s["tests"]
    lines = [
        "# Code coverage",
        "",
        f"Line coverage of the Rust code, measured on {day} at commit `{s['commit'][:7]}`{state}, "
        f"with {s['rustc']}. The run built and tested both workspaces in {took}: "
        f"{t['passed']} tests passed, {t['failed']} failed, {t['ignored']} are ignored by default.",
        "",
        "| Crate | Files | Lines | Covered by its own tests | Covered by all tests |",
        "|:--|--:|--:|--:|--:|",
    ]
    for name, c in s["crates"].items():
        lines.append(f"| `{name}` | {c['files']} | {c['lines']} | {c['own_tests_pct']:.1f} % | "
                     f"{c['all_tests_pct']:.1f} % |")
    tot = s["total"]
    lines.append(f"| **Total** | {sum(c['files'] for c in s['crates'].values())} | {tot['lines']} | | "
                 f"**{tot['pct']:.1f} %** |")
    lines += [
        "",
        "A line is one that holds code the compiler counts; a covered line is one some test ran. "
        "*Own tests* are those of the crate's workspace (the root workspace for `ca-rule`, "
        "`ruletable2netlist` and `ghl`; `ui/` for `ghl-ui`); *all tests* adds the interface's tests, "
        "which also drive `ghl` and `ca-rule`. The badge shows the total over all tests.",
        "",
        "Counted: the lines of each crate's `src/` compiled into a test build, with `ghl`'s `compile` "
        "and `png` features on. Not counted: the tests themselves, doc tests, the tests marked "
        "`#[ignore]` (long runs and the timing tests that open a window), the WGSL shaders, build "
        "scripts, the measurement harness (`research/`), the archived application (`archive/`), and "
        "the toolkit spikes and small tools under `ui/`, which have no tests.",
    ]
    if t["failures"]:
        lines += ["", "Failed in this run: " + ", ".join(f"`{f}`" for f in t["failures"]) + "."]
    if t["timed_out"]:
        lines += ["", "Stopped at the time limit: " + ", ".join(t["timed_out"]) + "."]
    if t.get("hung"):
        lines += ["", "Tests that did not end within the time limit when instrumented, and were left out "
                  "of a second run of their binary: " + ", ".join(f"`{n}`" for n in t["hung"]) + "."]
    if t.get("no_profile"):
        lines += ["", "Test binaries that left no profile (stopped, or crashed), so "
                  "the lines only they reach count as not covered: "
                  + ", ".join(f"`{n}`" for n in t["no_profile"]) + "."]
    if t.get("heavy_skipped"):
        lines += ["", "Left out of this run as too long when instrumented (`--heavy` runs them): "
                  + ", ".join(f"`{n}`" for n in t["heavy_skipped"]) + "."]
    if s["not_built"]:
        lines += ["", "Source files no test build compiles, so not in the table: "
                  + ", ".join(f"`{p}`" for p in s["not_built"]) + "."]
    lines += [
        "",
        "## Measuring it again",
        "",
        "```sh",
        "rustup component add llvm-tools   # once: llvm-profdata and llvm-cov for this compiler",
        "python tools/coverage.py",
        "python tools/coverage.py --heavy  # with the circuit proofs too, about 15 min longer",
        "```",
        "",
        "The script builds both workspaces' tests as `cargo test --release` does, this repository's "
        "crates with `-C instrument-coverage`, into `target/coverage/`; runs them offline; merges "
        "the profiles; and writes this page, the badge `badge.svg` beside it, a line-by-line report "
        "(`target/coverage/html/index.html`) and an lcov file (`target/coverage/lcov.info`). See the "
        "top of [`tools/coverage.py`](../coverage.py) for its options.",
        "",
    ]
    with open(os.path.join(PAGE, "README.md"), "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--only", choices=sorted(WORKSPACES), help="one workspace only (no badge)")
    ap.add_argument("--report", action="store_true", help="report again from the last run's profiles")
    ap.add_argument("--heavy", action="store_true",
                    help="also run the circuit proofs (about 15 min more when instrumented)")
    ap.add_argument("--resume", action="store_true",
                    help="keep the test binaries that ended in the last run with a profile, "
                         "and run the others")
    ap.add_argument("--jobs", type=int, default=1, help="test binaries run at once (default 1)")
    ap.add_argument("--timeout", type=float, default=15, metavar="MIN",
                    help="stop a test binary after this many minutes (default 15)")
    a = ap.parse_args()

    measured = [a.only] if a.only else list(WORKSPACES)
    host, tools = host_and_tools()
    os.makedirs(OUT, exist_ok=True)
    t0 = time.monotonic()
    if not a.report:
        tests = []
        for ws in measured:
            tests += build_workspace(ws, host)[0]
        log(f"testing: {len(tests)} binaries, {a.jobs} at a time (output in "
            f"{os.path.relpath(os.path.join(OUT, 'logs'), ROOT)})")
        t1 = time.monotonic()
        run_tests(tests, a.jobs, a.timeout, a.heavy, a.resume)
        log(f"tested in {(time.monotonic() - t1) / 60:.1f} min")
    minutes = (time.monotonic() - t0) / 60 if not a.report else None
    minutes_file = os.path.join(OUT, "minutes.json")
    if a.resume and minutes is not None and os.path.exists(minutes_file):
        with open(minutes_file, encoding="utf-8") as f:
            minutes += json.load(f)
    if minutes is not None:
        with open(os.path.join(OUT, "minutes.json"), "w", encoding="utf-8") as f:
            json.dump(minutes, f)
    elif os.path.exists(os.path.join(OUT, "minutes.json")):
        with open(os.path.join(OUT, "minutes.json"), encoding="utf-8") as f:
            minutes = json.load(f)

    if tools is None:
        tools = host_and_tools()[1]
    if tools is None:
        log("llvm-profdata and llvm-cov are missing: `rustup component add llvm-tools`, then "
            "`python tools/coverage.py --report` makes the report from the profiles kept")
        return 2
    s = report(tools[1], tools[0], measured, minutes)
    tot = s["total"]
    log(f"total line coverage {tot['pct']:.1f}% ({tot['covered']} of {tot['lines']} lines); "
        f"html in {os.path.relpath(os.path.join(OUT, 'html', 'index.html'), ROOT)}; "
        f"{(time.monotonic() - t0) / 60:.1f} min in all")
    return 1 if s["tests"]["failed"] or s["tests"]["timed_out"] else 0


if __name__ == "__main__":
    sys.exit(main())
