/* The rule, and the pictures that run it. No picture is a film: each steps its cells by the netlist of Hutton32b that
   GHL carries, and build.py holds this against GHL's own runs of the same circuits, state by state.

   Source: logic-synthesis/docs/plan/src/pictures.js and circuits.txt; build.py beside them makes the page. */
(() => {
'use strict';
/* ---- the rule: the netlist of Hutton32b as GHL carries it, evaluated for 32 cells at once in the bits of a word ---- */
const ruleOf = text => {
  const OPS = { AND: 0, OR: 1, XOR: 2, NOT: 3 }, at = new Map(), code = [], outs = [];
  for (const line of text.split('\n')) {
    const f = line.trim().split(/\s+/);
    if (f[0] === 'INPUT') for (const v of f.slice(1)) at.set(v, at.size);
    else if (f[0] === 'OUTPUT') outs.push(at.get(f[2]));
    else if (f[1] === '=') { code.push(OPS[f[2]], at.get(f[3]), at.get(f[4] ?? f[3])); at.set(f[0], at.size); }
  }
  const inputs = at.size - code.length / 3, v = new Int32Array(at.size), gates = Int32Array.from(code);
  return { inputs, gates: code.length / 3, v, outs, run() {
    for (let k = 0, n = inputs; k < gates.length; k += 3, n++) { const a = v[gates[k + 1]], b = v[gates[k + 2]], op = gates[k]; v[n] = op === 0 ? a & b : op === 1 ? a | b : op === 2 ? a ^ b : ~a; }
  } };
};
/* a rectangle of cells with nothing but ground about it */
class World {
  constructor(rule, w, h, cells) {
    Object.assign(this, { rule, w, h, t: 0, s: new Uint8Array(w * h + 1), next: new Uint8Array(w * h + 1) });      // the last cell is the ground outside
    if (cells) this.s.set(cells);
    const out = w * h, c = (x, y) => x < 0 || y < 0 || x >= w || y >= h ? out : y * w + x;
    this.read = [[0, 0], [0, -1], [1, 0], [0, 1], [-1, 0]].map(([dx, dy]) => Int32Array.from({ length: w * h }, (_, i) => c(i % w + dx, Math.floor(i / w) + dy)));   // itself, north, east, south, west
  }
  get(x, y) { return this.s[y * this.w + x]; }
  set(x, y, state) { this.s[y * this.w + x] = state; }
  step() {
    const { rule, s, next, read } = this, { v, outs, inputs } = rule, size = this.w * this.h, bits = inputs / 5;
    for (let k = 0; k < size; k += 32) {
      const m = Math.min(32, size - k);
      v.fill(0, 0, inputs);
      for (let r = 0; r < 5; r++) { const from = read[r], base = r * bits; for (let j = 0; j < m; j++) { const state = s[from[k + j]]; for (let b = 0; b < bits; b++) if (state >> b & 1) v[base + b] |= 1 << j; } }
      rule.run();
      for (let j = 0; j < m; j++) { let state = 0; for (let b = 0; b < bits; b++) state |= (v[outs[b]] >>> j & 1) << b; next[k + j] = state; }
    }
    this.s = next; this.next = s; this.s[size] = 0; this.t++;
  }
}
/* the stream and the digest of circuits.py, by which this evaluator is held to GHL's runs */
const streamBit = (k, t) => { let x = (Math.imul(t + 1, 2654435761) + (k + 1) * 40503) >>> 0; x = (x ^ x >>> 15) >>> 0; return (Math.imul(x, 2246822519) >>> 28) & 1; };
const circuitsOf = text => {
  const all = new Map(); let c = null;
  for (const line of text.split('\n')) {
    const f = line.trim().split(/\s+/);
    if (f[0] === 'circuit') all.set(f[1], c = { id: f[1], w: +f[2], h: +f[3], ins: [], outs: [], cells: [] });
    else if (f[0] === 'in') c.ins.push({ name: f[1], x: +f[2], y: +f[3] });
    else if (f[0] === 'out') c.outs.push({ name: f[1], x: +f[2], y: +f[3] });
    else if (f[0] === 'row') c.cells.push(...[...f[1]].map(ch => parseInt(ch, 32)));
    else if (f[0] === 'ghl') c.ghl = { n: +f[1], digest: f[2] };
  }
  return all;
};
const asGhl = (rule, c) => {
  const w = new World(rule, c.w, c.h, c.cells), drive = t => c.ins.forEach((p, k) => { if (t < c.ghl.n && streamBit(k, t)) w.set(p.x, p.y, 13); });
  let h = 0x811c9dc5;
  drive(0);
  for (let t = 1; t <= c.ghl.n; t++) { w.step(); drive(t); for (let i = 0; i < c.w * c.h; i++) h = Math.imul(h ^ w.s[i], 0x01000193) >>> 0; }
  return h.toString(16).padStart(8, '0') === c.ghl.digest;
};

/* ---- pictures that run: the circuits of circuits.txt under the rule above ---- */
const rule = ruleOf(document.getElementById('guide-rule').textContent), circuits = circuitsOf(document.getElementById('guide-circuits').textContent);
const still = matchMedia('(prefers-reduced-motion:reduce)').matches;
const lit = s => s >= 13 && s <= 16 || s >= 21 && s <= 24, isArrow = s => s >= 9 && s <= 24;
const EAST_ON = 13;
const worldOf = (id, warm = 0) => { const c = circuits.get(id), w = new World(rule, c.w, c.h, c.cells); for (let k = 0; k < warm; k++) w.step(); w.t = 0; return w; };
const colours = () => { const s = getComputedStyle(document.documentElement), v = n => s.getPropertyValue('--' + n).trim(); const three = n => [v(n), v(n + '-l'), v(n + '-t')], soft = v('on') !== v('on-l'); return { wire: v('rm-blue'), arrow: v('rm-blue-l'), on: three('on'), conf: v('rm-purple'), ring: v('rm-purple-l'), held: three('held'), stray: three('stray'), soft, wheel: h => soft ? [`hsl(${h} 74% 84%)`, `hsl(${h} 40% 60%)`, `hsl(${h} 42% 32%)`] : [`hsl(${h} 58% 52%)`, `hsl(${h} 58% 52%)`, v('surface')], paper: v('surface'), line: v('line'), fg: v('fg'), muted: v('muted'), front: v('rm-green-l'), font: getComputedStyle(document.body).fontFamily }; };

/* a cell that is excited: its ground, a line around it where the theme has one, and in three tones what is drawn on it */
const lined = (g, line, x, y, s, r) => { g.beginPath(); g.roundRect(x, y, s, s, r); g.strokeStyle = line; g.lineWidth = s > 16 ? 1.3 : 1; g.stroke(); };
/* a world on a canvas, without its ring of ground; `tint` may give a pulse tones of its own */
const drawWorld = (g, w, c, ox, oy, k, tint) => {
  const W = (w.w - 2) * c, H = (w.h - 2) * c;
  g.fillStyle = k.paper; g.fillRect(ox, oy, W, H);
  g.strokeStyle = k.line; g.lineWidth = .6; g.beginPath();
  for (let x = 0; x <= w.w - 2; x++) { g.moveTo(ox + x * c, oy); g.lineTo(ox + x * c, oy + H); }
  for (let y = 0; y <= w.h - 2; y++) { g.moveTo(ox, oy + y * c); g.lineTo(ox + W, oy + y * c); }
  g.stroke();
  for (let y = 1; y < w.h - 1; y++) for (let x = 1; x < w.w - 1; x++) {
    const s = w.get(x, y); if (!s) continue;
    const px = ox + (x - 1) * c, py = oy + (y - 1) * c, mx = px + c / 2, my = py + c / 2, r = c * .24;
    g.beginPath(); g.roundRect(px + .8, py + .8, c - 1.6, c - 1.6, c * .16);
    if (isArrow(s)) {
      const on = lit(s), d = (s - 9) % 4;
      const [f, l, m] = on ? (tint && tint(x, y)) || k.on : [k.wire, k.wire, k.arrow];
      g.fillStyle = f; g.fill(); if (l !== f) lined(g, l, px + 1.4, py + 1.4, c - 2.8, c * .14);
      g.save(); g.translate(mx, my); g.rotate([0, -Math.PI / 2, Math.PI, Math.PI / 2][d]);
      g.beginPath(); g.moveTo(-r * .8, -r); g.lineTo(r, 0); g.lineTo(-r * .8, r); g.closePath(); g.fillStyle = m; g.fill(); g.restore();
    } else if (s >= 25) {
      const [f, l, m] = s > 25 ? k.held : [k.conf, k.conf, k.ring];
      g.fillStyle = f; g.fill(); if (l !== f) lined(g, l, px + 1.4, py + 1.4, c - 2.8, c * .14);
      g.beginPath(); g.arc(mx, my, c * .24, 0, 2 * Math.PI); g.strokeStyle = m; g.lineWidth = Math.max(1.2, c * .1); g.stroke();
      if (s >= 29) { g.beginPath(); g.moveTo(mx - c * .3, my); g.lineTo(mx + c * .3, my); g.moveTo(mx, my - c * .3); g.lineTo(mx, my + c * .3); g.stroke(); }
    } else { g.fillStyle = k.line; g.fill(); }
  }
};
const write = (g, k, s, x, y, { size = 12, weight = 400, fill = k.muted, align = 'left' } = {}) => { g.font = `${weight} ${size}px ${k.font}`; g.fillStyle = fill; g.textAlign = align; g.textBaseline = 'middle'; g.fillText(s, x, y); };
/* the last n generations of a cell, a square each, the newest at the right */
const SQ = 8;
const bit = (g, x, y, [f, l]) => { g.fillStyle = f; g.fillRect(x, y, SQ, SQ); if (l !== f) { g.strokeStyle = l; g.lineWidth = 1; g.strokeRect(x + .5, y + .5, SQ - 1, SQ - 1); } };
const strip = (g, k, y, name, bits, x0, n) => {
  write(g, k, name, x0 - 8, y + SQ / 2, { align: 'right', fill: k.fg });
  const from = Math.max(0, bits.length - n);
  for (let j = 0; j < n; j++) { const b = bits[from + j]; g.globalAlpha = b ? 1 : from + j < bits.length ? .85 : .35; bit(g, x0 + j * (SQ + 1.5), y, b ? k.on : [k.line, k.line]); }
  g.globalAlpha = 1;
};

/* a canvas with a clock that stands still while nobody looks */
const player = (host, { label, size, draw, tick, rate, note, buttons = [] }) => {
  const canvas = document.createElement('canvas'), g = canvas.getContext('2d'), run = document.createElement('div'), foot = document.createElement('p');
  canvas.setAttribute('role', 'img'); canvas.setAttribute('aria-label', label);
  run.className = 'run'; foot.className = 'note'; foot.innerHTML = note;
  let going = !still, seen = false, asleep = true, last = 0, due = 0, W = 0, H = 0;
  const paint = () => { g.clearRect(0, 0, W, H); draw(g, colours(), W, H); };
  const fit = () => { const w = Math.floor(host.clientWidth); if (w < 60) return; [W, H] = size(w); const d = Math.min(3, devicePixelRatio || 1); canvas.width = Math.round(W * d); canvas.height = Math.round(H * d); canvas.style.width = W + 'px'; canvas.style.height = H + 'px'; g.setTransform(d, 0, 0, d, 0, 0); paint(); };
  const frame = now => {
    if (!going || !seen) { asleep = true; return; }
    if (last) due += Math.min(.25, (now - last) / 1000) * rate;
    last = now;
    if (due >= 1) { while (due >= 1) { tick(); due--; } paint(); }
    requestAnimationFrame(frame);
  };
  const wake = () => { if (asleep && going && seen) { asleep = false; last = 0; requestAnimationFrame(frame); } };
  const button = (text, act) => { const b = document.createElement('button'); b.type = 'button'; b.className = 'btn'; b.textContent = text; b.addEventListener('click', () => { act(b); paint(); }); run.append(b); return b; };
  for (const [text, act] of buttons) button(text, act);
  const go = button(going ? 'pause' : 'run', () => { going = !going; go.textContent = going ? 'pause' : 'run'; wake(); });
  button('one generation', () => { going = false; go.textContent = 'run'; tick(); });
  host.append(canvas, run, foot);
  new IntersectionObserver(es => { seen = es[es.length - 1].isIntersecting; wake(); }).observe(canvas);
  new ResizeObserver(fit).observe(host);
  matchMedia('(prefers-color-scheme:dark)').addEventListener('change', paint); addEventListener('theme', paint);
  return { canvas, run, foot, paint, fit, start() { going = true; go.textContent = 'pause'; wake(); } };
};
const cellIn = (e, canvas, c, ox = 0, oy = 0) => { const r = canvas.getBoundingClientRect(); return [Math.floor((e.clientX - r.left - ox) / c) + 1, Math.floor((e.clientY - r.top - oy) / c) + 1]; };
const press = (list, on) => list.forEach((b, k) => b.setAttribute('aria-pressed', k === on));
const REAL = 'The rule\'s own 317 gates run here.';

const DEMOS = {
  /* a wire: what goes in comes out, so many generations later */
  wire(host) {
    const c = circuits.get('wire'), [p] = c.ins, [q] = c.outs, long = c.cells.filter(isArrow).length - 1;
    let w = worldOf('wire'), queue = [1, 0, 1, 1], stream = false, size = 16; const log = [[], []];
    const feed = () => { if (queue.length ? queue.shift() : stream && Math.random() < .5) w.set(p.x, p.y, EAST_ON); log[0].push(lit(w.get(p.x, p.y))); log[1].push(lit(w.get(q.x, q.y))); if (log[0].length > 400) for (const l of log) l.splice(0, 200); };
    feed();
    const x0 = 74, at = player(host, { label: 'A wire of cells that carries pulses', rate: 9, tick() { w.step(); feed(); }, note: `${REAL} Click a cell of the wire to excite it. The last cell shows what the first one showed ${long} generations before.`,
      size(a) { size = Math.min(26, Math.floor(a / (c.w - 2))); return [Math.min(a, Math.max((c.w - 2) * size, 480)), (c.h - 2) * size + 44]; },
      draw(g, k, W) { drawWorld(g, w, size, 0, 0, k); const n = Math.floor((W - x0) / (SQ + 1.5)), y = (c.h - 2) * size + 12; strip(g, k, y, 'first cell', log[0], x0, n); strip(g, k, y + 16, 'last cell', log[1], x0, n); },
      buttons: [['send 1', () => queue.push(1)], ['send 1 0 1 1', () => queue.push(1, 0, 1, 1)], ['a bit in every generation', b => { stream = !stream; b.setAttribute('aria-pressed', stream); }]] });
    at.canvas.style.cursor = 'pointer';
    at.canvas.addEventListener('click', e => { const [x, y] = cellIn(e, at.canvas, size); if (x < 1 || y < 1 || x > c.w - 2 || y > c.h - 2) return; const s = w.get(x, y); if (isArrow(s)) { w.set(x, y, lit(s) ? s - 4 : s + 4); at.paint(); } });
  },

  /* three gates of the sheet under one pair of streams, each output moved by the gate's latency */
  gates(host) {
    const gates = [['gate-or', 'OR', 3], ['gate-and', 'AND', 4], ['gate-xnor', 'XNOR', 4]].map(([id, name, late]) => ({ id, name, late, c: circuits.get(id) })), N = 8, words = [[0, 0, 1, 1, 0, 1, 0, 1], [0, 1, 0, 1, 0, 0, 1, 1]];
    let t = 0, size = 12; const gap = 2;
    const feed = () => { for (const x of gates) x.c.ins.forEach((p, k) => { if (words[k][t % N]) x.w.set(p.x, p.y, EAST_ON); }); };
    for (const x of gates) { x.w = worldOf(x.id); x.y = Array(N).fill(null); }
    feed();
    const table = document.createElement('table'); table.className = 'bits';
    const show = () => { table.innerHTML = [...words.map((l, k) => `<tr><th>${'AB'[k]}</th>${l.map((b, j) => `<td class="${j === t % N ? 'now' : ''}"><button type="button" class="${b ? 'on' : ''}" data-k="${k}" data-j="${j}" aria-label="bit ${j} of ${'AB'[k]}: ${b}">${b}</button></td>`).join('')}</tr>`), ...gates.map(x => `<tr><th>${x.name}, ${x.late} later</th>${x.y.map((b, j) => `<td class="${j === ((t - x.late) % N + N) % N ? 'now' : ''}"><span class="${b ? 'on' : ''}">${b === null ? '' : +b}</span></td>`).join('')}</tr>`)].join(''); };
    const at = player(host, { label: 'Three gates: OR, AND and XNOR', rate: 5, note: `${REAL} The gates are those of the sheet. Click a bit of A or B to change it; eight bits go round and round.`,
      tick() { t++; for (const x of gates) { x.w.step(); if (t >= x.late) x.y[(t - x.late) % N] = lit(x.w.get(x.c.outs[0].x, x.c.outs[0].y)); } feed(); show(); },
      size(a) { size = Math.min(20, Math.floor(a / (3 * 18 + 2 * gap))); return [(3 * 18 + 2 * gap) * size, 5 * size + 18]; },
      draw(g, k) { gates.forEach((x, n) => { const ox = n * (18 + gap) * size; write(g, k, x.name, ox + 1, 8, { weight: 600, fill: k.fg }); drawWorld(g, x.w, size, ox, 18, k); }); } });
    at.canvas.after(table); show();
    table.addEventListener('pointerdown', e => { const b = e.target.closest('[data-k]'); if (!b) return; words[b.dataset.k][b.dataset.j] ^= 1; show(); });
    table.addEventListener('keydown', e => { const b = e.target.closest('[data-k]'); if (!b || e.key !== 'Enter' && e.key !== ' ') return; e.preventDefault(); const { k, j } = b.dataset; words[k][j] ^= 1; show(); table.querySelector(`[data-k="${k}"][data-j="${j}"]`).focus(); });
  },

  /* three ways from one front to another */
  routes(host) {
    const c = circuits.get('routes'), EVERY = 34; let w = worldOf('routes'), t = 0, size = 14, top = 0; const came = [null, null, null];
    const feed = () => { if (t % EVERY === 0) { for (const p of c.ins) w.set(p.x, p.y, EAST_ON); came.fill(null); } c.outs.forEach((q, k) => { if (lit(w.get(q.x, q.y))) came[k] = t % EVERY; }); };
    feed();
    player(host, { label: 'Three wires between the same two fronts', rate: 6, note: `${REAL} The green line is the front that a signal without a detour has reached.`, tick() { w.step(); t++; feed(); },
      size(a) { size = Math.min(24, Math.floor(a / (c.w - 2))); top = size < 13 ? 10 : 0; return [(c.w - 2) * size, (c.h - 2) * size + 24 + top]; },
      draw(g, k) {
        drawWorld(g, w, size, 0, top, k);
        c.ins.forEach((p, n) => {
          const ox = (p.x - 1) * size, oy = (p.y - 1) * size + top, wide = 13 * size, high = 9 * size, d = (t % EVERY + 1) * size;
          g.save(); g.beginPath(); g.rect(ox, oy, wide, high); g.clip(); g.lineWidth = 1; g.strokeStyle = k.front; g.globalAlpha = k.soft ? .5 : .28; g.beginPath();
          for (let f = 1; f < 23; f += 3) { g.moveTo(ox + f * size, oy); g.lineTo(ox, oy + f * size); }
          g.stroke(); g.globalAlpha = 1; g.lineWidth = 2; g.beginPath(); g.moveTo(ox + d, oy); g.lineTo(ox, oy + d); g.stroke(); g.restore();
          write(g, k, c.ins[n].name, ox + 2, oy - size / 2, { weight: 600, fill: k.fg });
          write(g, k, came[n] === null ? 'under way' : `arrived after ${came[n]}`, ox + 2, (c.h - 2) * size + 13 + top, { fill: came[n] === null ? k.muted : k.fg });
        });
      } });
  },

  /* the half adder of the sheet, loaded in two ways */
  half(host) {
    const c = circuits.get('half-adder'), [A, B] = c.ins, [S, C] = c.outs; let w, t, size = 16, log, queue, unasked;
    const feed = () => { const q = queue.shift(); if (q) { if (q[0]) w.set(A.x, A.y, EAST_ON); if (q[1]) w.set(B.x, B.y, EAST_ON); } [A, B, S, C].forEach((p, k) => log[k].push(lit(w.get(p.x, p.y)))); if (log[2][log[2].length - 1] && !log[0].slice(0, Math.max(0, log[0].length - 16)).concat(log[1].slice(0, Math.max(0, log[1].length - 16))).some(Boolean)) unasked++; };
    const load = warm => { w = worldOf('half-adder', warm ? 64 : 0); t = 0; log = [[], [], [], []]; queue = []; unasked = 0; feed(); };
    load(false);
    const x0 = 30, modes = [], at = player(host, { label: 'A half adder of the sheet', rate: 5, note: `${REAL} Rows of squares: the last generations at the inputs A and B and at the outputs, sum S and carry C.`, tick() { if (log[0].length > 600) for (const l of log) l.splice(0, 300); w.step(); t++; feed(); },
      size(a) { size = Math.min(28, Math.floor(a / (c.w - 2))); return [Math.min(a, Math.max((c.w - 2) * size, 480)), (c.h - 2) * size + 88]; },
      draw(g, k, W) {
        drawWorld(g, w, size, 0, 0, k);
        for (const [p, n] of [[A, 'A'], [B, 'B'], [S, 'S'], [C, 'C']]) { g.strokeStyle = k.fg; g.lineWidth = 1.6; g.strokeRect((p.x - 1) * size, (p.y - 1) * size, size, size); }
        const n = Math.floor((W - x0) / (SQ + 1.5)), y = (c.h - 2) * size + 12; ['A', 'B', 'S', 'C'].forEach((name, j) => strip(g, k, y + j * 14, name, log[j], x0, n));
        write(g, k, `generation ${t}. ` + (unasked ? `S has sent ${plural(unasked, 'one')} that no input asked for.` : 'S has sent nothing that no input asked for.'), 2, y + 66, { fill: unasked ? k.fg : k.muted, weight: unasked ? 600 : 400 });
      },
      buttons: [['load it with empty wires', () => { load(false); press(modes, 0); }], ['load it as its contract says', () => { load(true); press(modes, 1); }], ['send 1 and 1', () => queue.push([1, 1])], ['send 1 and 0', () => queue.push([1, 0])]] });
    modes.push(...[...at.run.children].slice(0, 2)); press(modes, 0);
  },

  /* the serial adder made by hand: numbers in, numbers out */
  adder(host) {
    const c = circuits.get('adder-8bit'), [A, B] = c.ins, [S] = c.outs, LATE = 157, FRAME = 12; let w = worldOf('adder-8bit', 200), t = 0, size = 12, next = 0; const jobs = [], done = [], log = [[], [], []];
    const feed = () => {
      for (const j of jobs) { const i = t - j.at; if (i >= 0 && i < 8) { if (j.a >> i & 1) w.set(A.x, A.y, EAST_ON); if (j.b >> i & 1) w.set(B.x, B.y, EAST_ON); } const o = i - LATE; if (o >= 0 && o < 9 && lit(w.get(S.x, S.y))) j.sum += 2 ** o; }
      while (jobs.length && t - jobs[0].at >= LATE + 8) { done.unshift(jobs.shift()); done.length = Math.min(done.length, 12); }
      [A, B, S].forEach((p, k) => log[k].push(lit(w.get(p.x, p.y))));
    };
    const add = (a, b) => { const at = Math.max(t + 1, next); next = at + FRAME; jobs.push({ a, b, at, sum: 0 }); };
    feed(); add(91, 54);
    const form = document.createElement('div'); form.className = 'run';
    form.innerHTML = '<input type="number" min="0" max="255" value="91" aria-label="first number, 0 to 255"> + <input type="number" min="0" max="255" value="54" aria-label="second number, 0 to 255"><button type="button" class="btn main">add</button><output></output>';
    const [ia, ib] = form.querySelectorAll('input'), say = form.querySelector('output'), num = i => { const v = Math.max(0, Math.min(255, Math.round(+i.value || 0))); i.value = v; return v; };
    host.append(form);
    const x0 = 30, at = player(host, { label: 'The 8-bit serial adder of the sheet', rate: 40, note: `${REAL} The numbers go in bit by bit, the lowest bit first, and the sum comes out ${LATE} generations later. A new pair may enter every ${FRAME} generations while the ones before are still on their way.`,
      tick() { if (log[0].length > 1200) for (const l of log) l.splice(0, 600); w.step(); t++; feed(); },
      size(a) { size = Math.min(21, Math.floor(a / (c.w - 2))); return [(c.w - 2) * size, (c.h - 2) * size + 84]; },
      draw(g, k, W) {
        drawWorld(g, w, size, 0, 0, k);
        for (const [p, n, dx, dy] of [[A, 'A', 0, -1], [B, 'B', 0, 1], [S, 'S', 0, 1]]) { g.strokeStyle = k.fg; g.lineWidth = 1.6; g.strokeRect((p.x - 1) * size, (p.y - 1) * size, size, size); }
        const n = Math.floor((W - x0) / (SQ + 1.5)), y = (c.h - 2) * size + 10; ['A', 'B', 'S'].forEach((name, j) => strip(g, k, y + j * 13, name, log[j], x0, n));
        const under = jobs.filter(j => j.at <= t).length;
        write(g, k, under ? `${plural(under, 'sum')} on the way` + (under === 1 ? `, generation ${Math.max(0, t - jobs.find(j => j.at <= t).at)} of ${LATE}` : '') : 'at rest', 2, y + 47);
        const text = done.map(j => `${j.a} + ${j.b} = ${j.sum}`).join('     '); g.save(); g.beginPath(); g.rect(0, y + 54, W, 22); g.clip(); write(g, k, text, 2, y + 65, { fill: k.fg, weight: 600, size: 13 }); g.restore();
        const wrong = done[0] && done[0].sum !== done[0].a + done[0].b; say.textContent = done[0] ? `${done[0].a} + ${done[0].b} = ${done[0].sum}${wrong ? ', which is not the sum' : ''}` : '';
      },
      buttons: [['ten sums, one every 12 generations', () => { for (let k = 0; k < 10; k++) add(Math.floor(Math.random() * 256), Math.floor(Math.random() * 256)); at.start(); }]] });
    form.querySelector('.btn').addEventListener('click', () => { add(num(ia), num(ib)); at.start(); });
    for (const i of [ia, ib]) i.addEventListener('keydown', e => { if (e.key === 'Enter') { add(num(ia), num(ib)); at.start(); } });
  },

  /* a loop of twelve cells with one, three and twelve streams in it, a colour for each */
  loop(host) {
    const c = circuits.get('loop'), ring = []; { let [x, y] = [1, 1]; for (let k = 0; k < 12; k++) { ring.push([x, y]); const d = (c.cells[y * c.w + x] - 9) % 4; x += [1, 0, -1, 0][d]; y += [0, -1, 0, 1][d]; } }
    const place = new Map(ring.map(([x, y], k) => [y * c.w + x, k])); let w, t, n = 1, size = 30, log, under = false;
    const slotAt = (k, time) => ((k - time) % 12 + 12) % 12, hue = s => s * 30 + 215;
    const load = m => { n = m; w = worldOf('loop'); t = 0; log = []; ring.forEach(([x, y], k) => { if (k % (12 / n) === 0) w.set(x, y, w.get(x, y) + 4); }); log.push(1); };
    load(1);
    const modes = [], at = player(host, { label: 'A loop of twelve cells with pulses going round', rate: 5, note: `${REAL} Each colour is a stream of its own that comes round every 12 generations. The squares are what one cell of the loop shows, generation by generation.`, tick() { w.step(); t++; log.push(lit(w.get(1, 1))); if (log.length > 1200) { log.splice(0, 600); } },
      size(a) { size = 30; under = a < 520; return [Math.min(a, 640), 4 * size + 2 + (under ? 76 : 0)]; },
      draw(g, k, W) {
        drawWorld(g, w, size, 0, 1, k, (x, y) => k.wheel(hue(slotAt(place.get(y * c.w + x), t))));
        const x0 = under ? 0 : 6 * 30, y0 = under ? 4 * size - 16 : 0, N = Math.floor((W - x0) / (SQ + 1.5)), first = t - Math.min(N, log.length) + 1;
        write(g, k, `${plural(n, 'stream')}: ${n} of 12 generations in use`, x0, y0 + 34, { fill: k.fg, weight: 600, size: 13 });
        const show = log.slice(-N); show.forEach((b, j) => bit(g, x0 + j * (SQ + 1.5), y0 + 50, b ? k.wheel(hue(slotAt(0, first + j))) : [k.line, k.line]));
        write(g, k, 'one cell of the loop, the newest generation at the right', x0, y0 + 74);
      },
      buttons: [1, 3, 12].map((m, k) => [`${plural(m, 'stream')}`, () => { load(m); press(modes, k); }]) });
    modes.push(...[...at.run.children].slice(0, 3)); press(modes, 0);
  },
};

/* ---- for page.js, which sets the text and puts each picture in its place ---- */
const plural = (n, one, many) => `${n} ${n === 1 ? one : many || one + 's'}`;
window.guide = { rule, circuits, World, worldOf, drawWorld, lit, isArrow, colours, player, still, asGhl, DEMOS };
})();
