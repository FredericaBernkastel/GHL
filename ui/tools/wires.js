/* The wires under a page of settings ([data-wires]), from each switch to what hangs on it ([data-needs], by the switch's [data-name]), with the light that
   runs along them. tools/wires.py says how they are drawn, and where the rows are only the browser knows: this lays them when the page is there. */
(() => {
  const {EDGE, STRONG, DEEP, SINKS, TURN, SPEED, A, B, Y} = __MEASURES__, ON = 3, OFF = 3, NS = "http://www.w3.org/2000/svg";
  const dist = (p, q) => Math.hypot(q[0] - p[0], q[1] - p[1]), length = (w) => w.slice(1).reduce((n, p, i) => n + dist(w[i], p), 0);
  /* the dashes of a wire that comes up to a hole at its end, and at its beginning too where `up`: laid from a hole */
  const dashes = (path, up) => {
    const whole = length(path), way = up ? path : [...path].reverse(), sunk = (d) => STRONG + (DEEP - STRONG) * Math.min(d / SINKS, 1), out = [];
    let along = 0, next = 0;
    for (let i = 1; i < way.length; i++) {
      const [p, q] = [way[i - 1], way[i]], n = dist(p, q);
      if (!n) continue;
      const at = (s) => [p[0] + (q[0] - p[0]) * s / n, p[1] + (q[1] - p[1]) * s / n];
      while (next < along + n - 1e-3) {
        const a = Math.max(next, along) - along, b = Math.min(next + ON, along + n) - along;
        if (b > a) out.push([at(a), at(b), up ? Math.max(sunk(next), sunk(whole - next - ON)) : sunk(next), up ? along + a : whole - along - b]);
        if (next + ON > along + n) break;
        next += ON + OFF;
      }
      along += n;
    }
    return out;
  };
  const lay = (page) => {
    const k = page.getBoundingClientRect().width / page.offsetWidth, o = page.getBoundingClientRect();
    const box = (e) => { const b = e.getBoundingClientRect(); return [(b.left - o.left) / k, (b.top - o.top) / k, b.width / k, b.height / k]; };
    const rows = [...page.querySelectorAll(".k-set")];
    for (const name of new Set(rows.map((r) => r.dataset.needs).filter(Boolean))) {
      const from = rows.find((r) => r.dataset.name === name), own = from && from.querySelector(".k-switch");
      if (!own) continue;
      const live = own.classList.contains("is-on"), ink = live ? "var(--c-hot)" : "var(--k-chrome2)", px = (v) => Math.floor(v) + .5;
      const [cx, cy] = box(own), under = box(from)[1] + box(from)[3], x = px(cx - 17), svg = document.createElementNS(NS, "svg");
      const taps = rows.filter((r) => r.dataset.needs === name).map((r) => {
        const c = r.querySelector(".k-switch, .k-slider"), [l, t] = box(c), sw = c.matches(".k-switch");
        return [sw ? Math.round(l) + A : px(cx - 7), sw ? Math.round(t) + Y : px(t + 10), sw, r.classList.contains("is-dim") ? .4 : live ? 1 : .4];
      });
      const x0 = Math.round(cx) + B, y0 = Math.round(cy) + Y, right = x0 + 21, y = Math.max(px(under - 6), y0 + 2 * TURN);
      const into = (t) => [[x, t[1] - TURN], [x + TURN, t[1]], [t[0] - EDGE, t[1]]], last = taps[taps.length - 1];
      const trunk = [[x0 + EDGE, y0], [right - TURN, y0], [right, y0 + TURN], [right, y - TURN], [right - TURN, y], [x + TURN, y], [x, y + TURN]], down = length(trunk);
      let s = "";
      const wire = (path, up, begins, fade) => {
        for (const [p, q, strong, at] of dashes(path, up)) {
          const d = `M${p.map((v) => v.toFixed(2))}L${q.map((v) => v.toFixed(2))}`;
          s += `<path d="${d}" stroke="${ink}" stroke-opacity="${(strong * fade).toFixed(2)}"/>`;
          if (live) s += `<path class="k-charge" d="${d}" style="--at:${((begins + at) / SPEED).toFixed(3)}s;--k:${(.25 + .75 * Math.min(strong / STRONG, 1)).toFixed(2)}"/>`;
        }
      };
      wire([...trunk, ...into(last)], true, 0, last[3]);
      for (const t of taps.slice(0, -1)) wire(into(t), false, down + t[1] - TURN - (y + TURN), t[3]);
      for (const [hx, hy, sw, fade] of taps)
        if (!sw) s += `<g opacity="${fade}"><circle cx="${hx}" cy="${hy}" r="3" fill="var(--c-bg)" stroke="${ink}"/><path d="M${hx + 2},${hy}H${hx + 3.7}" stroke="var(--c-bg)" stroke-width="3"/><path d="M${hx},${hy}H${cx - 1}" stroke="${ink}"/><circle cx="${hx}" cy="${hy}" r="1.5" fill="${ink}"/></g>`;
      svg.setAttribute("class", "k-wires");
      svg.setAttribute("fill", "none");
      svg.innerHTML = s;
      /* what each switch draws of its own is only what goes nowhere */
      own.classList.add("is-feeding");
      rows.filter((r) => r.dataset.needs === name).forEach((r) => { const e = r.querySelector(".k-switch"); if (e) e.classList.add("is-fed"); });
      page.append(svg);
    }
  };
  document.fonts.ready.then(() => document.querySelectorAll("[data-wires]").forEach(lay));
})();
