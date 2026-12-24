"""Removes from ui/target what no current build uses. Cargo leaves the products of every setting it was ever run with beside
the newest ones: another profile, another lock file, another compiler, a test target that is gone.

    python ui/tools/sweep.py              what it would free, by kind (nothing is removed)
    python ui/tools/sweep.py --go         remove it
    python ui/tools/sweep.py --hours 0    of each target, the last build alone is current

Run it after a change of ui/Cargo.toml, ui/Cargo.lock, ui/.cargo/config.toml or the toolchain: between two of those, cargo
writes over its own files and nothing piles up. It reads cargo's own records and some thousand small files, in a second or
two, and it may be run at any time: with a build under way it says so and touches nothing.

What is current: of each target this package has (the library, the program, a test program), the products last built, unless
that was three days before the folder's newest build, and those of its other settings built within --hours of them (the
tests and `cargo check`, say); everything these were made of, which cargo's records name (target/PROFILE/.fingerprint: a
unit's file has the hash of each unit it depends on); and what a build made that has not come to its end, for the next one
to go on from. The compiler's caches (target/PROFILE/incremental) carry no name of cargo's: one is kept if a current unit
of its crate was being compiled when its newest session began.

It touches ui/target/debug and ui/target/release alone, never ui/target/tmp (the tests' pictures and logs)."""
import argparse
import json
import msvcrt
import os
import re
import shutil
import stat
import subprocess
import sys
import time

UI = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PACKAGE = "ghl-ui"
HASH = re.compile(r"-([0-9a-f]{16})(?=\.|$)")
DAYS = 3  # a target last built so long before the others is not in use


class Unit:
    """One thing cargo compiled or ran, or was about to, from its record in .fingerprint."""

    def __init__(self, folder, path, name):
        self.folder = folder  # PACKAGE-HASH, the name of its folders and the end of its files' names
        self.package, self.hash = folder.rsplit("-", 1)
        self.name = name  # lib-ghl_ui, bin-ghl-ui, test-integration-test-all, run-build-script-...; empty: never finished
        self.id, self.uses, self.settings = None, [], None
        self.begun = self.done = max(os.path.getmtime(p) for p in [path] + [os.path.join(path, f) for f in os.listdir(path)])
        begun = os.path.join(path, "invoked.timestamp")
        if os.path.exists(begun):
            self.begun = os.path.getmtime(begun)
        if name:
            with open(os.path.join(path, name + ".json"), encoding="utf-8") as f:
                record = json.load(f)
            self.uses = [(d[1], d[3]) for d in record["deps"]]
            self.settings = json.dumps([record.get(k) for k in ("rustc", "profile", "features", "config", "compile_kind", "rustflags")])
            # (emptied when the unit is compiled, and written when that has succeeded)
            with open(os.path.join(path, name), encoding="ascii") as f:
                self.id = f.read().strip()
            if self.id:
                self.done = os.path.getmtime(os.path.join(path, name))
                if self.begun > self.done:
                    self.begun = 0  # (the program's and an example's records share a folder: the other was compiled since)

    def crate(self):
        """The name its crate's cache begins with."""
        for kind in ("test-integration-test-", "test-lib-", "test-bin-", "test-example-", "lib-", "bin-", "example-", "bench-"):
            if self.name.startswith(kind):
                return self.name[len(kind):].replace("-", "_")
        return "build_script_build" if self.name.startswith("build-script") else None


def units(root):
    """Every record of a profile's folder."""
    out = []
    base = os.path.join(root, ".fingerprint")
    for folder in os.listdir(base):
        path = os.path.join(base, folder)
        out += [Unit(folder, path, n) for n in [f[:-5] for f in os.listdir(path) if f.endswith(".json")] or [""]]
    return out


def targets():
    """The names cargo's records have for the targets this package has now, as programs and as tests."""
    m = subprocess.run(["cargo", "metadata", "--offline", "--no-deps", "--format-version", "1"], cwd=UI, capture_output=True, encoding="utf-8")
    if m.returncode:
        sys.exit("cargo metadata: " + m.stderr)
    out = set()
    for p in json.loads(m.stdout)["packages"]:
        for t in p["targets"]:
            kind = {"test": "integration-test", "bench": "bench"}.get(t["kind"][0], t["kind"][0])
            out |= {f"{kind}-{t['name']}", f"test-{kind}-{t['name']}"}
    return out


def current(every, hours, have):
    """The package's own units in use, all they were made of, and when the last of them was finished."""
    own = {}
    for u in every:
        if u.package == PACKAGE and u.name in have:
            own.setdefault(u.name, []).append(u)
    newest = max((u.done for us in own.values() for u in us), default=0)
    keep = []
    for us in own.values():
        us.sort(key=lambda u: -u.done)
        seen = set()
        for u in us:
            # (one built with other features below it has the same settings: the library of the tests and that of the program)
            if (u.settings, u.folder) not in seen and us[0].done >= newest - DAYS * 86400 and u.done >= us[0].done - hours * 3600:
                seen.add((u.settings, u.folder))
                keep.append(u)
    by, named = {}, {}
    for u in every:
        by.setdefault(u.id, []).append(u)
        named.setdefault(u.name[4:] if u.name.startswith("lib-") else u.name, []).append(u)
    # (made since the last build that came to its end: of one that has not)
    ended = max((u.done for u in keep if u.id), default=0)
    used, todo = set(), keep + [u for u in every if u.done > ended]
    while todo:
        u = todo.pop()
        if u in used:
            continue
        used.add(u)
        for name, i in u.uses:
            # (compiled again since: the newest of its name)
            todo += by.get(i.to_bytes(8, "little").hex()) or sorted(named.get(name, []), key=lambda d: d.done)[-1:]
    return keep, used, ended


