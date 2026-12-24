/* GHL: a visual that has nothing to show. Copied to ui/mock/vis by ui/tools/mock_vis.py: edit ui/tools/vis/nodata.js.

   One part for every visual and every reason (the kit's .k-nodata; its look is in ui/kit/kit.css). In a visual's room stand
   the instrument, unlit; a line through it that is open in the middle; and between the line's two contacts the words: of what
   kind the reason is, the reason in a few words, the reason as a sentence, and the control that would fill the picture.

   Here is how the three are laid out (V.nodata), what each visual's instrument is without its data (INSTRUMENT), and the page
   of the cases (V.startNodata), whose words and actions mock_vis.py packs: every sentence is one the program says, every
   action one of its key table. */
'use strict';
(() => {
const V = window.V, { el, sv } = V, f1 = v => v.toFixed(1);

// ---- the words, and the room they take -------------------------------------------------------------------------------------
const KIND = { never: 'not with this rule', later: 'not right now', absent: 'not available', coming: 'in progress' };
/* How the words are set, the fullest first; `side`: from a word to the contact beside it; `r`: the contact's ring; `lead`: the
   least of the line outside a contact. What gives way as the room gets less, in this order: the size of the words, the
   instrument, the sentence, the control (where there is none, the kind stands in its place), the line, and where not even the
   few words have room, the kind stands for them. Nothing is cut. */
const SAY = {
  full: { cls: '', side: 22, r: 4, lead: 22, tag: true, why: true, act: true },
  small: { cls: ' is-small', side: 14, r: 3.5, lead: 14, tag: true, why: true, act: true },
  few: { cls: ' is-small', side: 12, r: 3.5, lead: 8, act: true },
  one: { cls: ' is-small', side: 10, r: 3, lead: 6 },
  least: { cls: ' is-least', side: 8, r: 3, lead: 4 },
  bare: { cls: ' is-least', side: 0, r: 0, lead: 0 },
  kind: { cls: ' is-least', side: 8, r: 3, lead: 4, short: true },
};
const ORDER = [['full', true], ['small', true], ['full', false], ['small', false], ['few', false], ['one', false], ['least', false], ['bare', false], ['kind', false]];
const WIDEST = 400, NARROWEST = 120;       // a sentence's line: no longer than is read at a glance, no shorter than holds a few words

function button(act, small) {
  const b = el('span', 'k-btn' + (small ? ' k-small' : ''), null, { title: act.name, 'data-act': act.id });
  b.innerHTML = `<svg class="k-icon" aria-hidden="true"><use href="#i-${act.icon}"/></svg>`;
  b.append(act.label); if (act.key) b.append(el('i', 'k-key', act.key));
  return b;
}
/* A sentence with the name it is about as one piece: a file's in the files' face, a rule's in the words'. */
function sentence(o) {
  if (!o.about) return o.why;
  const [a, b] = o.why.split(o.about), n = el('span', o.file ? 'k-file' : null, null, { style: 'white-space:nowrap', title: o.about, 'data-name': o.about });
  n.textContent = o.about;                                       // digits in a name are the name's, not numbers among words
  return [a, n, b];
}
/* A name longer than the line loses its middle: rules and files of one family differ at either end. The tip has the whole. */
function shorten(p, wide) {
  const n = p.querySelector('[data-name]');
  if (!n || n.offsetWidth <= wide) return;
  const t = n.dataset.name, set = k => { n.textContent = t.slice(0, Math.ceil(k * .55)) + '\u2026' + t.slice(t.length - Math.floor(k * .45)); };
  let lo = 4, hi = t.length;
  while (hi - lo > 1) { const k = lo + hi >> 1; set(k); if (n.offsetWidth <= wide) lo = k; else hi = k; }
  set(lo);
}
function words(o, a) {
  const e = el('div', 'k-say' + a.cls), tag = el('span', 'k-tag', KIND[o.kind]);
  if (a.tag) e.append(tag);
  e.append(e.head = el('b', null, a.short ? KIND[o.kind] : o.head));
  if (a.why && o.why) e.append(el('p', null, sentence(o)));
  if (a.act) { if (o.act) e.append(button(o.act, !!a.cls)); else if (!a.tag) e.append(tag); }
  return e;
}

/* `into`: an element with its size; `o`: {kind, head, why, about, file, act: {id, name, label, icon, key} or null, visual,
   facts}; `about` is the rule or the file (`file`) the sentence names. */
V.nodata = (into, o) => {
  const W = into.clientWidth, H = into.clientHeight, box = el('div', `k-nodata is-${o.kind}`, null, { style: `width:${W}px;height:${H}px` });
  const svg = sv('svg', { width: W, height: H, viewBox: `0 0 ${W} ${H}` }), make = INSTRUMENT[o.visual] || INSTRUMENT.any;
  into.append(box); box.append(svg);
  for (const [name, lit] of ORDER) {
    const a = SAY[name], I = lit ? make(W, H, o.facts || {}) : null;
    if (lit && !I) continue;
    const x0 = I && I.left || 0, x1 = I && I.right || W, y0 = I && I.top || 0, y1 = I && I.bottom || H;
    const out = a.side + 2 * a.r + a.lead + (I ? I.side : 0), room = x1 - x0 - 2 * out, wide = Math.min(WIDEST, room), e = words(o, a), p = e.querySelector('p');
    if (wide <= 0 || (p && wide < NARROWEST)) continue;
    if (p) p.style.maxWidth = wide + 'px';
    box.append(e);
    if (p) shorten(p, wide);
    const B = e.getBoundingClientRect(), w = Math.ceil(B.width - .1), h = Math.ceil(B.height - .1);
    if (w > room + 1 || h > y1 - y0) { e.remove(); continue; }
    /* The words stand in the middle of the picture, and the line runs at the height of the few that say why; through an instrument
       whose wires run together the line keeps its middle, and the words hang on it. Neither goes out of the room. */
    const at = e.head.offsetTop + e.head.offsetHeight / 2, mid = I ? I.mid : H / 2, top = Math.round(Math.max(y0, Math.min(I && I.fans ? mid - at : mid - h / 2, y1 - h)) - .01);
    const y = Math.floor(top + at) + .5, x = Math.round((x0 + x1 - w) / 2), xl = x - a.side - a.r, xr = x0 + x1 - xl;
    e.style.left = x + 'px'; e.style.top = top + 'px';
    const gap = { x0: xl - a.r - (I && I.clear ? 10 : 0), x1: xr + a.r + (I && I.clear ? 10 : 0), y0: top - 12, y1: top + h + 12 };
    const ends = I ? I.draw(svg, { y, xl: xl - a.r - a.lead, xr: xr + a.r + a.lead, gap }) : [0, W];
    if (a.r) line(box, svg, o.kind, y, ends[0], xl, xr, ends[1], a.r);
    box.dataset.say = name + (I ? ' in its instrument' : '');
    return box;
  }
  box.dataset.say = 'nothing fits';
  return box;
};
/* the line: from `x0` to the contact at `xl`, open, and from the contact at `xr` to `x1`; the contacts by the kind */
function line(box, svg, kind, y, x0, xl, xr, x1, r) {
  const turn = kind === 'coming' ? (r > 3.5 ? 8 : 4.5) : r;                    // the spinner is larger than a ring
  svg.append(sv('path', { class: 'k-open', d: `M${f1(x0)},${y}H${xl - turn}M${xr + r},${y}H${f1(x1)}` }));
  if (kind === 'coming') box.append(el('i', 'k-spin' + (r > 3.5 ? ' k-large' : ''), null, { style: `left:${xl}px;top:${y}px` }));
  else svg.append(sv('circle', { class: 'k-open', cx: xl, cy: y, r }));
  svg.append(sv('circle', { class: 'k-open', cx: xr, cy: y, r }));
  // the switch that stands open: its arm, up from the first contact
  if (kind === 'later') { const c = Math.cos(.7), s = Math.sin(.7), n = r > 3.5 ? 15 : r > 3 ? 10 : 6; svg.append(sv('path', { class: 'k-open', d: `M${f1(xl + r * c)},${f1(y - r * s)}L${f1(xl + (r + n) * c)},${f1(y - (r + n) * s)}` })); }
}

// ---- the instruments, unlit --------------------------------------------------------------------------------------------------
/* What a visual's drawing is without its data. A function of the room and of what is known of the rule or the machine; nothing,
   where the room is too small for it. It gives `side`, what it takes at either side of the words; `mid`, the height of its
   middle; `left`, `right`, `top` and `bottom`, where not the whole room is the words'; `fans`, that its wires run together at the line; `clear`,
   that it lies behind the words too and leaves them room; and `draw(svg, {y, xl, xr, gap})`: the line's
   height, where it begins at the left and ends at the right of the words, and the room to be left; it returns where the line
   comes from and where it goes. */
const unlit = (cls, d) => sv('path', { class: 'k-unlit' + (cls ? ' is-' + cls : ''), d }), wires = d => sv('path', { class: 'k-c-link', d });
const label = (x, y, t, anchor) => sv('text', { class: 'k-unlit', x, y, 'text-anchor': anchor || 'start' }, t);
const curve = (xa, ya, xb, yb) => { const m = (xb - xa) / 2; return `M${f1(xa)},${f1(ya)}C${f1(xa + m)},${f1(ya)} ${f1(xb - m)},${f1(yb)} ${f1(xb)},${f1(yb)}`; };
const rect = (x, y, w, h) => `M${f1(x)},${f1(y)}h${f1(w)}v${f1(h)}h${f1(-w)}z`;

const INSTRUMENT = {
  /* The network: at the left a row a bit-plane of the cell and of each neighbour the rule reads, with the word's own bits, which
     are known whatever computes the cells; at the right the rows of the next generation, which are not. Their wires run
     together, and between them is no network. */
  'visrule.word': (W, H, F) => {
    const q = W >= 1700 ? 9 : W >= 1000 ? 4.5 : W >= 640 ? 3 : W >= 520 ? 2 : 0;
    if (!q) return null;
    const n = F.cells.length * F.planes, units = n + .6 * (F.cells.length - 1), hh = q > 5 ? 4.5 : q > 4 ? 2.5 : q > 2 ? 1.5 : 1;
    const pitch = Math.min((H - 4) / units, hh * (q > 5 ? 8 : 3.8)), top = (H - pitch * units) / 2, mat = 32 * q, mx = q > 5 ? 104 : q > 4 ? 66 : q > 2 ? 44 : 38, ox = W - (q > 5 ? 60 : q > 4 ? 22 : 10) - mat;
    if (pitch < 2 * hh + 1) return null;
    const whole = y => Math.round(y - hh) + hh, iy = i => whole(top + pitch * (i + .5 + .6 * (i / F.planes | 0))), oy = k => whole(H / 2 + pitch * 2.6 * (k - (F.planes - 1) / 2)), fan = q > 5 ? 420 : q > 4 ? 130 : q > 2 ? 62 : 36;
    return { side: Math.max(mx + mat, W - ox) + fan, mid: H / 2, fans: true, draw(svg, L) {
      let off = '', on = '', leads = '', ticks = '';
      const row = (x, y, bit) => { for (let i = 0; i < 32; i++) { const d = rect(x + i * q, y - hh, q - 1, 2 * hh); if (bit && bit(i)) on += d; else off += d; } };
      for (let i = 0; i < n; i++) { row(mx, iy(i), F.bit && (b => F.bit(i / F.planes | 0, i % F.planes, b))); leads += curve(mx + mat + q, iy(i), L.xl, L.y); }
      for (let k = 0; k < F.planes; k++) { row(ox, oy(k)); leads += curve(L.xr, L.y, ox - q, oy(k)); }
      F.cells.forEach((name, g) => { const a = iy(g * F.planes) - hh, b = iy((g + 1) * F.planes - 1) + hh; ticks += `M${mx - 5.5},${a + .5}h-3V${b - .5}h3`; svg.append(label(mx - 14, (a + b) / 2 + 3.5, name, 'end')); });
      svg.append(wires(leads), unlit('fill', off), unlit('known', on), unlit('', ticks), label(ox, oy(0) - hh - 8, q > 4 ? 'the cell, next: a row a bit-plane' : 'the cell, next'));
      return [L.xl, L.xr];
    } };
  },
  /* A workgroup's lanes: at the left its window as it is loaded, a bar a lane, four across and eighty down, with the tile's own in
     a frame; at the right the tile it writes back. */
  'viseng.lanes': (W, H, F) => {
    const cap = 16, z = Math.min(10, Math.floor((H - 2 * cap) / F.rows)), lw = W < 560 ? 10 : W < 1700 ? 9 * z - 2 : 84, g = W < 560 ? 1 : 3;
    if (z < 2) return null;
    const ww = F.across * (lw + g) - g, tw = F.tile[0] * (lw + g) - g, wh = F.rows * z - 1, th = F.tile[1] * z - 1, inset = (F.rows - F.tile[1]) / 2, fan = W < 560 ? 36 : W < 1700 ? 96 : 260;
    return { side: ww + fan, mid: H / 2, fans: true, draw(svg, L) {
      const x0 = 4, x1 = W - 4 - tw, y0 = Math.round((H - wh) / 2), y1 = y0 + inset * z; let out = '', own = '', leads = '';
      for (let r = 0; r < F.rows; r++) for (let c = 0; c < F.across; c++) { const mine = r >= inset && r < inset + F.tile[1] && c > 0 && c <= F.tile[0], d = rect(x0 + c * (lw + g), y0 + r * z, lw, Math.max(1, z - 1)); if (mine) own += d; else out += d; }
      for (let r = 0; r < F.tile[1]; r++) for (let c = 0; c < F.tile[0]; c++) own += rect(x1 + c * (lw + g), y1 + r * z, lw, Math.max(1, z - 1));
      const every = z > 2 ? 4 : 8;
      for (let r = every / 2; r < F.rows; r += every) leads += curve(x0 + ww + 5, y0 + r * z, L.xl, L.y);
      for (let r = every / 2; r < F.tile[1]; r += every) leads += curve(L.xr, L.y, x1 - 5, y1 + r * z);
      svg.append(wires(leads), unlit('faint', out), unlit('fill', own), unlit('', rect(x0 + lw + g - 2.5, y1 - 2.5, tw + 5, th + 5) + rect(x1 - 2.5, y1 - 2.5, tw + 5, th + 5)),
        label(x0, y0 - 7, W < 560 ? 'the window' : `the window: ${F.across} × ${F.rows} lanes`), label(x1 + tw, y1 - 9, W < 560 ? 'the tile' : `its tile, ${F.generations} generations on`, 'end'));
      return [L.xl, L.xr];
    } };
  },
  /* A node's entry: at the left the node in its four quarters, whose four IDs are the key; at the right the middle it gives. */
  'vismemo.node': (W, H, F) => {
    const s = 2 * Math.floor(Math.min(H - 34, W < 560 ? 56 : W < 1700 ? 136 : 520) / 2), fan = W < 560 ? 24 : W < 1700 ? 70 : 320;
    if (s < 48) return null;
    return { side: s + fan, mid: H / 2 + 6, fans: true, draw(svg, L) {
      const x0 = .5, y0 = Math.round(H / 2 + 6 - s / 2) + .5, x1 = W - s / 2 - .5, y1 = y0 + s / 4; let leads = '', dots = '';
      for (const [i, j] of [[0, 0], [1, 0], [0, 1], [1, 1]]) { const x = x0 + s * (.25 + .5 * i), y = y0 + s * (.25 + .5 * j); leads += curve(x, y, L.xl, L.y); dots += rect(x - 1.5, y - 1.5, 3, 3); }
      svg.append(unlit('faint', rect(x0, y0, s, s) + rect(x1, y1, s / 2, s / 2)), unlit('', rect(x0, y0, s, s) + `M${x0 + s / 2},${y0}v${s}M${x0},${y0 + s / 2}h${s}` + rect(x1, y1, s / 2, s / 2)),
        wires(leads + `M${f1(L.xr)},${L.y}H${x1}`), unlit('known', dots), label(x0, y0 - 7, W < 560 ? 'the node' : `the node: ${F.side} × ${F.side} cells`), label(x1 + s / 2, y1 - 7, W < 560 ? 'its middle' : `its middle, up to ${F.generations} generations on`, 'end'));
      return [L.xl, L.xr];
    } };
  },
  /* A memo table: its slots, a square a slot, all of them free. */
  'vismemo.table': (W, H) => slots(W, H, W < 560 ? [6, 4] : W < 1700 ? [8, 5] : [12, 9], 3),
  /* (a square a slot, or a window) */
  slots: (W, H, p, s, beside) => {
    const nx = Math.floor((W + p - s) / p), ny = Math.floor((H + p - s) / p), x0 = Math.round((W - nx * p + p - s) / 2), y0 = Math.round((H - ny * p + p - s) / 2);
    return { side: beside * p, mid: H / 2, clear: true, draw(svg, L) {
      let d = '', a = 0, b = W;
      for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) {
        const x = x0 + i * p, y = y0 + j * p;
        if (x + s > L.gap.x0 && x < L.gap.x1 && y + s > L.gap.y0 && y < L.gap.y1) { if (Math.abs(y + s / 2 - L.y) < p) { a = Math.max(a, x < W / 2 ? x : 0); b = Math.min(b, x > W / 2 ? x + s : W); } continue; }
        if (Math.abs(y + s / 2 - L.y) <= s / 2 + 1.5) continue;
        d += rect(x, y, s, s);
      }
      svg.append(unlit('faint', d));
      return [x0, x0 + nx * p - p + s];
    } };
  },
  /* A series along the run: its two axes with their decades, and no line on them. */
  'viseng.strips': (W, H, F) => chart(W, H, F),
  'viseng.events': (W, H, F) => chart(W, H, F),
  'viseng.lengths': (W, H, F) => chart(W, H, F),
  'vismemo.learning': (W, H, F) => chart(W, H, F),
  /* A gate's rows: blocks of 32 cells across, a row a gate. */
  'visrule.rows': (W, H) => {
    if (W < 220 || H < 90) return null;
    const [cell, row] = W < 560 ? [2, 3] : W < 1700 ? [3, 4] : [6, 7], bw = 32 * cell, gap = 22 * cell, n = Math.max(1, Math.floor((W + gap) / (bw + gap))), left = Math.round((W - n * (bw + gap) + gap) / 2);
    return { side: 0, mid: H / 2, clear: true, draw(svg, L) {
      let d = '';
      for (let b = 0; b < n; b++) for (let j = 0; j < Math.floor(H / row); j++) { const y = j * row, m = y + (row - 1) / 2; if (Math.abs(m - L.y) > row / 2 + 1) d += past(left + b * (bw + gap), y, bw, row - 1, L.gap); }
      svg.append(unlit('faint', d)); return [0, W];
    } };
  },
  /* A gate in the cells in view: their picture's frame, and a lattice in it. */
  'visrule.gate': (W, H) => {
    if (W < 220 || H < 90) return null;
    return { side: 0, mid: H / 2, clear: true, draw(svg, L) {
      const every = W < 560 ? 32 : 64, G = L.gap; let grid = '';
      for (let i = 1; i < Math.ceil(W / every); i++) { const x = Math.round(i * every) + .5; grid += x > G.x0 && x < G.x1 ? `M${x},0V${Math.max(0, G.y0)}M${x},${Math.min(H, G.y1)}V${H}` : `M${x},0V${H}`; }
      for (let j = 1; j < Math.ceil(H / every); j++) { const y = Math.round(j * every) + .5; if (Math.abs(y - L.y) > 4) grid += y > G.y0 && y < G.y1 ? `M0,${y}H${G.x0}M${G.x1},${y}H${W}` : `M0,${y}H${W}`; }
      svg.append(sv('path', { class: 'k-c-grid', d: grid }), unlit('', rect(.5, .5, W - 1, H - 1))); return [0, W];
    } };
  },
  /* The network lit by shares: its two ends, with no bits in its rows. */
  'visrule.share': (W, H, F) => INSTRUMENT['visrule.word'](W, H, F),
  /* A rule's table: a column for the cell and for each neighbour the rule reads, and for what a row gives. */
  'visrule.transitions': (W, H, F) => {
    if (W < 300 || H < 150) return null;
    const gap = 6, last = 12, top = 16, n = F.names.length - 1, cw = Math.max(4, (W - last - n * gap) / n);
    return { side: 0, mid: H / 2, clear: true, draw(svg, L) {
      const row = W < 560 ? 3 : W < 1700 ? 4 : 7; let d = '';
      for (let j = 0; j < Math.floor((H - top) / row); j++) { const y = top + j * row; if (Math.abs(y + (row - 1) / 2 - L.y) > row / 2 + 1) for (let k = 0; k <= n; k++) d += past(k * (cw + gap), y, k === n ? last : cw, row - 1, L.gap); }
      svg.append(unlit('faint', d));
      F.names.slice(0, n).forEach((t, k) => svg.append(label(k * (cw + gap), top - 6, t))); svg.append(label(W, top - 6, F.names[n], 'end'));
      return [0, W];
    } };
  },
  /* A step's waves: a bar a level, on a logarithmic scale. */
  'vismemo.waves': (W, H) => {
    if (W < 300 || H < 150) return null;
    return { side: 0, mid: H / 2, clear: true, draw(svg, L) {
      const axis = Math.round(H - 26) + .5; let d = '', t = `M0,${axis}H${W}`;
      for (let y = 2; y + 10 <= axis - 6; y += 18) if (Math.abs(y + 5 - L.y) > 9) d += past(0, y, W, 10, L.gap);
      ['1', '10', '100', '1,000'].forEach((s, k) => { const x = Math.round((W - 1) * k / 3) + .5; t += `M${x},${axis}v4`; svg.append(label(x, axis + 15, s, k ? k === 3 ? 'end' : 'middle' : 'start')); });
      svg.append(unlit('faint', d), unlit('', t)); return [0, W];
    } };
  },
  /* The windows of the floor, side by side. */
  'vismemo.floor': (W, H) => slots(W, H, W < 560 ? [20, 17] : W < 1700 ? [28, 24] : [44, 38], 1),
  /* The races: a line of the run's seconds, and the rows of their list. */
  'viseng.race': (W, H) => {
    if (W < 300 || H < 150) return null;
    return { side: 0, mid: H / 2, clear: true, draw(svg, L) {
      const axis = 22.5, n = Math.min(24, Math.max(4, Math.floor(W / 70))); let d = '', t = `M0,${axis}H${W}`;
      for (let k = 0; k <= n; k++) { const x = Math.round((W - 1) * k / n) + .5; t += `M${x},${axis - 12}v12`; svg.append(label(W * k / n, axis + 14, `${5 * k} s`, k ? k === n ? 'end' : 'middle' : 'start')); }
      for (const [s, a] of [['at', 0], ['held by', .36], ['won by', .76]]) svg.append(sv('text', { class: 'k-tag', x: a * W, y: 55 }, s));
      for (let y = 64; y + 10 <= H; y += 18) if (Math.abs(y + 5 - L.y) > 9) for (const [a, b] of [[0, .16], [.36, .56], [.76, 1]]) d += past(a * W, y, (b - a) * W, 10, L.gap);
      svg.append(unlit('faint', d), unlit('', t)); return [0, W];
    } };
  },
  /* The film's pictures, each named by the power of two it is kept at. */
  'viseng.film': (W, H) => {
    if (W < 300 || H < 150) return null;
    const [pw, gap] = W < 560 ? [88, 8] : W < 1700 ? [150, 12] : [300, 20], ph = Math.round(pw * .68), under = 18, nx = Math.max(1, Math.floor((W + gap) / (pw + gap))), ny = Math.max(1, Math.floor((H + gap) / (ph + under + gap))), left = Math.round((W - nx * (pw + gap) + gap) / 2);
    return { side: 0, mid: H / 2, clear: true, draw(svg, L) {
      const G = L.gap; let d = '', t = '';
      for (let k = 0; k < nx * ny; k++) {
        const x = left + (k % nx) * (pw + gap), y = Math.floor(k / nx) * (ph + under + gap);
        if (x < G.x1 && x + pw > G.x0 && y < G.y1 && y + ph + under > G.y0 || y <= L.y && L.y <= y + ph + under) continue;
        d += rect(x, y, pw, ph); t += rect(x + .5, y + .5, pw - 1, ph - 1); svg.append(sv('text', { class: 'k-unlit', x, y: y + ph + 12 }, V.pow(2, 10 + k, true)));
      }
      svg.append(unlit('faint', d), unlit('', t)); return [0, W];
    } };
  },
  /* The tiles as points, by their live cells across and the strips stepped of each up: the two scales, and under them the roots of
     the tiles stepped and of those asleep, with no fibre to either. */
  'viseng.work': (W, H, F) => {
    const l = 30, r = 12, t = 24, y1 = H - 48, root = H - 16, X = v => l + (W - l - r) * v / F.cells, Y = v => y1 - (y1 - t) * v / F.strips;
    if (W < 200 || y1 - t < 100) return null;
    return { side: 0, mid: (t + y1) / 2, top: t + 6, bottom: y1 - 6, clear: true, draw(svg, L) {
      const G = L.gap, few = y1 - t < 260, ys = few ? [0, F.strips / 2, F.strips] : [0, 1, 2, 3, 4].map(k => k * F.strips / 4), xs = (W < 560 ? [0, 1, 2, 3, 4] : [0, 1, 2, 3, 4, 5, 6, 7, 8]).map((k, _, a) => k * F.cells / (a.length - 1));
      let grid = '', ticks = '', rings = '', dots = '';
      for (const v of ys) {
        const y = Math.round(Y(v)) + .5; if (Math.abs(y - L.y) < 11) continue;           // the line runs there
        grid += y > G.y0 && y < G.y1 ? `M${l - 6},${y}H${Math.max(l - 6, G.x0)}M${Math.min(W - r, G.x1)},${y}H${W - r}` : `M${l - 6},${y}H${W - r}`;
        svg.append(label(l - 10, y + 3, V.n(v), 'end'));
      }
      for (const v of xs) { const x = Math.round(X(v)) + .5; ticks += `M${x},${t - 5}v5`; svg.append(label(x, t - 9, V.n(v), v === F.cells ? 'end' : 'middle')); }
      for (const [name, at] of [['stepped', .3], ['asleep', .76]]) { const x = l + (W - l - r) * at; rings += `M${f1(x - 9)},${root}a9,9 0 1,0 18,0a9,9 0 1,0 -18,0`; dots += rect(x - 1.5, root - 1.5, 3, 3); svg.append(sv('text', { class: 'k-unlit', x: x - 16, y: root + 4, 'text-anchor': 'end', style: 'font-size:12px' }, name)); }
      svg.append(sv('path', { class: 'k-c-grid', d: grid }), unlit('', ticks + rings), unlit('known', dots));
      return [0, W];
    } };
  },
  /* The rectangle selected: the corners of a frame round nothing. */
  'viseng.selection': (W, H) => {
    if (H < 100) return null;
    return { side: 30, mid: H / 2, draw(svg, L) {
      const x0 = 1.5, x1 = W - 1.5, y0 = 1.5, y1 = H - 1.5, c = Math.min(26, H / 8); let d = '', t = '';
      for (const [x, y, i, j] of [[x0, y0, 1, 1], [x1, y0, -1, 1], [x0, y1, 1, -1], [x1, y1, -1, -1]]) d += `M${x + c * i},${y}H${x}V${y + c * j}`;
      const n = Math.max(4, Math.round((W - 2 * c) / 64)), m = Math.max(2, Math.round((H - 2 * c) / 32));
      for (let i = 1; i < n; i++) { const x = Math.round(x0 + (x1 - x0) * i / n) + .5; t += `M${x},${y0}v5M${x},${y1}v-5`; }
      for (let j = 1; j < m; j++) { const y = Math.round(y0 + (y1 - y0) * j / m) + .5; if (Math.abs(y - L.y) > 8) t += `M${x0},${y}h5M${x1},${y}h-5`; }
      const cx = Math.round(W / 2) + .5; if (L.gap.y0 > 34) t += `M${cx},${y0}V${Math.min(L.gap.y0 - 6, 40)}`; if (H - L.gap.y1 > 34) t += `M${cx},${y1}V${Math.max(L.gap.y1 + 6, H - 40)}`;
      svg.append(sv('path', { class: 'k-g-tick', d }), unlit('', t));
      return [x0, x1];
    } };
  },
  /* Any other: the corners of its picture. */
  any: (W, H) => H < 90 ? null : { side: 0, mid: H / 2, draw(svg) {
    const c = 14; let d = '';
    for (const [x, y, i, j] of [[.5, .5, 1, 1], [W - .5, .5, -1, 1], [.5, H - .5, 1, -1], [W - .5, H - .5, -1, -1]]) d += `M${x + c * i},${y}H${x}V${y + c * j}`;
    svg.append(unlit('', d)); return [0, W];
  } },
};
const slots = (W, H, [p, s], beside) => W < 220 || H < 90 ? null : INSTRUMENT.slots(W, H, p, s, beside);
/* a rectangle but for the part of it the words need clear */
function past(x, y, w, h, G) {
  const a = Math.max(x, G.x0), b = Math.min(x + w, G.x1), c = Math.max(y, G.y0), d = Math.min(y + h, G.y1);
  if (a >= b || c >= d) return rect(x, y, w, h);
  return (c > y ? rect(x, y, w, c - y) : '') + (y + h > d ? rect(x, d, w, y + h - d) : '') + (a > x ? rect(x, c, a - x, d - c) : '') + (x + w > b ? rect(b, c, x + w - b, d - c) : '');
}
function chart(W, H, F) {
  if (H < 120 || W < 300) return null;
  const say = v => typeof v === 'string' ? v : V.pow(v[0], v[1], true), long = F.ys.some(v => typeof v === 'string' && v.length > 5);
  const l = long ? 46 : 38, r = 10, t = 16, b = 32, pw = W - l - r, ph = H - t - b, nx = F.xs.length - 1, ny = F.ys.length - 1, X = v => l + pw * v / nx, Y = v => t + ph - ph * v / ny;
  return { side: 0, mid: t + ph / 2, left: l, right: l + pw, top: t + 4, bottom: t + ph - 6, clear: true, draw(svg, L) {
    const G = L.gap; let grid = '', axes = `M${l},${t + ph + .5}H${l + pw}M${l - .5},${t}V${t + ph}`;
    for (let v = 0; v <= nx; v++) { const x = Math.round(X(v)) + .5; axes += `M${x},${t + ph}v4`; grid += x > G.x0 && x < G.x1 ? `M${x},${t}V${Math.max(t, G.y0)}M${x},${Math.min(t + ph, G.y1)}V${t + ph}` : `M${x},${t}V${t + ph}`;
      svg.append(sv('text', { class: 'k-unlit', x, y: t + ph + 15, 'text-anchor': v === nx ? 'end' : v ? 'middle' : 'start' }, say(F.xs[v]))); }
    for (let v = 0; v <= ny; v++) { const y = Math.round(Y(v)) + .5; axes += `M${l - 4},${y}H${l}`; grid += y > G.y0 && y < G.y1 ? `M${l},${y}H${G.x0}M${G.x1},${y}H${l + pw}` : `M${l},${y}H${l + pw}`;
      svg.append(sv('text', { class: 'k-unlit', x: l - 7, y: y + 3.5, 'text-anchor': 'end' }, say(F.ys[v]))); }
    svg.append(sv('path', { class: 'k-c-grid', d: grid }), unlit('', axes), sv('text', { class: 'k-tag', x: l, y: t - 6 }, F.up), sv('text', { class: 'k-tag', x: l + pw, y: H - 3, 'text-anchor': 'end' }, F.across));
    return [l, l + pw];
  } };
}

// ---- the page of the cases ------------------------------------------------------------------------------------------------------
/* `conf.cases`: {key, visual, name, family, mask, w, h, step, title, note, kind, head, why, about, file, act, icon}. A case of `step`
   "main" is the circuit's plate of the main window (ui/tools/mock_main.py); the others are the panels every visual has (V.panel), those
   with an `icon` with that in their head, as the main window has them.
   `conf.views`: which cases a page shows and in what rows: "all"; "steps" and "cases" (#steps, #cases), for a picture of them;
   "embed" (#embed), in a frame of the specification: every panel at one scale, the frame's width, with the callouts of
   `conf.marks`, {key: [[number, the part it is of], ...]}, at the size of the page's own. */
V.startNodata = async conf => {
  const page = document.querySelector('.v-page'), fail = e => { console.error(e); page.prepend(el('pre', 'v-err', String(e && e.stack || e))); };
  const mode = (location.hash.match(/embed|steps|cases|rest/) || ['all'])[0], embed = mode === 'embed', rows = conf.views[mode];
  document.body.dataset.mode = embed ? 'embed' : 'rows';
  try {
    // the words are measured to be laid out: their faces first (`fonts.ready` waits for none that no word has asked for yet)
    await Promise.all(['500 20px Rajdhani', '600 12px Rajdhani', '400 12px "Share Tech Mono"', '400 12px "Cascadia Mono"'].map(f => document.fonts.load(f)));
    await V.load(['e']);
    const F = V.facts(), by = Object.fromEntries(conf.cases.map(c => [c.key, c])), scaled = []; V.steps = []; V.tick = () => {};
    const show = key => {
      const c = by[key], P = c.step === 'main' ? plate(c) : V.panel(Object.assign({}, conf, c), c.step, c.w, c.h);
      P.p.querySelectorAll('.k-lamp').forEach(l => { if (c.icon) l.replaceWith(icon(c.icon)); else l.classList.remove('is-on'); });         // its head's lamp is out
      const foot = P.p.querySelector('.v-foot'); if (foot) foot.remove();                 // no data: none to be of a generation, or to cost anything
      const fit = el('div', 'v-fit', P.p), wrap = el('div', 'v-step', [el('div', 'v-note k-cap', [el('b', null, c.title), el('span', null, c.note)]), fit], { 'data-step': c.key });
      scaled.push({ c, P, fit, wrap }); V.steps.push(Object.assign(P, { wrap, key }));
      return wrap;
    };
    for (const row of rows) page.append(el('div', 'v-line', row.map(k => Array.isArray(k) ? el('div', 'v-pile', k.map(show)) : show(k))));
    for (const { c, P } of scaled) P.say = V.nodata(P.body, Object.assign({ facts: F[c.visual] }, c)).dataset.say;
    if (embed) {
      /* one scale for all but a panel wider than the others together, which is drawn smaller still */
      const wide = r => r.reduce((w, k) => w + (w ? 24 : 0) + (Array.isArray(k) ? Math.max(...k.map(x => by[x].w)) : by[k].w), 0), full = Math.max(...rows.map(wide).filter(w => w < 2000));
      let was = -1;
      const lay = () => {
        const cs = getComputedStyle(page), W = page.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight);
        if (W === was) return; was = W;
        page.style.setProperty('--k', Math.min(1, W / full));
        for (const { c, P, fit } of scaled) {
          const k = Math.min(1, W / Math.max(full, c.w));
          P.p.style.transformOrigin = '0 0'; P.p.style.transform = k < 1 ? `scale(${k})` : ''; fit.style.width = Math.floor(c.w * k) + 'px'; fit.style.height = Math.floor(c.h * k) + 'px';
          fit.querySelectorAll('.cl').forEach(e => e.remove());
          for (const [n, part] of (conf.marks || {})[c.key] || []) { const [x, y] = spot(P.p, part, k); fit.append(el('span', 'cl', null, { style: `left:${Math.round(x)}px;top:${Math.round(y)}px` })); fit.lastChild.textContent = n; }
        }
        if (parent !== window) parent.postMessage({ ghlVisual: 'nodata', height: Math.ceil(page.getBoundingClientRect().height) }, '*');
      };
      lay(); addEventListener('resize', lay); new ResizeObserver(lay).observe(document.documentElement);
      addEventListener('message', e => { if (e.data && e.data.ghlFit) { was = -1; lay(); } });       // the frame's page asks, when its own width changed
    }
    document.body.dataset.ready = '1';
  } catch (e) { fail(e); document.body.dataset.ready = 'error'; }
};
/* where a callout of a part of the drawing stands, beside it and never on it: in the page's pixels, the panel drawn `k` as large */
function spot(p, part, k) {
  const P = p.getBoundingClientRect(), at = q => { const r = p.querySelector(q).getBoundingClientRect(); return [r.left - P.left, r.top - P.top, r.width, r.height]; };
  if (part === 'corner') return [P.width - 26, 6];                                       // a panel too small for one beside its words
  if (part === 'contact') { const [x, y, w] = at(p.querySelector('.k-spin') ? '.k-spin' : 'circle.k-open'); return [x + w / 2 - 7, y - 20]; }
  const [x, y, , h] = at({ instrument: 'text.k-unlit', words: '.k-say>.k-tag', control: '.k-say>.k-btn' }[part]);
  return [x - (part === 'instrument' ? 20 : 24), y + h / 2 - 7];
}
const icon = name => { const e = el('span'); e.innerHTML = `<svg class="k-icon" aria-hidden="true"><use href="#i-${name}"/></svg>`; return e.firstChild; };
/* the plate the circuit has in the main window: its head at 22, 16, the picture under it over the whole plate */
function plate(c) {
  const body = el('div', 'v-body');
  return { body, p: el('div', 'v-panel v-main k-plate k-float k-s2 k-cut-tl k-cut-br k-bar-l k-pane', [el('div', 'k-head v-main-h', [icon(c.icon), c.name]), body], { style: `width:${c.w}px;height:${c.h}px`, 'data-step': c.key }) };
}
/* What is known without the data: the turmite's word at generation 60,000, from the run Events plays (its head stands in it), ten
   states in four planes on von Neumann's neighbourhood; a workgroup's window and tile; a node's side and its step. */
