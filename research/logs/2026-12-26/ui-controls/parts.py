"""A frame's parts, headless, in several programs in turn: parts.py OUT ROUNDS NAME=EXE@FOLDER ... -- CASE:VAR=VALUE,... ...

An EXE is the tests' program `alone` of a version, run in FOLDER (its `ui`). A CASE is a name and what the test reads from the environment
(`ui/tests/frame_parts.rs`): `settings:SIZE=2560x1440;DO=own.window`. Each program is run once before anything is counted. The display is kept on
and watched; beside each run stands what the rest of the machine took of the processors, and a run with more than BUSY of them is made again,
twice at the most."""
import ctypes, json, os, re, statistics, subprocess, sys, time
from ctypes import wintypes
ROOT = os.path.dirname(os.path.abspath(__file__)).replace("\\", "/").split("/research/")[0]
sys.path.insert(0, ROOT + "/research/tools")
from awake import Keeper
import machine
BUSY = 0.15

k32 = ctypes.WinDLL("kernel32")
class FT(ctypes.Structure):
    _fields_ = [("low", wintypes.DWORD), ("high", wintypes.DWORD)]
    def __int__(self): return (self.high << 32) | self.low
k32.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(FT)] * 4

def machine_times():
    idle, kernel, user = FT(), FT(), FT()
    k32.GetSystemTimes(ctypes.byref(idle), ctypes.byref(kernel), ctypes.byref(user))
    return int(idle), int(kernel) + int(user)      # (the kernel's time has the idle time in it)

def own_times(p):
    made, ended, kernel, user = FT(), FT(), FT(), FT()
    k32.GetProcessTimes(int(p._handle), *(ctypes.byref(x) for x in (made, ended, kernel, user)))
    return int(kernel) + int(user)

def run(cmd, within=180, **k):
    """(exit code, output, the share of all processors that others took meanwhile); ended after `within` seconds."""
    idle, all_ = machine_times()
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, **k)
    try: text = p.communicate(timeout=within)[0]
    except subprocess.TimeoutExpired: p.kill(); text = p.communicate()[0]
    idle2, all2 = machine_times()
    others = 1 - ((idle2 - idle) + own_times(p)) / max(1, all2 - all_)
    return p.returncode, text.decode("utf-8", "replace"), max(0.0, others)

def record(out, kind, ways, settings):
    """What it ran on and of, beside the runs (`research/tools/machine.py`); of the programs their names, not where they lay."""
    name, rec = machine.run_record(out, kind, programs={n: exe for n, exe, *_ in ways}, settings=settings, argv=[kind])
    text = json.dumps(rec, indent=1)
    for _, exe, *_ in ways:
        for way in {exe, os.path.abspath(exe), exe.replace("\\", "/")}:
            text = text.replace(json.dumps(way)[1:-1], os.path.basename(exe))
    open(os.path.join(out, name), "w", encoding="utf-8", newline="\n").write(text)

def read(text):
    """What the test says, as numbers: ms."""
    g = lambda p: float(m[1]) if (m := re.search(p, text)) else float("nan")
    r = {"chrome": g(r"the chrome built: ([\d.]+)"), "chrome90": g(r"nine in ten in ([\d.]+)"), "mean": g(r"([\d.]+) ms a frame, the mean"),
         "draws": g(r"joined into (\d+)"), "parts": {}, "open": (re.search(r"open: \[(.*?)\]", text) or [0, ""])[1],
         "holder": (re.search(r"open: .*; (\w+) holds the state", text) or [0, "nobody"])[1]}
    table = text.split("more in the slowest 5 %", 1)[-1]
    for name, med, p90, p99, mean in re.findall(r"(?m)^(\S.*?)\s+(-?[\d.]+)\s+(-?[\d.]+)\s+(-?[\d.]+)\s+(-?[\d.]+)\s+-?[\d.]+\s*$", table):
        r["parts"][name] = float(med)
        if name == "whole": r["median"], r["p99"] = float(med), float(p99)
    return r

def main():
    a = sys.argv[1:]; cut = a.index("--"); out, rounds, *ways = a[:cut]
    ways = [(n, *w.split("@")) for n, w in (x.split("=", 1) for x in ways)]
    cases = [(c.split(":", 1)[0], dict(v.split("=", 1) for v in c.split(":", 1)[1].split(";") if v)) for c in a[cut + 1:]]
    os.makedirs(out, exist_ok=True)
    keep = Keeper(quiet=True)
    if not keep.ensure_on(): sys.exit("the display does not come on: stopped")
    record(out, "ui-controls-parts", ways, {"rounds": int(rounds), "cases": cases})
    env = lambda e: {**{k: v for k, v in os.environ.items() if k not in ("SIZE", "VIS", "OPEN", "LARGE", "DO")}, "WGPU_BACKEND": "vulkan", **e}
    args = ["frame_parts::", "--ignored", "--nocapture", "--test-threads=1"]
    for n, exe, folder in ways: run([exe, *args], cwd=folder, env=env(cases[0][1]))
    rows, t0 = [], time.time()
    for k in range(int(rounds)):
        for case, e in cases:
            for n, exe, folder in (ways if k % 2 == 0 else ways[::-1]):
                for again in range(3):
                    mark = keep.mark()
                    code, text, others = run([exe, *args], cwd=folder, env=env(e))
                    bad = keep.bad_since(mark)
                    r = read(text)
                    note = f"exit {code}" if code else str(bad) if bad else f"{others:.0%} taken by others" if others > BUSY else ""
                    print(f"{time.time() - t0:5.0f} s  {case:16} {n:7} {k}: chrome {r['chrome']:6.2f}  a frame {r['mean']:.3f} mean, {r.get('median', 0):.3f} median, {r.get('p99', 0):.2f} p99  {r['draws']:.0f} draws  {r['holder']}  others {others:.0%}  {note}", flush=True)
                    open(os.path.join(out, f"{case.replace(' ', '-')}-{n}-{k}.txt"), "w", encoding="utf-8", newline="\n").write(text)
                    if not note or code: break
                rows.append({"case": case, "program": n, "round": k, "others": round(others, 3), "note": note, **r})
    json.dump(rows, open(os.path.join(out, "parts.json"), "w", encoding="utf-8", newline="\n"), indent=1)
    print()
    for case, _ in cases:
        print(f"{case}: median of the rounds (least to most), ms")
        for key in ("mean", "median", "p99", "chrome", "chrome90", "draws"):
            line = f"  {key:34}"
            for n, *_ in ways:
                v = [r[key] for r in rows if r["case"] == case and r["program"] == n and key in r and not r["note"]]
                line += f"  {n} {statistics.median(v):8.3f} ({min(v):.3f} to {max(v):.3f}) of {len(v)}" if v else f"  {n} nothing"
            print(line)
        for part in sorted({p for r in rows if r["case"] == case for p in r["parts"]} - {"whole"}):
            line = f"  {part:34}"
            for n, *_ in ways:
                v = [r["parts"][part] for r in rows if r["case"] == case and r["program"] == n and part in r["parts"] and not r["note"]]
                line += f"  {n} {statistics.median(v):8.4f}" if v else f"  {n} nothing"
            print(line)
    print("the display:", keep.bad_since(0) or "on all the while")


if __name__ == "__main__":
    main()
