/* The layout audit of a figure whose text may be turned by any angle, with the browser's own fonts:
   every text's ink is its own box (getBBox) carried to the page by its own transform (getScreenCTM),
   so text turned by 45 degrees is tested as the slanted strip it is, not as the square around it.
   One expression that returns JSON (research/tools/audit_oriented.py runs it headless).
   fatal: overlaps (text on text), off (text leaving the canvas), lines (a line through text that has
   no halo). The checks are those of the data-driven-diagram skill's audit_svg.js, for any angle. */
(() => {
  const svg = document.querySelector('svg') || document.documentElement;
  const vb = svg.viewBox.baseVal;
  const inv = svg.getScreenCTM().inverse();
  const page = (m, x, y) => { const p = svg.createSVGPoint(); p.x = x; p.y = y; const q = p.matrixTransform(m).matrixTransform(inv); return [q.x, q.y]; };
  const cut = s => s.length > 48 ? s.slice(0, 45) + '...' : s;
  const texts = [...svg.querySelectorAll('text')].map(t => {
    const b = t.getBBox(), m = t.getScreenCTM();
    // the ink: the box without the room above capitals and below the baseline
    const x0 = b.x + 0.5, x1 = b.x + b.width - 0.5, y0 = b.y + 0.22 * b.height, y1 = b.y + 0.84 * b.height;
    return {s: t.textContent, halo: !!t.getAttribute('paint-order'), poly: [page(m, x0, y0), page(m, x1, y0), page(m, x1, y1), page(m, x0, y1)]};
  });
  const axes = p => p.map((a, i) => { const b = p[(i + 1) % p.length]; const n = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1; return [-(b[1] - a[1]) / n, (b[0] - a[0]) / n]; });
  const depth = (p, q) => {
    let best = Infinity;
    for (const [ax, ay] of axes(p).concat(axes(q))) {
      const a = p.map(([x, y]) => x * ax + y * ay), b = q.map(([x, y]) => x * ax + y * ay);
      best = Math.min(best, Math.min(Math.max(...a), Math.max(...b)) - Math.max(Math.min(...a), Math.min(...b)));
      if (best <= 0) return best;
    }
    return best;
  };
  const at = t => t.poly[0].map(Math.round);
  const out = {texts: texts.length, width: vb.width, height: vb.height, overlaps: [], off: [], lines: []};
  for (let i = 0; i < texts.length; i++) for (let j = i + 1; j < texts.length; j++)
    if (depth(texts[i].poly, texts[j].poly) > 0.5) out.overlaps.push({a: cut(texts[i].s), b: cut(texts[j].s), at: at(texts[i])});
  for (const t of texts) if (t.poly.some(([x, y]) => x < 0 || y < 0 || x > vb.width || y > vb.height)) out.off.push({text: cut(t.s), at: at(t)});
  for (const l of svg.querySelectorAll('line')) {
    const m = l.getScreenCTM();
    const a = page(m, +l.getAttribute('x1'), +l.getAttribute('y1')), b = page(m, +l.getAttribute('x2'), +l.getAttribute('y2'));
    const seg = [a, b, [b[0] + 1e-6, b[1] + 1e-6], [a[0] + 1e-6, a[1] + 1e-6]];
    for (const t of texts) if (!t.halo && depth(seg, t.poly) > 1e-3) out.lines.push({text: cut(t.s), at: at(t)});
  }
  return JSON.stringify(out);
})()
