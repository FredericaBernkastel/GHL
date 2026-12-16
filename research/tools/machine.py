#!/usr/bin/env python3
"""What a measurement ran on and of: the machine, the time, the source.

    python research/tools/machine.py            the record, printed
    machine.run_record(out_dir, kind, ...)      the same written beside a batch's logs

A record holds the time (local with its offset, and UTC), the command line, the source (the
commit checked out, the branch, whether the working tree differs from it, and the tree hash of
the working tree as it stands: the hash a commit of exactly this state has, `git log
--format=%T`), the programs measured (path, size, time, SHA-256), and the machine: processor,
memory modules (size, speed as fitted and as run, slot, part), channels where the firmware
names them, board and firmware, graphics cards and drivers, display mode, system, power plan,
compiler. Nothing that names the owner: no host name, user name or serial number.
"""

import datetime
import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))

_PS = r"""
$ErrorActionPreference = 'SilentlyContinue'
function Day($d) { if ($d) { $d.ToString('yyyy-MM-dd') } else { $null } }
$o = [ordered]@{}
$o.processor = @(Get-CimInstance Win32_Processor | ForEach-Object { [ordered]@{
  name = $_.Name.Trim(); maker = $_.Manufacturer; description = $_.Description; socket = $_.SocketDesignation
  cores = $_.NumberOfCores; threads = $_.NumberOfLogicalProcessors; max_mhz = $_.MaxClockSpeed; now_mhz = $_.CurrentClockSpeed
  l2_kb = $_.L2CacheSize; l3_kb = $_.L3CacheSize } })
$o.memory_modules = @(Get-CimInstance Win32_PhysicalMemory | ForEach-Object { [ordered]@{
  slot = $_.DeviceLocator; bank = $_.BankLabel; bytes = $_.Capacity; speed_mhz = $_.Speed; run_mhz = $_.ConfiguredClockSpeed
  millivolts = $_.ConfiguredVoltage; maker = ('' + $_.Manufacturer).Trim(); part = ('' + $_.PartNumber).Trim()
  smbios_type = $_.SMBIOSMemoryType; form = $_.FormFactor; data_bits = $_.DataWidth; total_bits = $_.TotalWidth } })
$o.memory_slots = @(Get-CimInstance Win32_PhysicalMemoryArray | ForEach-Object { [ordered]@{ slots = $_.MemoryDevices; max_kb = $_.MaxCapacity } })
$o.board = @(Get-CimInstance Win32_BaseBoard | ForEach-Object { [ordered]@{ maker = $_.Manufacturer; product = $_.Product; version = $_.Version } })
$o.firmware = @(Get-CimInstance Win32_BIOS | ForEach-Object { [ordered]@{ maker = $_.Manufacturer; version = $_.SMBIOSBIOSVersion; date = (Day $_.ReleaseDate) } })
$o.system = @(Get-CimInstance Win32_OperatingSystem | ForEach-Object { [ordered]@{
  name = $_.Caption; version = $_.Version; build = $_.BuildNumber; bits = $_.OSArchitecture; memory_kb = $_.TotalVisibleMemorySize } })
$o.graphics = @(Get-CimInstance Win32_VideoController | ForEach-Object { [ordered]@{
  name = $_.Name; processor = $_.VideoProcessor; driver = $_.DriverVersion; driver_date = (Day $_.DriverDate)
  width = $_.CurrentHorizontalResolution; height = $_.CurrentVerticalResolution; hz = $_.CurrentRefreshRate; bits = $_.CurrentBitsPerPixel } })
$o.page_file = @(Get-CimInstance Win32_PageFileUsage | ForEach-Object { [ordered]@{ mb = $_.AllocatedBaseSize; in_use_mb = $_.CurrentUsage } })
$o | ConvertTo-Json -Depth 5 -Compress
"""

_SMBIOS_MEMORY = {20: "DDR", 21: "DDR2", 24: "DDR3", 26: "DDR4", 34: "DDR5", 27: "LPDDR", 28: "LPDDR2", 29: "LPDDR3", 30: "LPDDR4", 35: "LPDDR5"}
_NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def _run(cmd, cwd=None, env=None, timeout=60, strip=True):
    """The command's standard output as text, None when it cannot be had."""
    try:
        p = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, timeout=timeout, creationflags=_NO_WINDOW)
    except (OSError, subprocess.SubprocessError):
        return None
    if p.returncode != 0:
        return None
    out = p.stdout.decode("utf-8", "replace")
    return out.strip() if strip else out


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for part in iter(lambda: f.read(1 << 20), b""):
            h.update(part)
    return h.hexdigest()


