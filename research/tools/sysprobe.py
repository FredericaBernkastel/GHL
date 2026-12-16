"""What bench_ui.py reads of a running program and of the machine, a second at a time, on every system.

    p = sysprobe.Process(popen)   p.sample(): (CPU seconds so far, working set, private bytes, peak
                                  working set) of the program, or None once it has ended
    sysprobe.cpu_times()          (idle seconds, all seconds) of the whole machine, summed over its
                                  processors; None where they cannot be read
    sysprobe.memory()             (total, available) bytes of physical memory; 0 where not known
    sysprobe.GpuProc(pid)         a program's GPU load % (its engines summed) and dedicated memory;
                                  NaN where they cannot be read
    sysprobe.what()               what of this is read here, in words (bench_ui.py check says it)

Where each comes from:

  Windows   GetProcessTimes and K32GetProcessMemoryInfo (working set, its peak, private bytes: the
            commit charge), GetSystemTimes, GlobalMemoryStatusEx (available: free and standby),
            and the performance counters `GPU Engine` and `GPU Process Memory` for the GPU
  Linux     /proc/PID/stat and /proc/PID/status (VmRSS, VmHWM; private bytes: RssAnon and VmSwap),
            /proc/stat, /proc/meminfo (MemAvailable); no GPU per program
  others    (macOS, the BSDs) `ps -o rss=,time=` once a second (private bytes taken as the working
            set, its peak the highest seen), `sysctl hw.memsize` and `vm_stat` (available: free,
            inactive and speculative pages); the machine's CPU and the GPU per program not read

Everything here is the standard library: the harness needs nothing installed.
"""
import ctypes
import os
import re
import shutil
import subprocess
import sys

NAN = float("nan")


def _run(cmd):
    try:
        return subprocess.run(cmd, capture_output=True, text=True, timeout=10).stdout
    except (OSError, subprocess.SubprocessError):
        return ""


if sys.platform == "win32":
    from ctypes import wintypes

    _k32 = ctypes.WinDLL("kernel32", use_last_error=True)

    class _PMC_EX(ctypes.Structure):
        _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD)] + [
            (n, ctypes.c_size_t)
            for n in ("PeakWorkingSetSize", "WorkingSetSize", "QuotaPeakPagedPoolUsage", "QuotaPagedPoolUsage", "QuotaPeakNonPagedPoolUsage",
                      "QuotaNonPagedPoolUsage", "PagefileUsage", "PeakPagefileUsage", "PrivateUsage")
        ]

    class _MemStatus(ctypes.Structure):  # MEMORYSTATUSEX
        _fields_ = [("length", wintypes.DWORD), ("load", wintypes.DWORD), ("total_phys", ctypes.c_uint64), ("avail_phys", ctypes.c_uint64),
                    ("total_page", ctypes.c_uint64), ("avail_page", ctypes.c_uint64), ("total_virtual", ctypes.c_uint64), ("avail_virtual", ctypes.c_uint64),
                    ("avail_extended", ctypes.c_uint64)]

    _k32.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
    _k32.K32GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, ctypes.POINTER(_PMC_EX), wintypes.DWORD]
    _k32.GetSystemTimes.argtypes = [ctypes.POINTER(wintypes.FILETIME)] * 3
    _k32.GlobalMemoryStatusEx.argtypes = [ctypes.POINTER(_MemStatus)]

    def _ft(f):
        return ((f.dwHighDateTime << 32) | f.dwLowDateTime) / 1e7

    class Process:
        """A program started by subprocess.Popen, read through the handle Popen holds."""

        def __init__(self, popen):
            self.handle = int(popen._handle)

        def sample(self):
            c, e, k, u = wintypes.FILETIME(), wintypes.FILETIME(), wintypes.FILETIME(), wintypes.FILETIME()
            m = _PMC_EX()
            m.cb = ctypes.sizeof(_PMC_EX)
            if not _k32.GetProcessTimes(self.handle, ctypes.byref(c), ctypes.byref(e), ctypes.byref(k), ctypes.byref(u)):
                return None
            if not _k32.K32GetProcessMemoryInfo(self.handle, ctypes.byref(m), m.cb):
                return None
            return _ft(k) + _ft(u), m.WorkingSetSize, m.PrivateUsage, m.PeakWorkingSetSize

    def cpu_times():
        i, k, u = wintypes.FILETIME(), wintypes.FILETIME(), wintypes.FILETIME()
        if not _k32.GetSystemTimes(ctypes.byref(i), ctypes.byref(k), ctypes.byref(u)):
            return None
        return _ft(i), _ft(k) + _ft(u)  # kernel time holds the idle time

    def memory():
        m = _MemStatus()
        m.length = ctypes.sizeof(_MemStatus)
        return (m.total_phys, m.avail_phys) if _k32.GlobalMemoryStatusEx(ctypes.byref(m)) else (0, 0)

    class GpuProc:
        """One program's share of the GPU from Windows' counters: its engines' load in % (summed
        over the engines: 3D, compute, copy) and its dedicated memory in bytes. NaN where they are
        not there to read."""

        def __init__(self, pid):
            self.q = None
            try:
                self.pdh = ctypes.WinDLL("pdh")
                q = wintypes.HANDLE()
                if self.pdh.PdhOpenQueryW(None, 0, ctypes.byref(q)) != 0:
                    return
                self.q, self.c = q, []
                for path in (rf"\GPU Engine(pid_{pid}_*)\Utilization Percentage", rf"\GPU Process Memory(pid_{pid}_*)\Dedicated Usage"):
                    c = wintypes.HANDLE()
                    self.c.append(c if self.pdh.PdhAddEnglishCounterW(q, path, 0, ctypes.byref(c)) == 0 else None)
                self.pdh.PdhCollectQueryData(q)
            except OSError:
                self.q = None

        def _sum(self, c):
            if c is None:
                return NAN
            size, count = wintypes.DWORD(0), wintypes.DWORD(0)
            self.pdh.PdhGetFormattedCounterArrayW(c, 0x200, ctypes.byref(size), ctypes.byref(count), None)  # PDH_FMT_DOUBLE
            if size.value == 0:
                return NAN
            buf = ctypes.create_string_buffer(size.value)
            if self.pdh.PdhGetFormattedCounterArrayW(c, 0x200, ctypes.byref(size), ctypes.byref(count), buf) != 0:
                return NAN

            class Item(ctypes.Structure):  # PDH_FMT_COUNTERVALUE_ITEM_W
                _fields_ = [("name", ctypes.c_void_p), ("status", wintypes.DWORD), ("value", ctypes.c_double)]

            items = ctypes.cast(buf, ctypes.POINTER(Item))
            return sum(items[i].value for i in range(count.value) if items[i].status in (0, 1))

        def get(self):
            if not self.q:
                return NAN, NAN
            self.pdh.PdhCollectQueryData(self.q)
            return self._sum(self.c[0]), self._sum(self.c[1])

        def close(self):
            if self.q:
                self.pdh.PdhCloseQuery(self.q)

    def what():
        return "everything: the program's CPU and memory, the machine's CPU and memory, the GPU per program"

