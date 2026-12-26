"""The real window of several programs in turn: windows.py OUT ROUNDS SECONDS NAME=EXE ... -- CASE ...

The cases are those of the records before this one: `squares` (2026-12-24/ui-frame/fs_ab.py), `movie` and `movie-alone` (2026-12-23/ui-rate/rate_run.py,
the latter with the readout alone), all in a window as large as the display. Each run takes the settings as shipped. The display is kept on and watched;
beside each run stands what others took of the processors. A run that was not in front all the time, or with the display off, or in which the display
itself held up the pictures (more than one in a hundred waited STALL ms for it, whatever the program did), is made again, twice at the most."""
import json, os, re, statistics, sys, time
from parts import ROOT, record, run
from awake import Keeper
R = ROOT + "/research/hutton32-computer/"
CASES = {
    "squares": ["--settle-at-most", "2", "--size", "2560x1440", R + "misc/squares.rle", "--one", "--zoom-plan", "0:0"],
    "movie": ["--settle-at-most", "4", "--size", "2560x1440", R + "32x32 movie/32x32 movie.mc", "--one", "--zoom-plan", "0:0"],
}
CASES["movie-alone"] = CASES["movie"] + ["--panels", "none"]
STALL = 20.0
KEYS = [("fps", r"\tfps ([\d.]+)", "{:.1f} frames/s"), ("late", r"over 3 ms ([\d.]+)", "{:.1f} % late"), ("work", r"work median ([\d.]+)", "work {:.3f} ms"),
        ("p99", r"work median [\d.]+ ms, p99 ([\d.]+)", "(p99 {:.2f})"), ("worst", r"worst ([\d.]+)", "worst {:.1f} ms"), ("rate", r"generations/s ([\d.e+]+)", "{:.4g} gen/s")]

def main():
    a = sys.argv[1:]; cut = a.index("--"); out, rounds, seconds, *ways = a[:cut]; cases = a[cut + 1:]
    ways = [w.split("=", 1) for w in ways]; os.makedirs(out, exist_ok=True)
    keep = Keeper(quiet=True)
    record(out, "ui-controls-windows", ways, {"rounds": int(rounds), "seconds": float(seconds), "cases": {c: CASES[c] for c in cases}})
    rows, t0 = [], time.time()
    for k in range(int(rounds)):
        for case in cases:
            for n, exe in (ways if k % 2 == 0 else ways[::-1]):
                for again in range(3):
                    if not keep.ensure_on(): sys.exit("the display does not come on: stopped")
                    mark, tag = keep.mark(), os.path.join(out, f"{case}-{n}-{k}")
                    if os.path.exists(tag + ".tsv"): os.remove(tag + ".tsv")
                    code, text, others = run([exe, "--measure", seconds, *CASES[case], "--log", tag + ".tsv"], within=float(seconds) + 90, cwd=ROOT + "/ui")
                    line = open(tag + ".tsv", encoding="utf-8").read() if os.path.exists(tag + ".tsv") else ""
                    open(tag + ".txt", "w", encoding="utf-8", newline="\n").write(text)
                    r = {key: float(m[1]) if (m := re.search(p, line)) else float("nan") for key, p, _ in KEYS}
                    # (the summary's rate is that of the last half second. As in rate_run.py: the seconds the shared-tile kernel held, those of 60 % or more of
                    # its median second; the others are of the start or of a race)
                    each = [(int(f), float(g)) for f, g, h in re.findall(r"ghl-ui: second\t\d+\t[^\n]*?frames (\d+)\tgenerations/s ([\d.e+]+)\tholder ([^\t\n]+)", text) if h == "shared-tile kernel"]
                    if each:
                        each = [x for x in each if x[1] >= 0.6 * statistics.median(g for _, g in each)]
                        r["fps"], r["rate"], r["seconds"] = statistics.fmean(f for f, _ in each), statistics.fmean(g for _, g in each), len(each)
                    front = re.search(r"in front\t([^\n]*)", text)
                    bad = keep.bad_since(mark)
                    held = max((float(x) for x in re.findall(r"(?:present|texture's wait) [\d.]+/([\d.]+)/", text)), default=0.0)
                    note = (f"exit {code}" if code else str(bad) if bad else f"in front: {front[1] if front else 'not said'}" if not front or not front[1].startswith("all")
                            else f"the display stalled, {held:.0f} ms" if held > STALL else "")
                    print(f"{time.time() - t0:5.0f} s  {case:12} {n:7} {k}: " + "  ".join(f.format(r[key]) for key, _, f in KEYS) + f"  others {others:.0%}  {note}", flush=True)
                    if not note: break
                rows.append({"case": case, "program": n, "round": k, "others": round(others, 3), "note": note, **r})
                json.dump(rows, open(os.path.join(out, "windows.json"), "w", encoding="utf-8", newline="\n"), indent=1)
    print()
    for case in cases:
        print(f"{case}: median of the rounds (least to most)")
        for key, _, _ in KEYS:
            line = f"  {key:6}"
            for n, _ in ways:
                v = [r[key] for r in rows if r["case"] == case and r["program"] == n and not r["note"]]
                line += f"  {n} {statistics.median(v):10.4g} ({min(v):.4g} to {max(v):.4g}) of {len(v)}" if v else f"  {n} nothing"
            print(line)

main()