def program(path):
    """A program measured: where it is, its size, when it was built, its SHA-256."""
    if not path or not os.path.isfile(path):
        return {"path": path, "missing": True}
    st = os.stat(path)
    return {"path": os.path.abspath(path), "bytes": st.st_size, "modified": _iso(st.st_mtime), "sha256": sha256(path)}


def _iso(unix):
    return datetime.datetime.fromtimestamp(unix).astimezone().isoformat(timespec="seconds")


def now():
    t = time.time()
    return {"unix": round(t, 3), "local": _iso(t), "utc": datetime.datetime.fromtimestamp(t, datetime.timezone.utc).isoformat(timespec="seconds")}


def source(root=ROOT):
    """The commit checked out and how the working tree stands to it."""
    git = shutil.which("git")
    if not git or _run([git, "rev-parse", "--git-dir"], cwd=root) is None:
        return {"git": False}
    out = {"commit": _run([git, "rev-parse", "HEAD"], cwd=root), "branch": _run([git, "rev-parse", "--abbrev-ref", "HEAD"], cwd=root),
           "commit_time": _run([git, "log", "-1", "--format=%cI"], cwd=root), "commit_subject": _run([git, "log", "-1", "--format=%s"], cwd=root),
           "commit_tree": _run([git, "log", "-1", "--format=%T"], cwd=root)}
    status = _run([git, "status", "--porcelain"], cwd=root, strip=False) or ""
    lines = [l for l in status.splitlines() if l.strip()]
    out["changed_files"] = sum(1 for l in lines if not l.startswith("??"))
    out["untracked_files"] = sum(1 for l in lines if l.startswith("??"))
    out["dirty"] = bool(lines)
    # the tree of the working tree as it stands (tracked and untracked, ignored files left out),
    # written with an index of its own: the checkout's index and its refs are not touched
    gitdir = _run([git, "rev-parse", "--absolute-git-dir"], cwd=root)
    tree = None
    if gitdir:
        tmp = tempfile.NamedTemporaryFile(prefix="bench-index-", delete=False)
        tmp.close()
        try:
            real = os.path.join(gitdir, "index")
            if os.path.exists(real):
                shutil.copyfile(real, tmp.name)
            env = dict(os.environ, GIT_INDEX_FILE=tmp.name)
            if _run([git, "add", "-A"], cwd=root, env=env, timeout=300) is not None:
                tree = _run([git, "write-tree"], cwd=root, env=env)
        finally:
            for p in (tmp.name, tmp.name + ".lock"):
                if os.path.exists(p):
                    os.remove(p)
    out["working_tree"] = tree
    out["working_tree_is_commit"] = bool(tree) and tree == out["commit_tree"]
    out["changed"] = [l[3:] for l in lines][:200]
    return out


def _channels(modules):
    """Channels in use where the firmware names them in a slot's label (`ChannelA-DIMM0`,
    `DIMM_A2`)."""
    seen = set()
    for m in modules:
        for field in (m.get("slot"), m.get("bank")):
            hit = re.search(r"channel\s*([a-h0-9])", field or "", re.I) or re.search(r"dimm[ _-]?([a-h])\d", field or "", re.I)
            if hit:
                seen.add(hit.group(1).upper())
                break
    return sorted(seen)


def _cpu_name():
    """The processor's name where the system says it without PowerShell (Linux, macOS)."""
    try:
        with open("/proc/cpuinfo", encoding="utf-8", errors="replace") as f:
            hit = re.search(r"^model name\s*:\s*(.+)$", f.read(), re.M)
            if hit:
                return hit.group(1).strip()
    except OSError:
        pass
    return _run(["sysctl", "-n", "machdep.cpu.brand_string"]) or platform.processor() or "?"