else:

    class GpuProc:
        """No GPU per program outside Windows: NaN."""

        def __init__(self, pid):
            pass

        def get(self):
            return NAN, NAN

        def close(self):
            pass

    if os.path.exists("/proc/self/status"):
        _TICK = os.sysconf("SC_CLK_TCK")

        def _kib(text, key):
            m = re.search(rf"^{key}:\s+(\d+)\s+kB", text, re.M)
            return int(m.group(1)) << 10 if m else 0

        class Process:
            """A program, read from /proc."""

            def __init__(self, popen):
                self.pid = popen.pid

            def sample(self):
                try:
                    with open(f"/proc/{self.pid}/stat") as f:
                        stat = f.read()
                    with open(f"/proc/{self.pid}/status") as f:
                        status = f.read()
                except OSError:
                    return None
                # the fields after the command's name, which may hold spaces and parentheses
                rest = stat[stat.rindex(")") + 2:].split()
                if rest[0] == "Z":
                    return None
                cpu = (int(rest[11]) + int(rest[12])) / _TICK  # utime, stime
                return cpu, _kib(status, "VmRSS"), _kib(status, "RssAnon") + _kib(status, "VmSwap"), _kib(status, "VmHWM")

        def cpu_times():
            try:
                with open("/proc/stat") as f:
                    v = [int(x) for x in f.readline().split()[1:]]
            except (OSError, ValueError):
                return None
            # user nice system idle iowait irq softirq steal: idle and iowait are idle
            return (v[3] + v[4]) / _TICK, sum(v[:8]) / _TICK

        def memory():
            try:
                with open("/proc/meminfo") as f:
                    text = f.read()
            except OSError:
                return 0, 0
            return _kib(text, "MemTotal"), _kib(text, "MemAvailable")

        def what():
            return "the program's CPU and memory, the machine's CPU and memory (/proc); not the GPU per program"

    else:

        def _cputime(s):
            """ps's `time`: [[DD-]HH:]MM:SS[.ss]"""
            days, _, s = s.rpartition("-")
            secs = 0.0
            for part in s.split(":"):
                secs = secs * 60 + float(part)
            return secs + (int(days) * 86400 if days else 0)

        class Process:
            """A program, read with ps once a second."""

            def __init__(self, popen):
                self.pid, self.peak = popen.pid, 0

            def sample(self):
                out = _run(["ps", "-o", "rss=,time=", "-p", str(self.pid)]).split()
                if len(out) < 2:
                    return None
                rss = int(out[0]) << 10
                self.peak = max(self.peak, rss)
                return _cputime(out[1]), rss, rss, self.peak

        def cpu_times():
            return None

        def memory():
            total = int(_run(["sysctl", "-n", "hw.memsize"]).strip() or 0) if shutil.which("sysctl") else 0
            text = _run(["vm_stat"]) if shutil.which("vm_stat") else ""
            m = re.search(r"page size of (\d+) bytes", text)
            pages = sum(int(x) for x in re.findall(r"^Pages (?:free|inactive|speculative):\s+(\d+)", text, re.M))
            return total, pages * int(m.group(1)) if m else 0

        def what():
            return "the program's CPU and memory (ps) and the machine's memory (vm_stat); not the machine's CPU, nor the GPU per program"