def session_time(name):
    """When a session of the compiler's cache began: s-TIME-RANDOM[-HASH], the time in microseconds, base 36."""
    m = re.match(r"s-([0-9a-z]+)-", name)
    return int(m.group(1), 36) / 1e6 if m else None


def sizes(root, goes):
    """The bytes that go, by kind, and those that stay. (Cargo and the compiler give one file several names: it is freed
    with the last of them.)"""
    goes = {os.path.relpath(p, root) for _, p in goes}
    files = {}
    for d, _, names in os.walk(root):
        # the kind's folder and what lies in it: what goes, goes whole
        top = os.path.relpath(d, root).split(os.sep)
        for n in names:
            s = os.stat(os.path.join(d, n))
            rel = os.sep.join((top + [n])[:2])
            f = files.setdefault((s.st_dev, s.st_ino), [s.st_size, True, top[0]])
            f[1] &= rel in goes
    by, stays = {}, 0
    for n, going, kind in files.values():
        if going:
            by[kind] = by.get(kind, 0) + n
        else:
            stays += n
    return by, stays


def stale(root, hours, have):
    """What of a profile's folder goes, as (kind, path), and the package's own units that stay."""
    roots, used, ended = current(units(root), hours, have)
    folders, hashes = {u.folder for u in used}, {u.hash for u in used}
    out = []
    for kind in (".fingerprint", "build"):
        base = os.path.join(root, kind)
        for f in os.listdir(base) if os.path.isdir(base) else []:
            if f not in folders and HASH.search(f):
                out.append((kind, os.path.join(base, f)))
    for kind in ("deps", "examples"):
        base = os.path.join(root, kind)
        for f in os.listdir(base) if os.path.isdir(base) else []:
            m = HASH.search(f)
            # (a file with no hash is the program itself, written over by each build; a folder is one the compiler works in,
            # left behind where it was stopped)
            if m.group(1) not in hashes if m else os.path.isdir(os.path.join(base, f)):
                out.append((kind, os.path.join(base, f)))
    base = os.path.join(root, "incremental")
    for f in os.listdir(base) if os.path.isdir(base) else []:
        crate = f.rsplit("-", 1)[0]
        times = [t for t in map(session_time, os.listdir(os.path.join(base, f))) if t]
        begun = max(times, default=0)
        if begun < ended and not any(u.crate() == crate and u.begun - 2 <= begun <= u.done + 2 for u in used):
            out.append(("incremental", os.path.join(base, f)))
    return roots, out


class Held:
    """Cargo's own locks on a profile's folder, all of them, or none: a build holds one for as long as it runs."""

    def __init__(self, root):
        self.files = []
        for n in (".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"):
            p = os.path.join(root, n)
            if os.path.exists(p):
                f = open(p, "r+b")
                try:
                    msvcrt.locking(f.fileno(), msvcrt.LK_NBLCK, 1)
                except OSError:
                    f.close()
                    self.free()
                    raise BlockingIOError(n)
                self.files.append(f)

    def free(self):
        for f in self.files:
            f.seek(0)
            msvcrt.locking(f.fileno(), msvcrt.LK_UNLCK, 1)
            f.close()
        self.files = []


def remove(path):
    def writable(call, p, _):
        os.chmod(p, stat.S_IWRITE)
        call(p)

    if os.path.isdir(path):
        shutil.rmtree(path, onexc=writable) if sys.version_info >= (3, 12) else shutil.rmtree(path, onerror=writable)
    else:
        os.remove(path)


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--go", action="store_true", help="remove what is listed")
    a.add_argument("--hours", type=float, default=24, help="how long before a target's last build its other settings may have been built and still count (24)")
    a.add_argument("--list", action="store_true", help="name every file and folder that goes")
    a = a.parse_args()
    total = left = 0
    have = targets()
    for profile in ("debug", "release"):
        root = os.path.join(UI, "target", profile)
        if not os.path.isdir(os.path.join(root, ".fingerprint")):
            continue
        try:
            held = Held(root)
        except BlockingIOError:
            print(f"target/{profile}: a build is under way; nothing touched")
            continue
        try:
            roots, goes = stale(root, a.hours, have)
            by, stays = sizes(root, goes)
            free = sum(by.values())
            total, left = total + free, left + stays
            print(f"target/{profile}: {free / 2**30:.2f} GB of no current build, {stays / 2**30:.2f} GB stay")
            for kind, n in sorted(by.items(), key=lambda x: -x[1]):
                print(f"  {n / 2**30:6.2f} GB  in {kind}, {sum(k == kind for k, _ in goes)} of {len(os.listdir(os.path.join(root, kind)))}")
            for _, p in goes if a.list else []:
                print(f"  goes: {os.path.relpath(p, UI)}")
            for u in sorted(roots, key=lambda u: -u.done):
                print(f"  stays: {u.name}, built {time.strftime('%m-%d %H:%M', time.localtime(u.done))}")
            for _, p in goes if a.go else []:
                try:
                    remove(p)
                except OSError as e:
                    print(f"  still in use, left: {os.path.relpath(p, UI)} ({e.strerror})")
        finally:
            held.free()
    print(f"{'freed' if a.go else 'would free'} {total / 2**30:.2f} GB, {left / 2**30:.2f} GB stay" + ("" if a.go or not total else "; --go removes it"))


if __name__ == "__main__":
    main()