def hardware():
    info = {"python": platform.python_version(), "platform": platform.platform()}
    if os.name != "nt":
        # what every system says (PowerShell's CIM below is Windows'): the processor, the memory
        import sysprobe
        info["processor"] = [{"name": _cpu_name(), "threads": os.cpu_count()}]
        info["memory"] = {"bytes": sysprobe.memory()[0]}
        info["system"] = [{"name": platform.platform()}]
    ps = shutil.which("powershell") or shutil.which("pwsh")
    raw = _run([ps, "-NoProfile", "-NonInteractive", "-Command", _PS], timeout=120) if ps else None
    try:
        info.update(json.loads(raw) if raw else {})
    except ValueError:
        info["hardware_error"] = (raw or "")[:400]
    mods = info.get("memory_modules") or []
    for m in mods:
        m["kind"] = _SMBIOS_MEMORY.get(m.get("smbios_type"), "")
    if mods:
        chans = _channels(mods)
        slots = sum(s.get("slots") or 0 for s in info.get("memory_slots") or [])
        info["memory"] = {
            "bytes": sum(int(m.get("bytes") or 0) for m in mods), "modules": len(mods), "slots": slots or None,
            "kind": "/".join(sorted({m["kind"] for m in mods if m["kind"]})), "run_mhz": sorted({m.get("run_mhz") for m in mods if m.get("run_mhz")}),
            "speed_mhz": sorted({m.get("speed_mhz") for m in mods if m.get("speed_mhz")}),
            # (the firmware's slot labels; where they name no channel, the count is not known from here)
            "channels": len(chans) if chans else None, "channel_names": chans,
        }
    smi = shutil.which("nvidia-smi")
    if smi:
        fields = ["name", "driver_version", "vbios_version", "memory.total", "pcie.link.gen.current", "pcie.link.gen.max", "pcie.link.width.current",
                  "pcie.link.width.max", "power.limit", "clocks.max.graphics", "clocks.max.memory"]
        got = _run([smi, "--query-gpu=" + ",".join(fields), "--format=csv,noheader"], timeout=30)
        if got:
            info["nvidia"] = [dict(zip(fields, (x.strip() for x in line.split(",")))) for line in got.splitlines() if line.strip()]
    plan = _run(["powercfg", "/getactivescheme"])
    if plan:
        hit = re.search(r"\(([^)]*)\)\s*$", plan)
        info["power_plan"] = hit.group(1) if hit else plan
    for tool in ("rustc", "cargo"):
        exe = shutil.which(tool)
        if exe:
            info[tool] = _run([exe, "-V"])
    return info


def describe(programs=None, root=ROOT):
    """The whole record: time, source, programs, machine."""
    return {"time": now(), "source": source(root), "programs": {k: program(v) for k, v in (programs or {}).items()}, "machine": hardware()}


def run_record(out_dir, kind, programs=None, settings=None, argv=None):
    """Write the record of one batch beside its logs (`run-<kind>-<time>.json`, one a batch: a
    directory filled by several batches keeps each one's) and return (file name, record)."""
    rec = {"kind": kind, "command": list(sys.argv if argv is None else argv), "settings": settings or {}}
    rec.update(describe(programs))
    name = f"run-{kind}-{time.strftime('%Y%m%d-%H%M%S')}.json"
    os.makedirs(out_dir, exist_ok=True)
    with open(os.path.join(out_dir, name), "w", encoding="utf-8") as f:
        json.dump(rec, f, indent=1)
    return name, rec


def line(rec):
    """The record in a line or two, for a batch's first lines and a report's head."""
    m, s = rec.get("machine", {}), rec.get("source", {})
    cpu = (m.get("processor") or [{}])[0]
    mem = m.get("memory") or {}
    gpus = [g.get("name", "") for g in m.get("nvidia") or []] or [g.get("name", "") for g in m.get("graphics") or []]
    chan = f", {mem['channels']} channels" if mem.get("channels") else ""
    run = "/".join(str(x) for x in mem.get("run_mhz") or []) or "?"
    src = (s.get("commit") or "no commit")[:12] + (f" + changes (tree {(s.get('working_tree') or '?')[:12]})" if s.get("dirty") else "")
    return (f"{rec.get('time', {}).get('local', '')}; source {src}; {cpu.get('name', '?')} ({cpu.get('cores', '?')} cores, {cpu.get('threads', '?')} threads); "
            f"{mem.get('bytes', 0) / 2**30:.0f} GB {mem.get('kind', '')} in {mem.get('modules', '?')} modules at {run} MHz{chan}; {', '.join(gpus) or 'no graphics card named'}; "
            f"{(m.get('system') or [{}])[0].get('name', m.get('platform', ''))}")


if __name__ == "__main__":
    r = describe()
    print(line(r))
    print(json.dumps(r, indent=1))