const DEC = ['1', '10', '100', '1,000', [10, 4], [10, 5]];
V.facts = () => {
  const E = V.packs.e, j = E.j, [fx, fy, FW, FH] = j.frame, c0 = E.b.cells0, planes = 32 - Math.clz32(j.states - 1);
  const at = (x, y) => x < fx || y < fy || x >= fx + FW || y >= fy + FH ? 0 : c0[(y - fy) * FW + (x - fx)];
  let hx = 0, hy = 0; for (let i = 0; i < c0.length; i++) if (c0[i] > 1) { hx = i % FW + fx; hy = (i / FW | 0) + fy; }
  const X = Math.floor(hx / 32) * 32, near = [['cell', 0, 0], ['N', 0, -1], ['E', 1, 0], ['S', 0, 1], ['W', -1, 0]];
  return {
    'visrule.word': { planes, cells: near.map(n => n[0]), bit: (g, k, i) => at(X + i + near[g][1], hy + near[g][2]) >> k & 1, word: [X, hy] },
    'viseng.lanes': { across: 4, rows: 80, tile: [2, 48], generations: 16 },
    'vismemo.node': { side: 32, generations: 8 },
    'visrule.share': { planes, cells: near.map(n => n[0]) },
    'visrule.transitions': { names: near.map(n => n[0]).concat('gives') },
    'viseng.strips': { xs: DEC, ys: DEC.slice(0, 5), across: 'generations run', up: 'strips a generation' },
    'viseng.events': { xs: DEC, ys: DEC, across: 'generations run', up: 'cells evaluated a generation' },
    'viseng.lengths': { xs: [10, 12, 14, 16, 18, 20].map(k => [2, k]), ys: ['1 ms', '10 ms', '100 ms', '1 s', '10 s', '100 s'], across: 'generations run', up: 'time' },
    'vismemo.learning': { xs: DEC, ys: ['0 %', '50 %', '100 %'], across: 'generations run', up: 'windows not found in the memo' },
    'viseng.work': { cells: 4096, strips: 16 },
  };
};
})();
