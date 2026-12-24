"""What a run's strides on the GPU were (GHL_TRACE): python rate_trace.py RUN.txt [FROM_MS TO_MS]
A second a line: the generations, the strides by length (count and mean ms), the time in strides and between them, the trials."""
import re, sys, collections, statistics
f = sys.argv[1]
lo, hi = (float(sys.argv[2]), float(sys.argv[3])) if len(sys.argv) > 3 else (0, 1e18)
sec = collections.OrderedDict()
note = collections.defaultdict(list)
for l in open(f, encoding="utf-8", errors="replace"):
    m = re.match(r"\s*([0-9.]+) run_for: stride 2\^(\d+)( \(filling\))?: (\d+) generations in ([0-9.]+) ms by \[(\w+)\](, past the deadline)?", l)
    if m:
        t = float(m[1])
        if not lo <= t < hi: continue
        s = sec.setdefault(int(t // 1000), collections.defaultdict(list))
        s[(int(m[2]), bool(m[3]))].append((float(m[5]), int(m[4]), m[6], bool(m[7])))
        continue
    m = re.match(r"\s*([0-9.]+) (trial.*|flight: (?:home|a step).*)", l)
    if m: note[int(float(m[1]) // 1000)].append(m[2][:170])
for k in sorted(set(sec) | set(note)):
    if not lo <= k * 1000 < hi: continue
    s = sec.get(k, {})
    g = sum(x[1] for v in s.values() for x in v)
    t = sum(x[0] for v in s.values() for x in v)
    late = sum(x[3] for v in s.values() for x in v)
    print(f"{k:3} s: {g:7} gens in {sum(len(v) for v in s.values()):5} strides, {t:6.0f} ms in them, {late} past the deadline | " + "  ".join(f"2^{a}{'f' if b else ''}: {len(v)} x {statistics.fmean(x[0] for x in v):.2f}" for (a, b), v in sorted(s.items())))
    for n in note.get(k, [])[:6]: print("        ", n)
