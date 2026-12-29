/* The roadmap as a graph that answers when it is pointed at. It is drawn from the two JSON blocks of this page and
   from nothing else: every name, number, square and arrow, and which steps a track of research needs. What is written
   here is the composition alone: which areas a circle stands for, and which circles lie on which line. An area that
   the composition does not know gets a line of its own at the end, so that no item is ever missing.

   A click goes where the page has its sheet (window.page.visit). Without the page around it the figure still draws, and
   hands itself out as a picture. Source: logic-synthesis/docs/plan/src/figure.js; build.py beside it makes the page. */
(() => {
'use strict';
const read = id => { try { return JSON.parse(document.getElementById(id).textContent); } catch (e) { return null; } };
const D = read('plan-data'), V = read('plan-derived') || {};
const home = document.querySelector('#now > h2');
if (!D || !home || !(D.items || []).length || !(D.phases || []).length) return;

/* ---- the composition ---- */
const STEPS = [
  { n: 0, areas: ['machine'] },
  { n: 1, areas: ['census'] },
  { n: 2, areas: ['contract'] },
  { n: 3, areas: ['check', 'solver'] },
  { n: 4, areas: ['logic', 'map', 'timing', 'layout', 'arith', 'use', 'system'], name: 'The flow', lead: 'system' },
  { n: 5, areas: ['search'] },
  { n: 6, areas: ['find'] },
  { n: 7, areas: ['rule'] },
  { n: 8, areas: ['bench'] }];
const TRACKS = [['lean', 1], ['atlas', 2], ['speed', 3], ['joint', 4], ['full', 5], ['class', 6], ['build', 7]].map(([a, n]) => ({ n, areas: [a] }));
const TEXTS = 'paper', FLOW = 4;
const SPINE = [0, 2, 3, 4], ASIDE = 1, FORK = [5, 6], AFTER = 7, BESIDE = 8;
const RULES = [['Hutton32', ['rule.hutton32']], ['The older family', ['rule.family']], ['Other signals', ['rule.undirected', 'rule.moving']], ['A whole class', ['class.all']]];
const HUES = ['pink', 'pink', 'pink', 'blue', 'blue', 'blue', 'blue', 'purple'];      // of the phases, in their order

/* ---- the plan, by the rules the page and plan.py compute with ---- */
const esc = v => String(v ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const say = v => esc(v).replace(/`([^`]+)`/g, '<code>$1</code>');
const bare = v => String(v || '').replace(/`/g, '');
const plural = (n, one, many) => `${n} ${n === 1 ? one : many || one + 's'}`;
const cap = s => s.charAt(0).toUpperCase() + s.slice(1);
const items = D.items.filter(i => i.state !== 'cut'), byId = new Map(items.map(i => [i.id, i]));
const areaOf = i => i.id.split('.')[0], areas = new Map((D.areas || []).map(a => [a.id, a]));
const phaseAt = new Map(D.phases.map((p, n) => [p.id, n])), rank = i => phaseAt.has(i.phase) ? phaseAt.get(i.phase) : D.phases.length;
const people = new Map([...(D.decisions || []).map(d => [d.id, d.state === 'decided' || d.state === 'assumed']), ...(D.externals || []).map(x => [x.id, x.state === 'done'])]);
const met = n => people.has(n) ? people.get(n) : (byId.get(n) || {}).state === 'built';
const state = i => {
  if (i.state === 'built' || i.state === 'partial') return i.state;
  const left = (i.needs || []).filter(n => !met(n));
  return left.some(n => people.has(n)) ? 'waiting' : left.length ? 'queued' : 'ready';
};
const STATES = ['built', 'partial', 'ready', 'queued', 'waiting'];
const SAID = { built: 'built', partial: 'partly built', ready: 'ready to build', queued: 'after other items', waiting: 'waiting for people' };
const of = (list, s) => list.filter(i => state(i) === s);
const needs = new Map(items.map(i => [i.id, (i.needs || []).filter(n => byId.has(n))]));
const opens = new Map(items.map(i => [i.id, []]));
for (const [i, list] of needs) for (const n of list) opens.get(n).push(i);
const closure = next => { const known = new Map(); return id => {
  if (!known.has(id)) { const seen = new Set(), todo = [...next.get(id)]; while (todo.length) { const n = todo.pop(); if (n !== id && !seen.has(n)) { seen.add(n); todo.push(...next.get(n)); } } known.set(id, seen); }
  return known.get(id);
}; };
const above = closure(needs), below = closure(opens);
const proof = new Map((V.evidence || []).map(e => [e.id, e.by || []]));

/* ---- the circles, and the areas nobody has given a place ---- */
const nodes = new Map(), nodeOf = new Map();
const add = (key, kind, c) => {
  const mine = items.filter(i => c.areas.includes(areaOf(i))), lead = areas.get(c.lead || c.areas[0]) || {};
  const [first, scale] = bare(lead.about).split(' At scale: ');
  const tally = D.phases.map((_, n) => mine.filter(i => rank(i) === n).length);
  const node = { key, kind, n: c.n, areas: c.areas, items: mine, name: c.name || lead.title || c.areas[0], first: first || '', scale: scale || '', main: tally.indexOf(Math.max(...tally)) };
  nodes.set(key, node);
  for (const a of c.areas) nodeOf.set(a, node);
};
for (const s of STEPS) add('s' + s.n, 'step', s);
for (const t of TRACKS) add('t' + t.n, 'track', t);
for (const a of new Set(items.map(areaOf))) if (!nodeOf.has(a) && a !== TEXTS) add('x-' + a, 'other', { n: '+', areas: [a] });
const step = n => nodes.get('s' + n), home0 = i => nodeOf.get(areaOf(i));
const between = (a, b) => b.items.filter(i => needs.get(i.id).some(n => home0(byId.get(n)) === a));

/* Which steps have to be there before an item can be built, and what a step rests on in its first version, which is
   what the plan has of it up to the phase in which most of it lies. The benchmarks run beside every step. */
const stepsFor = i => new Set([...above(i.id)].map(n => home0(byId.get(n))).filter(n => n && n.kind === 'step' && n.n !== BESIDE && n !== home0(i)).map(n => n.n));
const within = new Map(STEPS.filter(s => s.n !== BESIDE).map(s => { const all = new Set([s.n]); for (const i of step(s.n).items) if (rank(i) <= step(s.n).main) for (const n of stepsFor(i)) all.add(n); return [s.n, all]; }));
const inside = (a, b) => [...a].every(x => b.has(x));
const byRoom = [...within].sort((a, b) => a[1].size - b[1].size || a[0] - b[0]);
for (const t of nodes.values()) if (t.kind === 'track' && t.items.length) {
  const first = Math.min(...t.items.map(rank));
  t.once = t.items.filter(i => rank(i) === first).every(i => !stepsFor(i).size);
  t.after = t.once ? null : (byRoom.find(([, all]) => 2 * t.items.filter(i => inside(stepsFor(i), all)).length >= t.items.length) || byRoom[byRoom.length - 1])[0];
  t.joins = new Map();                              // step -> the items that can be built once it is there
  for (const i of t.items) {
    const want = stepsFor(i); if (!want.size) continue;
    const s = (byRoom.find(([, all]) => inside(want, all)) || [Math.max(...want)])[0];
    if (s !== t.after) t.joins.set(s, [...(t.joins.get(s) || []), i]);
  }
}

/* ---- the texts to publish, by letter; the ladders; what lies beyond ---- */
const inOrder = list => [...list].sort((a, b) => rank(a) - rank(b));
const texts = inOrder(items.filter(i => areaOf(i) === TEXTS)), isUnit = i => /^Write up /.test(i.title);
const units = texts.filter(isUnit).map((i, n) => ({ i, letter: String.fromCharCode(65 + n), name: cap(i.title.replace(/^Write up /, '')) }));
const restsOn = u => new Set(needs.get(u.i.id).map(n => home0(byId.get(n))).filter(Boolean));
const unitsOf = t => units.filter(u => restsOn(u).has(t));
const ladder = step(FLOW).items.filter(i => areaOf(i) === 'system' && rank(i) > step(FLOW).main && !/-/.test(i.id));
const rungs = ladder.map(i => ({ name: cap(i.id.split('.')[1]), items: [i], hand: /made by hand/.test(i.outcome || '') }));
const rules = RULES.map(([name, ids]) => ({ name, items: ids.map(i => byId.get(i)).filter(Boolean) })).filter(r => r.items.length);
const beyond = (D.notes || []).filter(n => n.kind === 'leave' && (n.points || []).some(p => /First to try/.test(p)));
const proofNote = (D.notes || []).find(n => /level of proof/i.test(n.title || ''));
const levels = proofNote ? [...(proofNote.points || [''])[0].matchAll(/(?:^|\. )([a-z ]+): (.*?)(?=\. [a-z ]+: |$)/g)].map(m => ({ name: m[1], text: m[2] })) : [];

const hueOf = n => HUES[n] || 'purple';

/* ---- drawing: the same code for the page, in the page's colours, and for a picture that stands alone ---- */
const css = n => `var(--${n})`;
const paletteOf = c => ({ fg: c('fg'), muted: c('muted'), line: c('line'), ground: c('surface'), edge: c('rm-edge'), done: c('done'), onDone: c('m-built-t'),
  mark: s => ({ f: c('m-' + s), l: c(`m-${s}-l`) }), share: c('m-built-m'),
  hue: h => ({ f: c('rm-' + h), l: c(`rm-${h}-l`), t: c(h === 'grey' ? 'fg' : `rm-${h}-t`), w: c(`rm-${h}-w`) }) });
const PAGE = paletteOf(css);
const f1 = v => Math.round(v * 10) / 10;
/* the mark of an item in a state: a soft ground within a line of its hue, and the diamond of a question in it where it waits for a person */
const square = (P, x, y, s, st, { h = s, w = 1, r = 1.3 } = {}) => { const m = P.mark(st === 'none' ? 'waiting' : st), cx = x + s / 2, cy = y + h / 2; return `<rect x="${f1(x + w / 2)}" y="${f1(y + w / 2)}" width="${f1(s - w)}" height="${f1(h - w)}" rx="${r}" fill="${m.f}" stroke="${m.l}"${w === 1 ? '' : ` stroke-width="${w}"`}/>${st === 'waiting' && s > 6 && h > 6 ? `<path d="M${f1(cx)} ${f1(cy - 2)}L${f1(cx + 2)} ${f1(cy)}L${f1(cx)} ${f1(cy + 2)}L${f1(cx - 2)} ${f1(cy)}Z" fill="${m.l}"/>` : ''}`; };
const pen = document.createElement('canvas').getContext('2d');

const draw = (W, P, font, live) => {
  const measure = (s, size, weight) => { pen.font = `${weight || 400} ${size}px ${font}`; return pen.measureText(s).width; };
  const wrap = (s, size, weight, w) => { const out = ['']; for (const word of String(s).split(' ')) { const t = out[out.length - 1] ? out[out.length - 1] + ' ' + word : word; if (out[out.length - 1] && measure(t, size, weight) > w) out.push(word); else out[out.length - 1] = t; } return out; };
  const o = [], place = new Map();
  const text = (x, y, s, { size = 11, weight, fill = P.muted, anchor, spacing } = {}) => { o.push(`<text x="${f1(x)}" y="${f1(y)}" font-size="${size}"${weight ? ` font-weight="${weight}"` : ''} fill="${fill}"${anchor ? ` text-anchor="${anchor}"` : ''}${spacing ? ` letter-spacing="${spacing}"` : ''}>${esc(s)}</text>`); return measure(s, size, weight) + (spacing || 0) * s.length; };
  const path = (d, stroke, sw = 1.6, more = '') => `<path d="${d}" fill="none" stroke="${stroke}" stroke-width="${sw}"${more}/>`;
  const head = (x, y, dir, fill) => `<path d="${dir === 'down' ? `M${f1(x - 3.6)} ${f1(y - 7)}L${f1(x)} ${f1(y)}L${f1(x + 3.6)} ${f1(y - 7)}Z` : `M${f1(x - 7)} ${f1(y - 3.6)}L${f1(x)} ${f1(y)}L${f1(x - 7)} ${f1(y + 3.6)}Z`}" fill="${fill}"/>`;
  const group = (cls, data, body, more = '') => { o.push(`<g class="${cls}" ${Object.entries(data).map(([k, v]) => `data-${k}="${esc(v)}"`).join(' ')}${more}>`); body(); o.push('</g>'); };
  const words = body => { o.push('<g class="rm-t">'); body(); o.push('</g>'); };
  const button = label => live ? ` tabindex="-1" role="button" aria-label="${esc(label)}"` : '';
  const edge = (a, b, d, tip, { stroke = P.edge, dash = '', dir } = {}) => group('rm-e', { a, b }, () => { o.push(path(d, stroke, 1.6, dash && ` stroke-dasharray="${dash}"`)); if (tip) o.push(head(tip[0], tip[1], dir, stroke)); if (live) o.push(path(d, 'transparent', 13)); });
  const arc = (x, y, r, share, w = 2.6) => {
    if (share <= 0) return;
    if (share >= 1) { o.push(`<circle cx="${f1(x)}" cy="${f1(y)}" r="${r}" fill="none" stroke="${P.share}" stroke-width="${w}"/>`); return; }
    const a = 2 * Math.PI * share - Math.PI / 2;
    o.push(path(`M${f1(x)} ${f1(y - r)}A${r} ${r} 0 ${share > 0.5 ? 1 : 0} 1 ${f1(x + r * Math.cos(a))} ${f1(y + r * Math.sin(a))}`, P.share, w, ' stroke-linecap="round"'));
  };
  const share = list => list.length ? of(list, 'built').length / list.length : 0;
  const CELL = 8, PIT = 10;
  const cell = (i, x, y) => {
    place.set(i.id, [x + CELL / 2, y + CELL / 2]);
    const s = state(i), body = `${square(P, x, y, CELL, s)}${live ? `<rect x="${f1(x - 1)}" y="${f1(y - 1)}" width="${PIT}" height="${PIT}" fill="transparent"/>` : ''}`;
    o.push(live ? `<a class="rm-c" href="#${esc(i.id)}" data-i="${esc(i.id)}" tabindex="-1" aria-hidden="true">${body}</a>` : body);
  };
  const ring = (r, x, y, hue) => {
    const c = P.hue(hue), full = r.items.every(i => i.state === 'built');
    group('rm-c rm-g2', { r: r.items.map(i => i.id).join(' ') }, () => o.push(`<circle cx="${f1(x)}" cy="${f1(y)}" r="6.5" fill="${full ? P.mark('built').f : P.ground}" stroke="${full ? P.mark('built').l : c.l}" stroke-width="2.2"/>`));
  };

  /* the measures grow with the width, from that of the page's column to that of a picture by itself */
  const grow = Math.max(0, Math.min(1, (W - 880) / 320)), at = (a, b) => a + (b - a) * grow;
  const wide = W >= 1170, m = 3, R = Math.round(at(18, 21)), G = at(9, 24), label = at(100, 122), cols = Math.floor((label + PIT - CELL) / PIT);

  /* the squares of a step: a row for each area of the flow, for the others as many as fit */
  const rowsOf = node => node.areas.length > 2 ? node.areas.map(a => inOrder(node.items.filter(i => areaOf(i) === a))) : node.areas.flatMap(a => { const l = inOrder(node.items.filter(i => areaOf(i) === a)), out = []; for (let k = 0; k < l.length; k += cols) out.push(l.slice(k, k + cols)); return out; });
  const block = (node, w) => { const name = wrap(node.name, 12.5, 700, w), first = wide ? wrap(node.first, 10.8, 400, w) : [], rows = rowsOf(node); return { name, first, rows, h: name.length * 14.5 + first.length * 13 + 15 + rows.length * PIT + 4, w: Math.max(...rows.map(r => r.length)) * PIT - (PIT - CELL) }; };
  const room = n => Math.max(label, block(step(n), label).w);
  const X = {};
  let x = m;
  for (const n of SPINE) { X[n] = x + room(n) / 2; x += room(n) + G; }
  const xFlow = x - G / 2, xDrop = X[3] + room(3) / 2 + G / 2;                       // where lines leave the spine downwards
  X[ASIDE] = X[SPINE[0]];
  x = xDrop + at(32, 60);
  for (const n of [...FORK, AFTER]) { X[n] = x + room(n) / 2; x += room(n) + G; }
  const tail = at(88, 104), r0 = xFlow + at(40, 58), rPit = Math.min(92, (W - m - tail - r0) / Math.max(1, rungs.length - 1));
  const XR = rungs.map((_, k) => r0 + k * rPit);
  const q0 = X[AFTER] + room(AFTER) / 2 + at(34, 46), qPit = Math.min(92, (W - m - at(27, 40) - q0) / Math.max(1, rules.length - 1));
  const XQ = rules.map((_, k) => q0 + k * qPit);
  const xEnd = W - m;

  const tracks = [...nodes.values()].filter(t => t.kind === 'track' && t.items.length);
  const up = tracks.filter(t => SPINE.includes(t.after)).sort((a, b) => SPINE.indexOf(a.after) - SPINE.indexOf(b.after) || b.n - a.n);
  const down = [...tracks.filter(t => !t.once && !SPINE.includes(t.after)), ...tracks.filter(t => t.once)];
  const others = [...nodes.values()].filter(t => t.kind === 'other' && t.items.length);

  /* heights */
  const strip = 50, LANE = 40, LOW = 45, legendTop = strip + 14, legendH = 98;
  const yUp = up.map((_, k) => strip + 34 + k * LANE);
  const ySpine = Math.max(yUp.length ? yUp[yUp.length - 1] + 46 : 0, legendTop + legendH + R + 50);
  const h1 = Math.max(...SPINE.map(n => block(step(n), room(n)).h)), yFork = ySpine + R + 10 + h1 + 32 + R;
  const h2 = Math.max(...[ASIDE, ...FORK, AFTER].map(n => block(step(n), room(n)).h)), yGround = yFork + R + 10 + h2 + 8;
  const yDown = down.map((_, k) => yGround + 34 + k * LOW), yBeside = yGround + 34 + down.length * LOW + 6;

  /* ---- the phases ---- */
  const pw = (W - 2 * m - (D.phases.length - 1) * 5) / D.phases.length;
  D.phases.forEach((p, n) => {
    const px = m + n * (pw + 5), c = P.hue(hueOf(n)), mine = items.filter(i => i.phase === p.id), b = of(mine, 'built').length;
    group('rm-p', { p: p.id }, () => {
      o.push(`<rect x="${f1(px)}" y="1" width="${f1(pw)}" height="${strip - 2}" rx="4" fill="${c.f}" stroke="${c.l}" stroke-width=".8"/>`);
      if (b) o.push(`<rect x="${f1(px + 5)}" y="${strip - 8}" width="${f1((pw - 10) * b / mine.length)}" height="3" rx="1.5" fill="${P.share}"/>`);
      text(px + 7, 14.5, p.id, { weight: 700, fill: c.t });
      text(px + pw - 7, 14.5, `${b} of ${mine.length}`, { size: 10.5, fill: c.t, anchor: 'end' });
      wrap(p.title, 11, 400, pw - 12).slice(0, 2).forEach((l, k) => text(px + 7, 27 + k * 12, l, { fill: c.t, size: 11 }));
      if (live) o.push(`<rect class="rm-focus" x="${f1(px)}" y="1" width="${f1(pw)}" height="${strip - 2}" rx="4"/>`);
    }, button(`${p.id}, ${p.title}: ${b} of ${mine.length} items built`));
  });

  /* ---- the ground: what the first three phases build, and the next four ---- */
  const gx = xFlow, gy = yFork - R - 16, gz = X[ASIDE] + room(ASIDE) / 2 + G / 2, g0 = ySpine - R - 8;
  o.push(`<path d="M${m} ${f1(g0)}H${f1(gx)}V${f1(gy)}H${f1(gz)}V${f1(yGround)}H${m}Z" fill="${P.hue('pink').w}"/><path d="M${f1(gx)} ${f1(g0)}H${f1(xEnd)}V${f1(yGround)}H${f1(gz)}V${f1(gy)}H${f1(gx)}Z" fill="${P.hue('blue').w}"/>`);

  /* ---- the lines between the steps ---- */
  const straight = (a, b, xa, xb, y, how) => edge(a, b, `M${f1(xa)} ${f1(y)}H${f1(xb - 5)}`, [xb, y], how);
  SPINE.forEach((n, k) => { if (k) straight('s' + SPINE[k - 1], 's' + n, X[SPINE[k - 1]] + R + 5, X[n] - R - 5, ySpine); });
  XR.forEach((r, k) => straight(k ? 'r' : 's' + FLOW, 'r', k ? XR[k - 1] + 10 : X[FLOW] + R + 5, r - 9, ySpine));
  const xLast = XR.length ? XR[XR.length - 1] + 11 : X[FLOW] + R + 5;
  edge('r', 'beyond', `M${f1(xLast)} ${f1(ySpine)}H${f1(xEnd - 6)}`, [xEnd, ySpine], { stroke: P.hue('green').l, dash: '5 4' });
  words(() => text(xEnd - 2, ySpine - 9, 'beyond the plan', { fill: P.hue('green').t, anchor: 'end' }));
  edge('s3', 's' + FORK[0], `M${f1(xDrop)} ${f1(ySpine)}V${f1(yFork - 8)}Q${f1(xDrop)} ${f1(yFork)} ${f1(xDrop + 8)} ${f1(yFork)}H${f1(X[FORK[0]] - R - 10)}`, [X[FORK[0]] - R - 5, yFork]);
  edge('s1', 's' + FORK[0], `M${f1(X[ASIDE] + R + 5)} ${f1(yFork)}H${f1(xDrop - 3)}`, null, { dash: '5 4' });
  words(() => text((X[ASIDE] + R + xDrop) / 2, yFork - 7, 'orders the search', { anchor: 'middle' }));
  FORK.forEach((n, k) => { if (k) straight('s' + FORK[k - 1], 's' + n, X[FORK[k - 1]] + R + 5, X[n] - R - 5, yFork); });
  const yMid = yFork - R - 24;
  edge('s' + FLOW, 's' + AFTER, `M${f1(xFlow)} ${f1(ySpine)}V${f1(yMid - 8)}Q${f1(xFlow)} ${f1(yMid)} ${f1(xFlow + 8)} ${f1(yMid)}H${f1(X[AFTER] - 8)}Q${f1(X[AFTER])} ${f1(yMid)} ${f1(X[AFTER])} ${f1(yMid + 8)}V${f1(yFork - R - 9)}`, [X[AFTER], yFork - R - 4], { dir: 'down' });
  XQ.forEach((r, k) => straight(k ? 'q' : 's' + AFTER, 'q', k ? XQ[k - 1] + 10 : X[AFTER] + R + 5, r - 9, yFork));
  for (const [dx, dy] of [[xDrop, ySpine], [xFlow, ySpine]]) o.push(`<circle class="rm-g" cx="${f1(dx)}" cy="${f1(dy)}" r="3" fill="${P.edge}"/>`);

  /* ---- the steps ---- */
  const count = list => `${of(list, 'built').length} of ${list.length} built`;
  const circle = (node, cx, cy, r, hue, size) => {
    const c = P.hue(hue);
    o.push(`<circle cx="${f1(cx)}" cy="${f1(cy)}" r="${r}" fill="${c.f}" stroke="${c.l}" stroke-width="1.6"/>`);
    arc(cx, cy, r, share(node.items));
    text(cx, cy + size * 0.36, String(node.n), { size, weight: 700, fill: c.t, anchor: 'middle' });
    if (live) o.push(`<circle class="rm-focus" cx="${f1(cx)}" cy="${f1(cy)}" r="${r + 5}"/>`);
  };
  const about = node => `${node.kind === 'track' ? 'Track' : 'Step'} ${node.n}, ${node.name}: ${count(node.items)}, ${of(node.items, 'ready').length} ready. Opens its sheet.`;
  const stepAt = (n, y) => {
    const node = step(n), b = block(node, room(n)), cx = X[n];
    let yy = y + R + 10;
    group('rm-n', { n: node.key }, () => {
      circle(node, cx, y, R, hueOf(node.main), 15);
      for (const l of b.name) { text(cx, yy + 10.5, l, { size: 12.5, weight: 700, fill: P.fg, anchor: 'middle' }); yy += 14.5; }
      for (const l of b.first) { text(cx, yy + 9.5, l, { size: 10.8, anchor: 'middle' }); yy += 13; }
      text(cx, yy + 10, count(node.items), { size: 10.8, fill: of(node.items, 'built').length === node.items.length ? P.done : P.fg, anchor: 'middle' });
      yy += 15;
    }, button(about(node)));
    const left = b.rows.length > 1 && node.areas.length > 2 ? cx - b.w / 2 : null;
    b.rows.forEach((row, k) => { const x0 = left ?? cx - (Math.min(cols, Math.max(...b.rows.map(r => r.length))) * PIT - 2) / 2; row.forEach((i, j) => cell(i, x0 + j * PIT, yy + 3 + k * PIT)); });
  };
  for (const n of SPINE) stepAt(n, ySpine);
  for (const n of [ASIDE, ...FORK, AFTER]) stepAt(n, yFork);

  /* ---- the ladders ---- */
  const rungText = (r, cx, y, w) => { const lines = wrap(r.name, 10.8, 400, w); lines.forEach((l, k) => text(cx, y + 20 + k * 12, l, { size: 10.8, fill: P.fg, anchor: 'middle' })); if (r.hand) text(cx, y + 20 + lines.length * 12, 'by hand', { size: 10, anchor: 'middle' }); };
  rungs.forEach((r, k) => { ring(r, XR[k], ySpine, 'blue'); words(() => rungText(r, XR[k], ySpine, rPit - 6)); });
  rules.forEach((r, k) => { ring(r, XQ[k], yFork, 'blue'); words(() => rungText(r, XQ[k], yFork, qPit - 5)); });
  words(() => {
    if (rungs.length) text((XR[0] + XR[XR.length - 1]) / 2, ySpine - 15, 'the ladder of circuits', { fill: P.hue('blue').t, anchor: 'middle' });
    if (rules.length) text((XQ[0] + XQ[XQ.length - 1]) / 2, yFork - 15, 'the ladder of rules', { fill: P.hue('blue').t, anchor: 'middle' });
  });

  /* ---- a line of its own: a track of research, the benchmarks, an area without a place ---- */
  const BOX = 20;
  const unitBox = (u, bx, by, more = () => {}) => { const c = P.hue(hueOf(rank(u.i))), done = u.i.state === 'built'; place.has(u.i.id) || place.set(u.i.id, [bx + BOX / 2, by + BOX / 2]);
    const body = () => { o.push(`<rect x="${f1(bx)}" y="${f1(by)}" width="${BOX}" height="${BOX}" rx="4" fill="${done ? P.mark('built').f : c.f}" stroke="${done ? P.mark('built').l : c.l}" stroke-width="1.3"/>`); text(bx + BOX / 2, by + 14.3, u.letter, { size: 12, weight: 700, fill: done ? P.onDone : c.t, anchor: 'middle' }); };
    if (live) { o.push(`<a class="rm-c" href="#${esc(u.i.id)}" data-i="${esc(u.i.id)}" tabindex="-1" aria-hidden="true">`); body(); more(); o.push('</a>'); } else { body(); more(); } };
  const lane = (t, x0, y, hue, r = 11) => {
    const c = P.hue(hue), mine = t.kind === 'track' ? unitsOf(t) : [], xu = xEnd - mine.length * (BOX + 4) + 4, xl = mine.length ? xu - 5 : xEnd;
    const list = inOrder(t.items), gaps = list.map((i, k) => k && rank(i) !== rank(list[k - 1]) ? 4 : 0), bw = list.length * PIT + gaps.reduce((a, b) => a + b, 0);
    edge(t.key, 'end', `M${f1(x0 + r + 3)} ${f1(y)}H${f1(xl - 5)}`, [xl, y], { stroke: c.l });
    group('rm-n', { n: t.key }, () => {
      circle(t, x0, y, r, hue, r > 12 ? 15 : 12);
      const w = text(x0 + r + 8, y - 8.5, t.name, { size: 12.5, weight: 700, fill: P.fg });
      const n = text(x0 + r + 8 + w + 8, y - 8.5, count(t.items), { size: 10.8, fill: P.fg });
      const after = x0 + r + 8 + w + 8 + n + 10;
      if (after + measure(t.first, 10.8) < (mine.length ? xu - 8 : xEnd)) text(after, y - 8.5, t.first, { size: 10.8 }); else if (!t.once) text(x0 + r + 8, y + 14, t.first, { size: 10.8 });
    }, button(about(t)));
    let bx = xl - 16 - bw;
    list.forEach((i, k) => { bx += gaps[k]; cell(i, bx, y - CELL / 2); bx += PIT; });
    mine.forEach((u, k) => unitBox(u, xu + k * (BOX + 4), y - BOX / 2));
    if (t.once) words(() => text(x0 + r + 8, y + 14, 'begins at once', { size: 10.8, fill: c.t }));
    for (const [s, l] of t.joins || []) if (X[s] && t.once) {
      group('rm-e', { a: 's' + s, b: t.key }, () => o.push(`<circle cx="${f1(X[s])}" cy="${f1(y)}" r="4" fill="${P.ground}" stroke="${c.l}" stroke-width="1.8"/>`));
      words(() => text(X[s] + 8, y + 14, `after step ${s}: ${plural(l.length, 'item')}`, { size: 10.8, fill: c.t }));
    }
  };
  const turn = (x1, y1, x2, y2) => { const s = y2 > y1 ? 1 : -1; return `M${f1(x1)} ${f1(y1)}V${f1(y2 - s * 8)}Q${f1(x1)} ${f1(y2)} ${f1(x1 + 8)} ${f1(y2)}H${f1(x2)}`; };
  const pu = P.hue('purple').l;
  const rise = new Map(up.map(t => [t.after, X[t.after] + R + at(10, 14)]));
  up.forEach((t, k) => { const xr = rise.get(t.after); edge('s' + t.after, t.key, turn(xr, ySpine, xr + 20, yUp[k]), null, { stroke: pu }); lane(t, xr + 31, yUp[k], 'purple'); });
  for (const xr of new Set(rise.values())) o.push(`<circle class="rm-g" cx="${f1(xr)}" cy="${f1(ySpine)}" r="3" fill="${pu}"/>`);
  down.forEach((t, k) => {
    if (t.once) { lane(t, X[SPINE[0]], yDown[k], 'purple'); return; }
    const xr = X[t.after] + room(t.after) / 2 + G / 2;
    edge('s' + t.after, t.key, turn(xr, yFork, xr + 20, yDown[k]), null, { stroke: pu });
    o.push(`<circle class="rm-g" cx="${f1(xr)}" cy="${f1(yFork)}" r="3" fill="${pu}"/>`);
    lane(t, xr + 31, yDown[k], 'purple');
  });
  lane(step(BESIDE), X[SPINE[0]], yBeside, 'grey', R);
  words(() => text(X[SPINE[0]] + R + 8, yBeside + 14, 'beside every step', { size: 10.8 }));
  others.forEach((t, k) => lane(t, X[SPINE[0]], yBeside + (k + 1) * LOW, 'grey'));

  /* ---- a text that rests on steps alone: a bracket over them ---- */
  for (const u of units) {
    if (tracks.some(t => restsOn(u).has(t))) continue;
    const on = SPINE.filter(n => [...above(u.i.id)].some(i => home0(byId.get(i)) === step(n)) && within.get(3).has(n)), c = P.hue('pink');
    if (on.length < 2) continue;
    const done = u.i.state === 'built', xa = X[on[0]], xb = X[on[on.length - 1]], yb = ySpine - R - 13, mid = (xa + xb) / 2, name = `${u.letter}: ${u.name}`, w = measure(name, 11.5, 700) + 20;
    o.push(path(`M${f1(xa)} ${f1(yb + 7)}V${f1(yb)}H${f1(xb)}V${f1(yb + 7)}M${f1(mid)} ${f1(yb)}V${f1(yb - 7)}`, c.l, 1.4, ' class="rm-g"'));
    const body = () => { o.push(`<rect x="${f1(mid - w / 2)}" y="${f1(yb - 31)}" width="${f1(w)}" height="24" rx="5" fill="${done ? P.mark('built').f : c.f}" stroke="${done ? P.mark('built').l : c.l}" stroke-width="1.2"/>`); text(mid, yb - 15, name, { size: 11.5, weight: 700, fill: done ? P.onDone : c.t, anchor: 'middle' }); };
    if (live) { o.push(`<a class="rm-c" href="#${esc(u.i.id)}" data-i="${esc(u.i.id)}" tabindex="-1" aria-hidden="true">`); body(); o.push('</a>'); } else body();
  }

  /* ---- how to read it ---- */
  {
    let ly = legendTop + 9;
    const pi = P.hue('pink'), bl = P.hue('blue'), pr = P.hue('purple'), tx = m + 40;
    o.push(`<circle cx="${m + 8}" cy="${ly - 3.5}" r="6.5" fill="${pi.f}" stroke="${pi.l}" stroke-width="1.4"/><circle cx="${m + 25}" cy="${ly - 3.5}" r="6.5" fill="${bl.f}" stroke="${bl.l}" stroke-width="1.4"/>`);
    arc(m + 8, ly - 3.5, 6.5, 0.3, 2.2);
    text(tx, ly, wide ? 'a step, in the colour of its main phase; the green arc is the share built' : 'a step; the green arc is the share built'); ly += 17;
    const shownStates = STATES.filter(s => of(items, s).length);
    let lx = m;
    shownStates.forEach((s, k) => {
      const said = `${of(items, s).length} ${SAID[s]}`, w = measure(said, 11) + 24;
      if (k && lx + w > m + at(262, 330)) { lx = m; ly += 16; }
      group('rm-s', { s }, () => { o.push(square(P, lx, ly - 8, CELL, s)); text(lx + 13, ly, said, { fill: P.fg }); if (live) o.push(`<rect class="rm-focus" x="${f1(lx - 3)}" y="${f1(ly - 12)}" width="${f1(w - 4)}" height="16" rx="3"/><rect x="${f1(lx - 3)}" y="${f1(ly - 12)}" width="${f1(w - 4)}" height="16" fill="transparent"/>`); }, button(said));
      lx += w;
    });
    ly += 17;
    o.push(path(`M${m} ${f1(ly - 7)}H${m + 26}`, P.edge), head(m + 31, ly - 7, 'right', P.edge), path(`M${m} ${f1(ly)}H${m + 31}`, P.edge, 1.6, ' stroke-dasharray="5 4"'));
    text(tx, ly, 'leads to what needs it; dashed: only orders it'); ly += 17;
    o.push(`<circle cx="${m + 16}" cy="${f1(ly - 4)}" r="5.5" fill="${P.ground}" stroke="${bl.l}" stroke-width="2"/>`);
    text(tx, ly, 'a circuit or a rule to reach, filled once built'); ly += 17;
    o.push(path(`M${m} ${f1(ly - 4)}H${m + 17}`, pr.l), `<rect x="${m + 18}" y="${f1(ly - 10.5)}" width="13" height="13" rx="3" fill="${pr.f}" stroke="${pr.l}" stroke-width="1.3"/>`);
    text(tx, ly, 'a track of research and the text it leads to');
  }

  /* ---- under the graph ---- */
  let y = yBeside + others.length * LOW + 34;
  const x1 = wide ? 150 : 126;
  const row = (key, h, body) => { o.push(path(`M${m} ${f1(y)}H${f1(xEnd)}`, P.line, 1)); text(m, y + 18, key, { size: 9.5, weight: 700, spacing: .6 }); body(y); y += h; };
  const per = wide ? texts.length : 4, tw = (xEnd - x1) / per;
  const labelLines = texts.map(i => { const u = units.find(v => v.i === i); return wrap(u ? u.name : i.title, 10.8, 400, tw - (u ? 34 : 24)); });
  const lineH = []; for (let k = 0; k < texts.length; k += per) lineH.push(Math.max(...labelLines.slice(k, k + per).map(l => l.length)) * 12.5 + 14);
  row('TEXTS TO PUBLISH', lineH.reduce((a, b) => a + b, 0) + 6, y0 => texts.forEach((i, k) => {
    const u = units.find(v => v.i === i), tx = x1 + (k % per) * tw, ty = y0 + 8 + lineH.slice(0, Math.floor(k / per)).reduce((a, b) => a + b, 0);
    const said = () => labelLines[k].forEach((l, j) => text(tx + (u ? 26 : 19), ty + 10.5 + j * 12.5, l, { size: 10.8, fill: P.fg }));
    if (u) unitBox(u, tx, ty, said); else { cell(i, tx + 6, ty + 5); said(); }
  }));
  if (levels.length) row('LEVELS OF PROOF', 28, y0 => { let lx = x1; levels.forEach((l, k) => { if (k) { edge('l', 'l', `M${f1(lx + 4)} ${y0 + 14}H${f1(lx + 19)}`, [lx + 24, y0 + 14]); lx += 32; } group('rm-h', { l: k }, () => { lx += text(lx, y0 + 18, l.name, { size: 11, fill: P.fg }) + 2; }); }); });
  if (beyond.length) {
    const bp = wide ? beyond.length : 4, bw = (xEnd - x1) / bp, bl = beyond.map(n => wrap(n.title, 10.8, 400, bw - 8)), bh = []; for (let k = 0; k < bl.length; k += bp) bh.push(Math.max(...bl.slice(k, k + bp).map(l => l.length)) * 12.5 + 7);
    row('BEYOND THE PLAN', bh.reduce((a, b) => a + b, 0) + 10, y0 => beyond.forEach((n, k) => group('rm-h', { d: n.id }, () => bl[k].forEach((l, j) => text(x1 + (k % bp) * bw, y0 + 18 + bh.slice(0, Math.floor(k / bp)).reduce((a, b) => a + b, 0) + j * 12.5, l, { size: 10.8, fill: P.hue('green').t })))));
  }
  const H = Math.ceil(y), missing = items.filter(i => !place.has(i.id));
  if (missing.length) console.warn('the roadmap figure does not show', missing.map(i => i.id));
  const built = of(items, 'built').length;
  return { H, place, body: `<svg xmlns="http://www.w3.org/2000/svg" class="rm-svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" font-family="${esc(font)}" role="${live ? 'group' : 'img'}" aria-label="${esc(`Roadmap: ${built} of ${plural(items.length, 'item')} built, in ${nodes.size} steps and tracks.${live ? ' The arrow keys move between its parts.' : ''}`)}">${live ? '' : `<rect width="${W}" height="${H}" fill="${P.ground}"/>`}${o.join('')}<g class="rm-links"></g></svg>` };
};

/* ---- a picture that stands alone, for a page that runs no script: index.html?figure=1200 ---- */
const asked = new URLSearchParams(location.search).get('figure');
if (asked) {
  const out = document.createElement('textarea');
  out.id = 'roadmap-export';
  document.documentElement.dataset.theme = 'light';
  const s = getComputedStyle(document.documentElement);
  out.textContent = draw(+asked || 1200, { ...paletteOf(n => s.getPropertyValue('--' + n).trim()), ground: '#ffffff' }, 'Helvetica Neue, Helvetica, Arial, sans-serif', false).body;
  document.body.append(out);
}

/* ---- on the page ---- */
const fig = document.createElement('figure');
fig.className = 'rm';
fig.innerHTML = `<div class="rm-scroll"></div><div class="tip" hidden></div><figcaption><span class="rm-said">Every square is an item. Point at anything for a short answer; a click goes to it: a square to its item, a circle to its chapter. A click on a phase or a state keeps it lit.</span><span><button type="button" class="rm-act" data-act="clear" hidden>show all</button> <button type="button" class="rm-act" data-act="full">full screen</button></span></figcaption>`;
home.after(fig);
const box = fig.querySelector('.rm-scroll'), tip = fig.querySelector('.tip'), clear = fig.querySelector('[data-act="clear"]'), full = fig.querySelector('[data-act="full"]');
if (!fig.requestFullscreen) full.hidden = true;
let svg, place, drawn = 0, current = null, pinned = null;

const pill = i => `<span class="pill s-${state(i)}">${SAID[state(i)]}</span>`;
const byWeight = list => [...list].sort((a, b) => rank(a) - rank(b) || below(b.id).size - below(a.id).size);
const around = node => {                            // the circles that this one needs, and those that need it
  const all = [...nodes.values()].filter(n => n !== node);
  return { up: all.filter(n => between(n, node).length), down: all.filter(n => between(node, n).length) };
};
const TIPS = {
  i: id => {
    const i = byId.get(id), left = (i.needs || []).filter(n => !met(n)), late = [...below(id)].filter(n => byId.get(n).state !== 'built').length, by = proof.get(id) || [];
    return `<b>${esc(i.title)}</b><span class="row"><span class="id">${esc(id)}</span>${pill(i)}<span class="muted">${esc(i.phase || '')}</span></span><p>${say(i.outcome)}</p>${i.state === 'built' ? `<p class="muted">Held by ${by.slice(0, 2).map(e => `<code>${esc(e.test)}</code>${e.ok ? `, passed ${esc(String(e.on || '').slice(0, 10))}` : ''}`).join('; ')}${by.length > 2 ? ` and ${by.length - 2} more` : ''}</p>` : left.length ? `<p class="muted">Waits for ${left.map(n => `<span class="id">${esc(n)}</span>`).join(', ')}</p>` : ''}${late ? `<p class="muted">${plural(late, 'item')} ${late === 1 ? 'waits' : 'wait'} for it</p>` : ''}`;
  },
  r: ids => ids.split(' ').map(TIPS.i).join('<hr style="border:0;border-top:1px solid var(--line);width:100%;margin:2px 0">'),
  n: key => {
    const n = nodes.get(key), next = byWeight(of(n.items, 'ready'))[0];
    return `<b>${esc(n.name)}</b><p>${esc(n.first)}</p>${n.scale ? `<p class="muted">At scale: ${esc(n.scale)}</p>` : ''}<p>${STATES.filter(s => of(n.items, s).length).map(s => `${of(n.items, s).length} ${SAID[s]}`).join(', ')}</p>${next ? `<p class="muted">Next: ${esc(next.title)}</p>` : ''}`;
  },
  p: id => { const p = D.phases[phaseAt.get(id)]; return `<b>${esc(id)} ${esc(p.title)}</b><p>${say(p.goal)}</p>${p.done ? `<p class="muted">Done when ${say(p.done)}</p>` : ''}${p.met ? `<p><span class="pill s-built">met</span> ${say(p.met)}</p>` : ''}`; },
  s: s => `<b>${plural(of(items, s).length, 'item')} ${SAID[s]}</b>${s === 'ready' ? `<p class="muted">The one that opens most: ${esc(byWeight(of(items, s))[0].title)}</p>` : ''}`,
  d: id => { const n = D.notes.find(x => x.id === id); return `<b>${esc(n.title)}</b>${n.points.map(p => `<p>${say(p)}</p>`).join('')}`; },
  l: k => `<b>${esc(levels[+k].name)}</b><p>${say(levels[+k].text)}</p>`,
  e: (a, b) => { const A = nodes.get(a), B = nodes.get(b); if (!A || !B) return ''; const l = between(A, B); if (!l.length) return ''; const i = byWeight(l)[0], n = needs.get(i.id).find(x => home0(byId.get(x)) === A); return `<b>${plural(l.length, 'item')} of ${esc(B.name)} ${l.length === 1 ? 'needs' : 'need'} an item of ${esc(A.name)}</b><p class="muted">For instance <span class="id">${esc(i.id)}</span> needs <span class="id">${esc(n)}</span></p>`; },
};

/* what is lit: items, circles, and the lines that end at them; and the links of a single item */
const light = f => {
  svg.classList.toggle('dim', !!f);
  svg.querySelector('.rm-links').innerHTML = '';
  for (const c of svg.querySelectorAll('.rm-c')) { const ids = (c.dataset.i || c.dataset.r).split(' '); c.classList.toggle('lit', !!f && ids.some(i => f.items.has(i))); c.classList.toggle('self', !!f && !!f.self && ids.some(i => f.self.includes(i))); }
  for (const n of svg.querySelectorAll('.rm-n')) n.classList.toggle('lit', !!f && (f.nodes || new Set()).has(n.dataset.n));
  for (const p of svg.querySelectorAll('.rm-p')) p.classList.toggle('lit', !!f && (f.phases || new Set()).has(p.dataset.p));
  for (const s of svg.querySelectorAll('.rm-s')) s.classList.toggle('lit', !!f && (f.states || new Set()).has(s.dataset.s));
  for (const e of svg.querySelectorAll('.rm-e')) e.classList.toggle('lit', !!f && !!f.edge && f.edge(e.dataset.a, e.dataset.b));
  if (f && f.self) {
    const line = (a, b, cls) => { const p = place.get(a), q = place.get(b); if (!p || !q) return ''; const dy = q[1] - p[1], bow = Math.abs(dy) < 24 ? -26 : dy / 2; return `<path class="${cls}" d="M${p[0]} ${p[1]}C${p[0]} ${p[1] + bow} ${q[0]} ${q[1] - (Math.abs(dy) < 24 ? 26 : bow)} ${q[0]} ${q[1]}"/>`; };
    svg.querySelector('.rm-links').innerHTML = f.self.flatMap(i => [...needs.get(i).map(n => line(n, i, 'up')), ...opens.get(i).map(n => line(i, n, 'down'))]).join('');
  }
};
const FOCUS = {
  i: ids => { const self = ids.split(' '), all = new Set(self.flatMap(i => [i, ...above(i), ...below(i)])); const at = new Set([...all].map(i => home0(byId.get(i))).filter(Boolean).map(n => n.key)); return { self, items: all, nodes: at, phases: new Set(self.map(i => byId.get(i).phase)), states: new Set(), edge: () => false }; },
  n: key => { const n = nodes.get(key), { up, down } = around(n); return { items: new Set([...n.items.map(i => i.id), ...unitsOf(n).map(u => u.i.id)]), nodes: new Set([key, ...up.map(x => x.key), ...down.map(x => x.key)]), phases: new Set(n.items.map(i => i.phase)), edge: (a, b) => a === key || b === key }; },
  p: id => { const l = items.filter(i => i.phase === id); return { items: new Set(l.map(i => i.id)), nodes: new Set(l.map(home0).filter(Boolean).map(n => n.key)), phases: new Set([id]) }; },
  s: s => { const l = of(items, s); return { items: new Set(l.map(i => i.id)), nodes: new Set(l.map(home0).filter(Boolean).map(n => n.key)), states: new Set([s]) }; },
};
FOCUS.r = FOCUS.i;
const rest = () => light(pinned ? FOCUS[pinned[0]](pinned[1]) : null);

const target = el => { const t = el && el.closest && el.closest('[data-i],[data-r],[data-n],[data-p],[data-s],[data-d],[data-l],.rm-e'); if (!t || !fig.contains(t)) return null; const d = t.dataset; for (const k of ['i', 'r', 'n', 'p', 's', 'd', 'l']) if (d[k] !== undefined) return { el: t, k, id: d[k], key: k + ':' + d[k] }; return { el: t, k: 'e', a: d.a, b: d.b, key: 'e:' + d.a + d.b }; };
const near = t => t.k === 'i' || t.k === 'r' ? t.id.split(' ').flatMap(i => [i, ...needs.get(i), ...opens.get(i)]) : FOCUS[t.k] ? [...FOCUS[t.k](t.id).items] : [];
const put = (px, py) => {
  const b = fig.getBoundingClientRect(), w = tip.offsetWidth, h = tip.offsetHeight;
  if (!current.side) {
    const s = svg.getBoundingClientRect(), at = near(current).map(i => place.get(i)).filter(Boolean).map(p => [s.left + p[0], s.top + p[1]]);
    let best = null;
    for (const [sx, sy] of [[1, 1], [-1, 1], [1, -1], [-1, -1]]) {
      const l = sx > 0 ? px + 14 : px - 14 - w, u = sy > 0 ? py + 16 : py - 12 - h;
      const out = Math.max(0, b.left + 6 - l) + Math.max(0, l + w + 6 - b.right) + Math.max(0, 6 - u) + Math.max(0, u + h + 6 - innerHeight);
      const cost = out * 50 + at.filter(p => p[0] > l - 5 && p[0] < l + w + 5 && p[1] > u - 5 && p[1] < u + h + 5).length;
      if (!best || cost < best[0]) best = [cost, sx, sy];
    }
    current.side = best.slice(1);
  }
  const [sx, sy] = current.side, l = sx > 0 ? px + 14 : px - 14 - w, u = sy > 0 ? py + 16 : py - 12 - h;
  tip.style.left = Math.max(6, Math.min(b.width - w - 6, l - b.left)) + 'px';
  tip.style.top = u - b.top + 'px';
};
const show = (t, px, py) => {
  if (!t) { current = null; tip.hidden = true; rest(); return; }
  if (!current || current.key !== t.key) {
    current = t;
    const html = t.k === 'e' ? TIPS.e(t.a, t.b) : TIPS[t.k](t.id);
    tip.innerHTML = html; tip.hidden = !html;
    if (FOCUS[t.k]) light(FOCUS[t.k](t.id)); else rest();
  }
  if (!tip.hidden) put(px, py);
};
const centre = el => { const r = el.getBoundingClientRect(); return [r.left + Math.min(r.width, 60), r.top + r.height / 2]; };

const pin = (k, id) => { pinned = pinned && pinned[0] === k && pinned[1] === id ? null : [k, id]; clear.hidden = !pinned; rest(); fig.dispatchEvent(new CustomEvent('pinned', { detail: pinned })); };

const visit = h => { if (window.page) page.visit(h); else location.hash = h; };
/* the keyboard: the figure is one stop of the Tab key, and the arrow keys go to the nearest part in their direction */
let stop = null;
const parts = () => [...svg.querySelectorAll('[role="button"]')];
const settle = el => { stop = target(el).key; for (const x of parts()) x.setAttribute('tabindex', x === el ? 0 : -1); };
const toward = (from, [dx, dy]) => {
  const mid = el => { const r = (el.querySelector('circle') || el).getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; }, [x0, y0] = mid(from);
  let best = null;
  for (const el of parts()) { const [x, y] = mid(el), along = (x - x0) * dx + (y - y0) * dy, off = Math.abs((x - x0) * dy) + Math.abs((y - y0) * dx); if (el !== from && along > 3 && (!best || along + 2.5 * off < best[0])) best = [along + 2.5 * off, el]; }
  return best && best[1];
};

const paint = () => {
  const inner = box.clientWidth || fig.clientWidth - 28, W = Math.max(880, Math.min(document.fullscreenElement === fig ? 1500 : 1400, Math.floor(inner)));
  if (W === drawn) return;
  drawn = W;
  const d = draw(W, PAGE, getComputedStyle(document.body).fontFamily, true);
  box.innerHTML = d.body; svg = box.querySelector('svg'); place = d.place; current = null; tip.hidden = true;
  settle(parts().find(x => target(x).key === stop) || parts()[0]);
  rest();
};
paint();
new ResizeObserver(() => requestAnimationFrame(paint)).observe(box);
addEventListener('typeset', () => { drawn = 0; paint(); });

box.addEventListener('pointermove', e => { if (e.pointerType !== 'touch') show(target(e.target), e.clientX, e.clientY); });
box.addEventListener('pointerleave', e => { if (e.pointerType !== 'touch') show(null); });
box.addEventListener('focusin', e => { const t = target(e.target); if (!t || !e.target.matches('[role="button"]')) return; settle(e.target); if (e.target.matches(':focus-visible')) show(t, ...centre(t.el)); });
box.addEventListener('focusout', () => show(null));
let touched = null;                                 // on a touch screen the first tap shows, the second goes
box.addEventListener('pointerdown', e => { touched = e.pointerType === 'touch' ? (current && current.key) || '' : null; });
fig.addEventListener('click', e => {
  const act = e.target.closest('[data-act]');
  if (act) { if (act.dataset.act === 'full') document.fullscreenElement === fig ? document.exitFullscreen() : fig.requestFullscreen(); else { pinned = null; clear.hidden = true; rest(); fig.dispatchEvent(new CustomEvent('pinned', { detail: null })); } return; }
  if (!box.contains(e.target)) return;
  const t = target(e.target);
  if (touched !== null && (!t || t.key !== touched) && t && t.k !== 'n') { e.preventDefault(); show(t, e.clientX, e.clientY); if (t.k === 'i' || t.k === 'r') return; }
  if (!t) { show(null); return; }
  if (t.k === 'n') visit('guide-' + t.id);
  else if (t.k === 'p' || t.k === 's') pin(t.k, t.id);
  else if (t.k === 'r') visit(t.id.split(' ')[0]);
  else if (t.k === 'd') visit(t.id);
});
box.addEventListener('keydown', e => {
  const t = target(e.target), dir = { ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowDown: [0, 1], ArrowUp: [0, -1] }[e.key];
  if (t && dir && e.target.matches('[role="button"]')) { e.preventDefault(); const to = toward(e.target, dir); if (to) to.focus(); return; }
  if (t && (e.key === 'Enter' || e.key === ' ') && 'nps'.includes(t.k)) { e.preventDefault(); if (t.k === 'n') visit('guide-' + t.id); else pin(t.k, t.id); }
});
fig.addEventListener('keydown', e => { if (e.key === 'Escape' && !document.fullscreenElement) { if (!tip.hidden) show(null); else if (pinned) { pinned = null; clear.hidden = true; rest(); } } });
document.addEventListener('fullscreenchange', () => { full.textContent = document.fullscreenElement === fig ? 'leave full screen' : 'full screen'; drawn = 0; requestAnimationFrame(paint); });
window.roadmap = { D, V, nodes, items, byId, state, of, above, below, needs, met, rank, areaOf, areas, units, rungs, rules, hueOf, hue: n => n.kind === 'track' ? 'purple' : n.n === BESIDE ? 'grey' : hueOf(n.main),
  SPINE, FORK, ASIDE, AFTER, BESIDE, FLOW, TIPS, fig, square: (x, y, s, st, more) => square(PAGE, x, y, s, st, more), light: f => light(f), rest: () => rest(), SAID, STATES, esc, plural };      // for page.js
})();
