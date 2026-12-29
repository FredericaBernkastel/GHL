/* The page around the figure: every circle opens to a sheet, on which the argument stands in the column and what has
   come of it in the margin; the same facts as lists; one address for each thing. Everything is computed from the two
   JSON blocks and the text of the guide. The figure (window.roadmap) and the engine of the pictures (window.guide)
   have run before this. */
(() => {
'use strict';
const F = window.roadmap, G = window.guide;
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const { D, V, nodes, items: live, byId, state, of, above, below, needs, met, rank, areaOf, areas, units, hue, SAID, STATES, esc, plural } = F;
const M = D.meta || {}, NAME = M.name || 'Development plan', TOOL = 'python ' + (M.tool || 'plan.py'), MARK = M.marker || 'plan:';
const phases = D.phases || [], decisions = D.decisions || [], externals = D.externals || [], notes = D.notes || [], risks = D.risks || [], reuse = D.reuse || [], modules = D.modules || [], reqs = D.reqs || [];
const all = D.items || [], cut = all.filter(i => i.state === 'cut');
const still = matchMedia('(prefers-reduced-motion:reduce)').matches;
const push = (m, k, v) => { m.has(k) ? m.get(k).push(v) : m.set(k, [v]); };
const STORE = 'development-plan:' + NAME, store = (k, v) => { try { if (v === undefined) return JSON.parse(localStorage.getItem(STORE + k)); localStorage.setItem(STORE + k, JSON.stringify(v)); } catch (e) {} return null; };
const index = l => new Map(l.map(x => [x.id, x]));
const decision = index(decisions), external = index(externals), note = index(notes), risk = index(risks), taken = index(reuse), module = index(modules), req = index(reqs), phase = index(phases), itemAny = index(all);
const day = t => String(t || '').slice(0, 10);
const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
const said = t => { const m = /^(\d{4})-(\d\d)-(\d\d)/.exec(t || ''); return m ? `${+m[3]} ${MONTHS[m[2] - 1]}${m[1] === String(new Date().getFullYear()) ? '' : ' ' + m[1]}` : ''; };
const listed = l => l.length < 2 ? l.join('') : l.slice(0, -1).join(', ') + ' and ' + l[l.length - 1];

/* ---- words: code, superscripts, and the little TeX that the paper's quotations carry ---- */
const TEX = { partial: '∂', ge: ' ≥ ', le: ' ≤ ', lt: ' < ', gt: ' > ', lvert: '|', rvert: '|', sigma: 'σ', varphi: 'φ', phi: 'φ', iota: 'ι', lambda: 'λ', in: ' ∈ ', to: ' → ', Phi: 'Φ', nu: 'ν', kappa: 'κ', theta: 'θ', Delta: 'Δ', psi: 'ψ', Pi: 'Π', lceil: '⌈', rceil: '⌉', lfloor: '⌊', rfloor: '⌋', setminus: ' ∖ ', ast: '∗', circ: ' ∘ ', ell: 'ℓ', approx: ' ≈ ', cdot: ' · ', times: ' × ', pm: '±', lor: ' ∨ ', land: ' ∧ ', lnot: '¬', oplus: ' ⊕ ', subset: ' ⊂ ', subseteq: ' ⊆ ', nsubseteq: ' ⊈ ', cup: ' ∪ ', cap: ' ∩ ', ne: ' ≠ ', dots: '…', ldots: '…', cdots: '⋯', infty: '∞', alpha: 'α', beta: 'β', gamma: 'γ', delta: 'δ', epsilon: 'ε', mu: 'μ', pi: 'π', rho: 'ρ', tau: 'τ', omega: 'ω', Sigma: 'Σ', Gamma: 'Γ', Omega: 'Ω', sum: '∑', quad: '\u2003', qquad: '\u2003\u2003' };
const mathOf = s => {
  let k = 0;
  const until = end => { let out = ''; while (k < s.length && s[k] !== end) out += atom(); k++; return out; };
  const group = () => { while (s[k] === ' ') k++; if (s[k] !== '{') return atom(); k++; return until('}'); };
  const atom = () => {
    const c = s[k];
    if (c === '\\') {
      const w = /^\\([a-zA-Z]+|[^])/.exec(s.slice(k))[1]; k += w.length + 1;
      if (/^(text|mathrm|operatorname|mathit|mathbf)$/.test(w)) { const a = s.indexOf('{', k), b = s.indexOf('}', a), t = s.slice(a + 1, b); k = b + 1; return esc(t); }
      if (w === ',' || w === ';' || w === ':') return '\u2009'; if (w === ' ') return ' ';
      if (/^([bB]ig[lr]?|left|right)$/.test(w)) return '';
      if (w === 'frac') { const a = group(), b = group(); return `<span class="frac"><span>${a}</span><span>${b}</span></span>`; }
      if (w === 'begin') { const a = s.indexOf('}', k), name = s.slice(k + 1, a), end = s.indexOf(`\\end{${name}}`, a), body = s.slice(a + 1, end); k = end + name.length + 6; return `<span class="cases">${body.split(/\\cr|\\\\/).map(r => r.split('&').map(c => `<span>${mathOf(c)}</span>`).join('')).join('')}</span>`; }
      if (w === '{' || w === '}') return w;
      return TEX[w] !== undefined ? esc(TEX[w]) : /^(log|min|max|gcd|mod|lcm)$/.test(w) ? w + (/[\s\w(]/.test(s[k] || '') ? '\u2009' : '') : esc(w);
    }
    k++;
    if (c === '^') return `<sup>${group()}</sup>`;
    if (c === '_') return `<sub>${group()}</sub>`;
    if (c === '{') return '{' + until('}') + '}';
    if (c === "'") return '′';
    if (c === '-') return '−';
    if (c === '=' || c === '+') return ` ${c} `;
    return /[A-Za-z]/.test(c) ? `<i>${c}</i>` : esc(c);
  };
  let out = '';
  while (k < s.length) out += atom();
  return out.replace(/ {2,}/g, ' ').replace(/<\/i><i>/g, '').trim();
};
const tex = s => `<span class="nb">${mathOf(s)}</span>`;
const UP = '⁰¹²³⁴⁵⁶⁷⁸⁹', sup = s => s.replace(/[⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻]+/g, m => `<sup>${[...m].map(c => c === '⁺' ? '+' : c === '⁻' ? '−' : UP.indexOf(c)).join('')}</sup>`);
const say = v => String(v ?? '').replace(/\[\[(\d+)\]\]/g, '[$1]').split(/(`[^`]+`|\$[^$]+\$)/).map(p => p.length > 2 && p[0] === '`' ? `<code>${esc(p.slice(1, -1))}</code>` : p.length > 2 && p[0] === '$' ? tex(p.slice(1, -1)) : sup(esc(p))).join('');
const plain = v => String(v ?? '').replace(/`/g, '').replace(/\$([^$]+)\$/g, '$1');
/* A passage of the paper, or some of its statements. The plan sets a mark of omission between any two statements that it
   quotes; build.py says at which of them nothing is left out. What has TeX outside of $ stood as a formula by itself. */
const JOINTS = JSON.parse($('#quote-joints').textContent);
const passage = (r, from = 1, to = Infinity) => {
  const f = JOINTS[r.id] || ''; let out = '', before = '';
  const begins = s => /^[a-zα-ω]/.test(s) ? '… ' : '';      // a passage that begins within a sentence
  (r.quote || '').split(/(?<!\\text\{) … /).forEach((s, k) => {
    if (k + 1 < from || k + 1 > to) return;
    const formula = /\\/.test(s.replace(/\$[^$]+\$/g, '')), m = /^(.*?)(?:[ .,:]*\\qquad *\((\d+)\))?$/.exec(s);
    out += (!out || formula || before === 'formula' ? '' : f[k - 1] === '1' ? ' ' : ' … ') + (formula ? `<span class="eq"><span>${mathOf(m[1])}</span>${m[2] ? `<span class="no">(${m[2]})</span>` : ''}</span>` : (out ? '' : begins(s)) + say(s)); before = formula ? 'formula' : 'words';
  });
  return out;
};
const cap = s => s.charAt(0).toUpperCase() + s.slice(1);
const stop = s => /[.!?]$/.test(s) ? s : s + '.';

/* ---- what follows from the facts, by the rules plan.py computes with ---- */
const wants = new Map();                              // what -> the unbuilt items that name it as a need
for (const i of live) if (i.state !== 'built') for (const n of i.needs || []) push(wants, n, i.id);
const holds = (() => { const known = new Map(); return id => {
  if (!known.has(id)) { const seen = new Set(), todo = [...(wants.get(id) || [])]; while (todo.length) { const n = todo.shift(); if (n === id || seen.has(n)) continue; seen.add(n); todo.push(...(wants.get(n) || [])); } known.set(id, [...seen]); }
  return known.get(id);
}; })();
const far = (() => { const known = new Map(); const f = id => {      // how many items have to be built first, one after another
  if (!known.has(id)) { known.set(id, 0); const i = byId.get(id); known.set(id, i.state === 'built' ? -1 : Math.max(0, ...needs.get(id).filter(n => byId.get(n).state !== 'built').map(n => f(n) + 1))); }
  return known.get(id);
}; return f; })();
const farthest = Math.max(0, ...live.map(i => far(i.id)));
const chainTo = id => { const l = needs.get(id).filter(n => byId.get(n).state !== 'built'); return l.length ? [...chainTo(l.sort((a, b) => far(b) - far(a))[0]), id] : [id]; };
const weight = i => holds(i.id).length;
const areaAt = new Map((D.areas || []).map((a, n) => [a.id, n]));
const byPlan = (a, b) => rank(a) - rank(b) || (areaAt.get(areaOf(a)) ?? 99) - (areaAt.get(areaOf(b)) ?? 99);
const byWeight = (a, b) => rank(a) - rank(b) || weight(b) - weight(a);
const byDay = (a, b) => (builtOn.get(b.id) || '').localeCompare(builtOn.get(a.id) || '') || byPlan(a, b);
const governs = (row, i) => (row.for || []).some(f => f === i.id || f === areaOf(i) || f === i.phase || (i.touches || []).includes(f));
const proof = new Map((V.evidence || []).map(e => [e.id, e.by || []])), lastRun = [...proof.values()].flat().reduce((m, e) => (e.on || '') > m ? e.on : m, '');
const LOG = (() => {                                  // the log's commits, and after them what this version of the page changed
  const h = V.history || [], was = new Map(); for (const r of h) for (const [i, , to] of r.changes || []) to === 'removed' ? was.delete(i) : was.set(i, to);
  const now = new Map(all.map(i => [i.id, i.state || 'open'])), ch = [...now].filter(([i, x]) => was.get(i) !== x).map(([i, x]) => [i, was.get(i) ?? null, x]).concat([...was].filter(([i]) => !now.has(i)).map(([i, x]) => [i, x, 'removed']));
  const l = (h[h.length - 1] || {}).on || '';
  return ch.length ? [...h, { on: lastRun > l ? lastRun : l || lastRun, changes: ch }] : h;
})();
const past = new Map();
for (const r of LOG) for (const [i, was, to] of r.changes || []) push(past, i, `${was === null ? 'added' + (to === 'open' ? '' : ', ' + to) : to} on ${said(r.on)}`);
const builtOn = new Map(); for (const r of LOG) for (const [i, , to] of r.changes || []) to === 'built' ? builtOn.set(i, r.on) : builtOn.delete(i);
const brief = t => said(t).replace(/^(\d+ \w{3})\w*/, '$1');
const answers = new Map();                            // statement of the paper -> the items that answer it
for (const i of all) for (const r of i.answers || []) push(answers, r, i);
const askedOf = r => (answers.get(r.id) || []).filter(i => i.state !== 'cut');
const held = r => { if (r.aside) return 'aside'; const l = askedOf(r), b = of(l, 'built').length; return !l.length ? 'none' : b === l.length ? 'built' : b || of(l, 'partial').length ? 'partial' : 'planned'; };
const picked = d => ((d.options || [])[d.pick] || [''])[0];
const chosen = d => [picked(d), d.said].filter(Boolean).map(x => x.replace(/\.$/, '')).join('. ');
const dstate = d => d.state || 'open', DSAID = { open: 'open', assumed: 'assumed, to be confirmed', decided: 'decided', done: 'provided' };
const open = decisions.filter(d => dstate(d) === 'open'), assumed = decisions.filter(d => dstate(d) === 'assumed'), decided = decisions.filter(d => dstate(d) === 'decided'), wanted = externals.filter(x => x.state !== 'done');

/* ---- the paper's sections by the numbers it gives them: V-A and not a-correctness ---- */
const sections = [], secOf = new Map(), byNumber = new Map();
{ let top = '';
  for (const s of V.spec || []) {
    const n = /^([IVX]+)\. (.*)/.exec(s.title), l = /^([A-Z])\. (.*)/.exec(s.title), sub = l && s.level > 2;
    if (n && !sub) top = n[1];
    const no = sub ? `${top}-${l[1]}` : n ? n[1] : '', x = { ref: s.ref, no, name: sub ? l[2] : n ? n[2] : s.level === 1 ? 'Title, abstract and status' : s.title, level: s.level, unread: s.unread || [], reqs: [], sub: [] };
    if (no) byNumber.set(no, s.ref);
    secOf.set(s.ref, x); if (sub) sections[sections.length - 1].sub.push(x); else sections.push(x);
  }
  for (const r of reqs) if (secOf.has(r.at)) secOf.get(r.at).reqs.push(r);
}
const loose = reqs.filter(r => !secOf.has(r.at));
const secName = ref => { const s = secOf.get(ref); return !s ? 'said since' : s.no ? '§' + s.no : s.name; };

/* ---- marks: a square is an item, a circle a step or a track, a diamond a question to a person ---- */
const sq = i => `<i class="sq ${i.state === 'cut' ? 'cut' : state(i)}"></i>`;
const dia = d => `<i class="dia ${external.has(d.id) ? d.state === 'done' ? 'done' : 'open' : dstate(d)}"></i>`;
const squares = l => `<span class="sqs">${l.map(i => `<a href="#${esc(i.id)}" data-i="${esc(i.id)}" tabindex="-1" aria-hidden="true">${sq(i)}</a>`).join('')}</span>`;
const f1 = v => Math.round(v * 10) / 10;
const toned = (st, w = 1) => `fill="var(--m-${st})" stroke="var(--m-${st}-l)" stroke-width="${w}"`;
const arc = (x, y, r, share, w) => { if (share <= 0) return ''; if (share >= 1) return `<circle cx="${x}" cy="${y}" r="${r}" fill="none" stroke="var(--m-built-m)" stroke-width="${w}"/>`; const a = 2 * Math.PI * share - Math.PI / 2; return `<path d="M${x} ${y - r}A${r} ${r} 0 ${share > .5 ? 1 : 0} 1 ${f1(x + r * Math.cos(a))} ${f1(y + r * Math.sin(a))}" fill="none" stroke="var(--m-built-m)" stroke-width="${w}" stroke-linecap="round"/>`; };
const share = l => l.length ? of(l, 'built').length / l.length : 0;
const circle = (n, r) => { const h = hue(n), w = r > 18 ? 3.6 : r > 11 ? 2.4 : 2, s = 2 * (r + 2), c = r + 2; return `<svg class="circ" width="${s}" height="${s}" viewBox="0 0 ${s} ${s}" aria-hidden="true"><circle cx="${c}" cy="${c}" r="${r}" fill="var(--rm-${h})" stroke="var(--rm-${h}-l)" stroke-width="1.5"/>${arc(c, c, r, share(n.items), w)}<text x="${c}" y="${f1(c + r * .37)}" font-size="${f1(r * (r > 18 ? .92 : 1.08))}" text-anchor="middle" fill="var(--rm-${h}-t)">${esc(n.n)}</text></svg>`; };
const wire = (n, k, w) => { const p = Math.min(w / n, w / 3.4), s = p - Math.max(1, p * .14), h = Math.max(s, w * .5), x = (w - n * p) / 2; return `<svg class="circ" width="${w}" height="${w}" viewBox="0 0 ${w} ${w}" aria-hidden="true">${[...Array(n)].map((_, i) => { const a = x + i * p, y = (w - s) / 2, on = i === k; return `<rect x="${f1(a)}" y="${f1(y)}" width="${f1(s)}" height="${f1(s)}" rx="${f1(s * .16)}" fill="${on ? 'var(--on)' : 'var(--rm-yellow)'}" stroke="${on ? 'var(--on-l)' : 'var(--rm-yellow-l)'}" stroke-width="${w > 30 ? 1.1 : .8}"/>${s > 6 ? `<path d="M${f1(a + s * .34)} ${f1(y + s * .27)}L${f1(a + s * .7)} ${f1(y + s / 2)}L${f1(a + s * .34)} ${f1(y + s * .73)}Z" fill="${on ? 'var(--on-t)' : 'var(--rm-yellow-l)'}"/>` : ''}`; }).join('')}</svg>`; };   // the chapters of a part as the cells of a wire, with the pulse at this one
const stripMark = s => `<svg class="circ" width="${s}" height="${s}" viewBox="0 0 20 20" aria-hidden="true">${[['pink', 1, 5.4], ['blue', 7.4, 5.4], ['purple', 13.8, 5.4]].map(([h, x, w]) => `<rect x="${x}" y="3.4" width="${w}" height="13.2" rx="1.6" fill="var(--rm-${h})" stroke="var(--rm-${h}-l)" stroke-width="1.1"/>`).join('')}</svg>`;
const awayMark = s => `<svg class="circ" width="${s}" height="${s}" viewBox="0 0 20 20" aria-hidden="true"><path d="M1 10H13" fill="none" stroke="var(--rm-green-l)" stroke-width="1.8" stroke-dasharray="3.4 2.4"/><path d="M12.4 5.6L19 10L12.4 14.4Z" fill="var(--rm-green-l)"/></svg>`;

/* ---- the places: a chapter of the guide, a circle of the figure, or both ---- */
const parts = [], places = [], placeAt = new Map();
for (const line of $('#guide-text').textContent.replace(/<!--[\s\S]*?-->/, '').split('\n')) {
  if (line.startsWith('# ')) parts.push({ title: line.slice(2).trim(), places: [] });
  else if (line.startsWith('## ')) {
    const [id, key, title, summary] = line.slice(3).split('|').map(s => s.trim()), part = parts[parts.length - 1], node = nodes.get(key);
    const p = { id, node, title, summary, part, lines: [], items: node ? node.items : [], areas: new Set(node ? node.areas : []) };
    part.places.push(p); places.push(p);
  } else if (places.length) places[places.length - 1].lines.push(line);
}
for (const n of nodes.values()) if (n.items.length && !places.some(p => p.node === n)) places.push({ id: n.key, node: n, title: n.name, summary: n.first, part: { title: 'Not in the text yet', places: [] }, lines: [], items: n.items, areas: new Set(n.areas) });
const ORDER = places.find(p => p.id === 'order') || places[places.length - 1], BEYOND = places.find(p => p.id === 'beyond') || ORDER, first = places.findIndex(p => p.node);
places.forEach((p, k) => {
  p.k = k; p.no = p.part.places.indexOf(p) + 1; p.words = p.lines.join(' ').split(/\s+/).length;
  p.hue = p.node ? hue(p.node) : p === ORDER ? 'grey' : p === BEYOND ? 'green' : 'yellow';
  p.over = p.node && p.node.kind === 'other' ? 'An area without a chapter' : p.node ? `${p.node.kind === 'track' ? 'Track' : 'Step'} ${p.node.n}, ${p.node.name}` : `${p.part.title}, ${p.no} of ${p.part.places.length}`;
  p.mark = r => p.node ? circle(p.node, r) : p === ORDER ? stripMark(2 * r) : p === BEYOND ? awayMark(2 * r) : wire(p.part.places.length, p.no - 1, 2 * r + (r > 18 ? 4 : 0));
  for (const a of p.areas) placeAt.set(a, p);
});
for (const i of all) if (!placeAt.has(areaOf(i))) { placeAt.set(areaOf(i), ORDER); ORDER.areas.add(areaOf(i)); }
ORDER.items = live.filter(i => placeAt.get(areaOf(i)) === ORDER);
const home = i => placeAt.get(areaOf(i));
const count = l => `${of(l, 'built').length} of ${l.length} built`;
const told = places.filter(p => p.lines.length);          // an area that nobody has written about yet has a sheet and no chapter
const minutes = Math.round(places.reduce((n, p) => n + p.words, 0) / 230 / 5) * 5;

/* ---- references: a mark, words, an address; point at it for a short answer, click to go ---- */
const itemRef = (i, extra = '') => `<a href="#${esc(i.id)}" data-i="${esc(i.id)}">${sq(i)}<span class="t">${say(i.title)}</span>${extra}</a>`;
const askRef = (d, extra = '') => `<a href="#${esc(d.id)}" data-d="${esc(d.id)}">${dia(d)}<span class="t">${say(d.title)}</span>${extra}</a>`;
const anyRef = (id, more = '') => byId.has(id) ? itemRef(byId.get(id), more) : decision.has(id) || external.has(id) ? askRef(decision.get(id) || external.get(id), more) : `<a href="#${esc(id)}">${esc(id)}</a>`;
const wrong = [];                                     // what the text points at and is not there
const refIn = (id, notes) => {
  const i = itemAny.get(id), d = decision.get(id) || external.get(id);
  if (i) { notes && notes.push(id); return `<a class="ref" href="#${esc(id)}" data-i="${esc(id)}">${sq(i)}<code>${esc(id)}</code></a>`; }
  if (d) { notes && notes.push(id); return `<a class="ref" href="#${esc(id)}" data-d="${esc(id)}">${dia(d)}<code>${esc(id)}</code></a>`; }
  if (note.has(id) || risk.has(id)) return `<a class="ref" href="#${esc(id)}" data-n="${esc(id)}"><code>${esc(id)}</code></a>`;
  wrong.push(id); return `<code>${esc(id)}</code>`;
};
const inline = (s, notes) => {
  const kept = [], keep = h => `\u0001${kept.push(h) - 1}\u0002`;
  s = s.replace(/\[([^\][]+)\]\((https:\/\/[^)\s]+)\)/g, (_, t, u) => keep(`<a href="${esc(u)}">${say(t)}</a>`)).replace(/`([^`]+)`/g, (_, c) => keep(`<code>${esc(c)}</code>`)).replace(/\[\[([^\]]+)\]\]/g, (_, id) => keep(refIn(id, notes)));
  s = sup(esc(s))
    .replace(/§([IVX]+(?:-[A-Z])?)/g, (m, k) => { const r = byNumber.get(k); if (!r) { wrong.push(m); return m; } return `<a class="nb" href="#sec-${esc(r)}" data-c="${esc(r)}">${m}</a>`; })
    .replace(/\b(D\d\d)\b/g, (m, d) => refIn(d, notes))
    .replace(/\*\*(.+?)\*\*/g, '<b>$1</b>').replace(/\*([^*\s](?:[^*]*[^*\s])?)\*/g, '<i>$1</i>');
  s = s.replace(/\u0001(\d+)\u0002/g, (_, n) => kept[+n]).replace(/\((<a class="ref"(?:(?!<\/a>)[^])*<\/a>)\)([.,;:]?)/g, '<span class="nb">($1)$2</span>');
  if (notes) notes.sort((a, b) => s.indexOf(`#${a}"`) - s.indexOf(`#${b}"`));
  return s;
};
const inMargin = ids => ids.length ? `<aside class="mn" aria-hidden="true">${[...new Set(ids)].map(id => { const i = itemAny.get(id), d = decision.get(id) || external.get(id); return i ? `<a href="#${esc(id)}" data-i="${esc(id)}" tabindex="-1">${sq(i)}<span><b>${say(i.title)}</b><br>${i.state === 'cut' ? 'cut' : SAID[state(i)]}</span></a>` : `<a href="#${esc(id)}" data-d="${esc(id)}" tabindex="-1">${dia(d)}<span><b>${say(d.title)}</b><br>${picked(d) ? say(picked(d)) + ', ' : ''}${external.has(id) ? 'to be provided' : dstate(d) === 'open' ? 'recommended, not decided' : dstate(d)}</span></a>`; }).join('')}</aside>` : '';
/* A line "::: says III-B-4 1-2" sets statements 1 and 2 of that passage of the paper beside the next paragraph or point,
   "::: state logic" how far that area is, "::: first N22" what a direction says is to be tried first, "::: risks K01 K05" what
   may go wrong, "::: ladder circuits" how far that ladder has been climbed. "::: wide" lets the next table run across the
   margin, as the pictures do. */
const BESIDE = {
  says: (id, which) => { const r = req.get(id); if (!r || !r.quote) { wrong.push('says ' + id); return ''; } const [a, b] = (which || '').split('-').map(Number); return `<blockquote class="mn says"><a class="at" href="#req-${esc(id)}" data-r="${esc(id)}">The paper, ${esc(secName(r.at))}</a>“${passage(r, a || 1, b || a || Infinity)}”</blockquote>`; },
  state: (id, _, p) => { const l = live.filter(i => areaOf(i) === id).sort((x, y) => rank(x) - rank(y)); if (!l.length) { wrong.push('state ' + id); return ''; } p.told.add(id); return `<aside class="mn part"><a href="#area-${esc(id)}">${esc((areas.get(id) || { title: id }).title)}</a> <span>${count(l)}</span>${squares(l)}</aside>`; },
  risks: (...ids) => `<aside class="mn part"><a href="#risks">Risks</a><div class="lst">${ids.flat().map(id => risk.has(id) ? `<a href="#${esc(id)}" data-n="${esc(id)}"><span></span><span>${esc(risk.get(id).title)}</span></a>` : (wrong.push('risk ' + id), '')).join('')}</div></aside>`,
  ladder: name => { const l = { circuits: F.rungs, rules: F.rules }[name]; if (!l || !l.length) { wrong.push('ladder ' + name); return ''; } const up = l.filter(g => g.items.every(i => i.state === 'built')).length; return `<aside class="mn part"><b>The ladder of ${esc(name)}</b> <span>${up} of ${l.length} rungs reached</span><div class="lst">${l.flatMap(g => g.items).map(i => itemRef(i)).join('')}</div></aside>`; },
  first: (id, _, p) => { const n = note.get(id), t = n && n.points.map(x => /First to try:\s*(.*)$/.exec(x)).find(Boolean); if (!t) { wrong.push('first ' + id); return ''; } p.ways.add(id); p.way = id; return `<aside class="mn first"><a href="#${esc(id)}" data-n="${esc(id)}">First to try</a> ${say(t[1])}</aside>`; },
};
const textOf = p => {
  let kept = '', wide = ''; const margin = notes => { const h = kept + inMargin(notes); kept = ''; return h; };
  const out = [], put = (html, notes = []) => out.push(`<div class="blk">${margin(notes)}${html}</div>`), lines = p.lines, beside = l => { if (l.trim() === '::: wide') { wide = ' across'; return true; } const m = /^::: (says|state|first|risks|ladder) (.+)$/.exec(l.trim()); if (!m) return false; const a = m[2].split(/\s+/); kept += m[1] === 'risks' ? BESIDE.risks(a) : BESIDE[m[1]](a[0], a[1], p); return true; };
  const cells = (l, notes) => l.trim().replace(/^\||\|$/g, '').split('|').map(c => inline(c.trim(), notes));
  p.stands = []; p.told = new Set(); p.ways = new Set(); p.way = '';
  for (let k = 0; k < lines.length;) {
    const l = lines[k], notes = [];
    if (!l.trim() || beside(l)) { k++; continue; }
    if (l.startsWith('::: ')) { const [kind, ...rest] = l.slice(4).trim().split(/\s+/); if (kind === 'items') p.stands.push(...rest.filter(id => itemAny.has(id) || !wrong.push(id))); else if (G.DEMOS[rest[0]]) out.push(`<div class="blk across"><figure class="demo" data-demo="${esc(rest[0])}"></figure></div>`); else wrong.push(l); k++; continue; }
    if (l.startsWith('|')) {
      const rows = []; while (k < lines.length && lines[k].startsWith('|')) rows.push(cells(lines[k++], notes));
      const num = rows.slice(2).every(r => r.slice(1).every(c => /^[\d.,\s]*$/.test(c)));
      out.push(`<div class="blk${wide}">${margin(notes)}<div class="tb"><table${num ? ' class="num"' : ''}><thead><tr>${rows[0].map(c => `<th scope="col">${c}</th>`).join('')}</tr></thead><tbody>${rows.slice(2).map(r => `<tr>${r.map(c => `<td>${c}</td>`).join('')}</tr>`).join('')}</tbody></table></div></div>`); wide = ''; continue;
    }
    const list = /^(?:- |\d+\. )/;
    if (list.test(l)) {
      const tag = l.startsWith('- ') ? 'ul' : 'ol'; let h = '';
      for (; k < lines.length && (list.test(lines[k]) || lines[k].startsWith('::: ') && beside(lines[k])); k++) if (list.test(lines[k])) { const own = [], t = inline(lines[k].replace(list, ''), own), way = p.way; p.way = ''; h += `<li${way && ` id="${esc(way)}"`}>${margin(own)}${t}</li>`; }      // a direction that the text tells has its address there
      out.push(`<div class="blk"><${tag}>${h}</${tag}></div>`); continue;
    }
    put(`<p>${inline(l, notes)}</p>`, notes); k++;
  }
  return out.join('');
};

/* ---- a short answer wherever one points ---- */
const TIPS = {
  i: id => itemAny.get(id).state === 'cut' ? `<b>${esc(itemAny.get(id).title)}</b><p class="muted">cut: ${say(itemAny.get(id).why)}</p>` : F.TIPS.i(id),
  d: id => { const d = decision.get(id), x = external.get(id), n = holds(id).length; return `<b>${say((d || x).title)}</b><span class="row"><span class="mono">${esc(id)}</span><span>${x ? x.state === 'done' ? 'provided' : 'to be provided' : DSAID[dstate(d)]}</span>${(d || x).by && !/decided|done/.test((d || x).state) ? `<span>needed by ${esc((d || x).by)}</span>` : ''}</span>${d ? `<p>${say(picked(d) ? (dstate(d) === 'open' ? 'Recommended: ' : '') + picked(d) : d.said)}</p>` : `<p>${say(x.about)}</p>`}${n ? `<p class="muted">${/decided|done/.test((d || x).state) ? `${plural(n, 'item')} still to be built rest${n === 1 ? 's' : ''} on it` : `holds up ${plural(n, 'item')}`}</p>` : ''}`; },
  n: id => { const n = note.get(id) || risk.get(id); return `<b>${esc(n.title)}</b>${(n.points || [n.plan]).slice(0, 1).map(p => `<p>${say(p)}</p>`).join('')}`; },
  p: id => { const p = places.find(x => x.id === id); return `<b>${esc(p.title)}</b><p class="muted">${esc(p.over)}</p><p>${esc(p.summary)}</p>${p.items.length ? `<p class="muted">${count(p.items)}</p>` : ''}`; },
  c: ref => { const s = secOf.get(ref), l = [s, ...s.sub].flatMap(x => x.reqs), a = l.filter(r => !r.aside); return `<b>${s.no ? `§${s.no} ` : ''}${esc(s.name)}</b><p>${a.length ? `${a.filter(r => held(r) === 'built').length} of ${plural(a.length, 'statement')} met` : 'nothing in it to be met'}${l.length - a.length ? `; ${l.length - a.length} set aside with a reason` : ''}</p>`; },
  r: id => { const r = req.get(id); return `<b>${secName(r.at)}</b><p>${say(r.gist || (r.quote || '').slice(0, 220) + ((r.quote || '').length > 220 ? ' …' : ''))}</p><p class="muted">${{ aside: 'set aside: ' + say(r.why), none: 'answered by nothing yet', built: 'met', partial: 'partly met', planned: 'planned' }[held(r)]}</p>`; },
  h: id => { const p = phase.get(id), l = live.filter(i => i.phase === id); return `<b>${esc(id)} ${esc(p.title)}</b><p>${say(p.goal)}</p><p class="muted">${count(l)}${p.done ? `. Done when ${say(p.done)}` : ''}</p>`; },
};
const tip = document.createElement('div'); tip.className = 'tiphost'; tip.hidden = true; document.body.append(tip);
let tipped = null;
const showTip = (el, x, y) => {
  const t = el && el.closest && !el.closest('.rm') && el.closest('[data-i],[data-d],[data-n],[data-p],[data-c],[data-r],[data-h]');
  if (!t || t.closest('dialog') || t.dataset.quiet !== undefined) { if (tipped) { tipped = null; tip.hidden = true; } return; }
  if (t !== tipped) { tipped = t; const k = ['i', 'd', 'n', 'p', 'c', 'r', 'h'].find(k => t.dataset[k] !== undefined); try { tip.innerHTML = TIPS[k](t.dataset[k]); tip.hidden = false; } catch (e) { tip.hidden = true; } }
  if (tip.hidden) return;
  const w = tip.offsetWidth, h = tip.offsetHeight, l = x + 14 + w > innerWidth - 8 ? x - 14 - w : x + 14, u = y + 18 + h > innerHeight - 8 ? y - 12 - h : y + 18;
  tip.style.left = Math.max(8, Math.min(l, innerWidth - w - 8)) + 'px'; tip.style.top = Math.max(8, u) + 'px';
};
document.addEventListener('pointermove', e => { if (e.pointerType !== 'touch') showTip(e.target, e.clientX, e.clientY); });
document.addEventListener('pointerleave', () => showTip(null));
document.addEventListener('scroll', () => showTip(null), { passive: true });
document.addEventListener('focusin', e => { if (e.target.matches(':focus-visible')) { const r = e.target.getBoundingClientRect(); showTip(e.target, r.left + Math.min(r.width, 40), r.bottom - 12); } });
document.addEventListener('focusout', () => showTip(null));

/* ---- the figure, small: where one is, what this needs and what needs it, and a way to every other chapter ---- */
const lead = places.slice(0, first), byNode = n => places.find(p => p.node === n);
const numbered = l => { const s = l.filter(n => n.kind === 'step'), t = l.filter(n => n.kind === 'track'), f = (x, w) => x.length ? [`${w}${x.length > 1 ? 's' : ''} ${listed(x.map(n => n.n).sort((a, b) => a - b))}`] : []; return listed([...f(s, 'step'), ...f(t, 'track')]); };
const Mini = (() => {
  const el = document.createElement('div'), step = n => nodes.get('s' + n);
  let W = 0, at = null, said = '';
  const draw = () => {
    const k = W / 440, r = Math.max(7.4, Math.min(9, 9 * Math.sqrt(k))), yS = 6, yUp = 31, ySp = 60, yFk = 89, yDn = 118, H = yDn + r + 3;
    const cp = 12.6 * k, cs = Math.min(10.6, cp - 1.4), x0 = lead.length * cp + 16 * k + r, X = new Map(), o = [];
    F.SPINE.forEach((n, i) => X.set('s' + n, [x0 + [0, 40, 80, 136][i] * k, ySp]));
    const x3 = X.get('s' + F.SPINE[2])[0], x4 = X.get('s' + F.FLOW)[0], xDrop = x3 + 36 * k, xFlow = x4 + 15 * k + 3;
    X.set('s' + F.ASIDE, [x0, yFk]); F.FORK.forEach((n, i) => X.set('s' + n, [x4 + i * 40 * k, yFk])); X.set('s' + F.AFTER, [x4 + 92 * k, yFk]); X.set('s' + F.BESIDE, [x4 + 92 * k, yDn]);
    const x7 = X.get('s' + F.AFTER)[0], tracks = [...nodes.values()].filter(n => n.kind === 'track' && n.items.length), used = new Map();
    const branch = t => { const [bx, by] = X.get('s' + t.after), m = used.get(t.after) || 0; used.set(t.after, m + 1); return [bx + (by === ySp ? 21 : 20) * k + 4 + m * (2 * r + 7 * k + 1), by]; };
    const lines = [], line = (d, a, b, c = 'var(--rm-edge)', dash = '') => lines.push({ d, a, b, c, dash });
    tracks.filter(t => !t.once).sort((a, b) => a.after - b.after || a.n - b.n).forEach(t => { const [bx, by] = branch(t), up = by === ySp; X.set(t.key, [bx, up ? yUp : yDn]); line(`M${f1(bx)} ${by}V${up ? yUp + r : yDn - r}`, 's' + t.after, t.key, 'var(--rm-purple-l)'); });
    tracks.filter(t => t.once).forEach((t, i) => X.set(t.key, [x0 + i * 30 * k, yDn]));
    [...nodes.values()].filter(n => n.kind === 'other' && n.items.length).forEach((n, i) => X.set(n.key, [r + 2 + i * 26 * k, yDn]));
    F.SPINE.forEach((n, i) => { if (i) line(`M${f1(X.get('s' + F.SPINE[i - 1])[0] + r)} ${ySp}H${f1(X.get('s' + n)[0] - r)}`, 's' + F.SPINE[i - 1], 's' + n); });
    line(`M${f1(lead.length * cp)} ${ySp}H${f1(x0 - r)}`, 'lead', 's0');
    const ring0 = x4 + 44 * k, q = 15.4 * k, rl = ring0 + (F.rungs.length - 1) * q, u0 = x7 + 28 * k, ul = u0 + (F.rules.length - 1) * q;
    line(`M${f1(x4 + r)} ${ySp}H${f1(rl)}`, 's4', 'r'); line(`M${f1(rl + 4)} ${ySp}H${f1(W - 8)}`, 'r', 'beyond', 'var(--rm-green-l)', '4 3');
    line(`M${f1(xDrop)} ${ySp}V${yFk - 6}Q${f1(xDrop)} ${yFk} ${f1(xDrop + 6)} ${yFk}H${f1(x4 - r)}`, 's3', 's' + F.FORK[0]);
    line(`M${f1(x0 + r)} ${yFk}H${f1(xDrop + 2)}`, 's1', 's' + F.FORK[0], 'var(--rm-edge)', '4 3');
    line(`M${f1(x4 + r)} ${yFk}H${f1(X.get('s' + F.FORK[1])[0] - r)}`, 's' + F.FORK[0], 's' + F.FORK[1]);
    const ym = (ySp + yFk) / 2 - 1; line(`M${f1(xFlow)} ${ySp}V${ym - 4}Q${f1(xFlow)} ${ym} ${f1(xFlow + 4)} ${ym}H${f1(x7 - 4)}Q${f1(x7)} ${ym} ${f1(x7)} ${ym + 4}V${yFk - r}`, 's4', 's' + F.AFTER);
    line(`M${f1(x7 + r)} ${yFk}H${f1(ul)}`, 's7', 'q');
    const me = at && at.node;
    for (const l of lines) { const on = me && (l.a === me.key || l.b === me.key); o.push(`<path d="${l.d}" fill="none" stroke="${l.c}" stroke-width="${on ? 2 : 1.3}"${l.dash ? ` stroke-dasharray="${l.dash}"` : ''}/>`); }
    const goal = (g, x, y) => { const full = g.items.every(i => i.state === 'built'); o.push(`<circle cx="${f1(x)}" cy="${y}" r="${f1(3.2 * Math.max(.8, k))}" fill="${full ? 'var(--m-built)' : 'var(--surface)'}" stroke="${full ? 'var(--m-built-l)' : 'var(--rm-blue-l)'}" stroke-width="1.4"/>`); };
    F.rungs.forEach((g, i) => goal(g, ring0 + i * q, ySp)); F.rules.forEach((g, i) => goal(g, u0 + i * q, yFk));
    const link = (p, body, hit) => o.push(`<a href="#guide-${esc(p.id)}" data-p="${esc(p.id)}" data-quiet="" tabindex="${p === (at || places[0]) ? 0 : -1}" aria-label="${esc(`${p.over}: ${p.title}`)}"${p === at ? ' aria-current="page"' : ''}>${body}${hit}</a>`);
    // the phases, for the chapter on the order of the work
    const w = (W - 7 * 2) / Math.max(1, phases.length);
    link(ORDER, phases.map((_, n) => `<rect x="${f1(n * (w + 2))}" y="${yS - 3}" width="${f1(w)}" height="6" rx="1.5" fill="var(--rm-${F.hueOf(n)})" stroke="var(--rm-${F.hueOf(n)}-l)" stroke-width=".9"/>`).join('') + (at === ORDER ? `<rect x="-3" y="${yS - 6}" width="${f1(W + 6)}" height="12" rx="3" fill="none" stroke="var(--fg)" stroke-width="1.6"/>` : ''), `<rect class="hit" x="0" y="${yS - 6}" width="${W}" height="14"/>`);
    lead.forEach((p, i) => { const x = i * cp + (cp - cs) / 2, y = ySp - cs / 2, on = p === at; link(p, `<rect class="body" x="${f1(x)}" y="${f1(y)}" width="${f1(cs)}" height="${f1(cs)}" rx="2" fill="var(--${on ? 'on' : 'rm-yellow'})" stroke="var(--${on ? 'on-l' : 'rm-yellow-l'})" stroke-width="1"/>${on ? `<rect x="${f1(x - 2.6)}" y="${f1(y - 2.6)}" width="${f1(cs + 5.2)}" height="${f1(cs + 5.2)}" rx="3.6" fill="none" stroke="var(--fg)" stroke-width="1.5"/>` : ''}<path d="M${f1(x + cs * .34)} ${f1(y + cs * .26)}L${f1(x + cs * .72)} ${ySp}L${f1(x + cs * .34)} ${f1(y + cs * .74)}Z" fill="${on ? 'var(--on-t)' : 'var(--rm-yellow-l)'}"/>`, `<rect class="hit" x="${f1(i * cp)}" y="${ySp - 14}" width="${f1(cp)}" height="28"/>`); });
    link(BEYOND, `<path class="body" d="M${W - 9} ${ySp - 4.2}L${W - 1} ${ySp}L${W - 9} ${ySp + 4.2}Z" fill="var(--rm-green-l)"${at === BEYOND ? ' stroke="var(--fg)" stroke-width="1.6"' : ''}/>`, `<rect class="hit" x="${f1(rl + 6)}" y="${ySp - 13}" width="${f1(W - rl - 4)}" height="26"/>`);
    for (const [key, [x, y]] of X) {
      const n = nodes.get(key), p = n && byNode(n); if (!p || !n.items.length) continue;
      const h = hue(n), on = n === me;
      link(p, `<circle class="body" cx="${f1(x)}" cy="${y}" r="${f1(r)}" fill="var(--rm-${h})" stroke="var(--rm-${h}-l)" stroke-width="1.3"/>${arc(f1(x), y, f1(r), share(n.items), 1.8)}<text x="${f1(x)}" y="${f1(y + r * .39)}" font-family="IBM Plex Sans,Segoe UI,sans-serif" font-size="${f1(r * 1.13)}" font-weight="700" text-anchor="middle" fill="var(--rm-${h}-t)">${esc(n.n)}</text>${on ? `<circle cx="${f1(x)}" cy="${y}" r="${f1(r + 3)}" fill="none" stroke="var(--fg)" stroke-width="1.6"/>` : ''}`, `<circle class="hit" cx="${f1(x)}" cy="${y}" r="${f1(Math.min(14, r + 4.5))}"/>`);
    }
    const next = k => me ? lines.filter(l => l[k === 'a' ? 'b' : 'a'] === me.key && nodes.has(l[k])).map(l => nodes.get(l[k])) : [], up = numbered(next('a')), down = numbered(next('b'));
    said = !me ? 'Point at a circle for its name.' : me.n === F.BESIDE && me.kind === 'step' ? 'Beside every step.' : me.kind === 'track' && me.once ? `Begins at once${me.joins && me.joins.size ? `; parts of it wait for step${me.joins.size > 1 ? 's' : ''} ${listed([...me.joins.keys()].sort())}` : ''}.` : [up && `After ${up}`, down && `${up ? 'leads' : 'Leads'} to ${down}`].filter(Boolean).join('; ').replace(/.$/, '$&.');
    el.innerHTML = `<svg width="${W}" height="${f1(H)}" viewBox="0 0 ${W} ${f1(H)}" role="group" aria-label="The programme, small: a way to every chapter">${o.join('')}</svg><p class="cap${me ? '' : ' hint'}">${esc(said)}</p>`;
  };
  const name = e => { const a = e.target.closest && e.target.closest('[data-p]'), c = el.querySelector('.cap'); if (!c) return; const p = a && places.find(x => x.id === a.dataset.p); const h = p ? `<b>${esc(p.over.replace(/,.*/, m => p.node ? m : ''))}</b> ${esc(p.node ? '' : p.title)}` : esc(said); c.innerHTML = p && p.node ? `<b>${esc(p.node.kind === 'track' ? 'Track' : 'Step')} ${esc(p.node.n)}, ${esc(p.node.name)}.</b> ${esc(p.title)}` : h; };
  el.addEventListener('pointerover', name); el.addEventListener('focusin', name); el.addEventListener('pointerleave', () => name({ target: el })); el.addEventListener('focusout', () => name({ target: el }));
  const fit = () => { const host = el.parentElement; if (!host) return; const w = Math.min(640, Math.floor(host.clientWidth)); if (w > 200 && (w !== W || el.dataset.at !== (at && at.id))) { W = w; el.dataset.at = at && at.id; draw(); } };
  new ResizeObserver(fit).observe(el);
  return { el, show(p, slot) { at = p; if (el.parentElement !== slot) slot.append(el); W = 0; fit(); } };
})();

/* ---- a sheet: the argument in the column, what has come of it in the margin, the work beneath ---- */
const letterOf = new Map(units.map(u => [u.i.id, u]));
const markOf = i => { const u = letterOf.get(i.id); if (!u) return sq(i); const h = F.hueOf(rank(i)), done = i.state === 'built'; return `<svg class="circ" width="20" height="20" viewBox="0 0 20 20" aria-hidden="true" style="margin:1px -5px -5px 0"><rect x=".7" y=".7" width="18.6" height="18.6" rx="3.6" fill="${done ? 'var(--m-built)' : `var(--rm-${h})`}" stroke="${done ? 'var(--m-built-l)' : `var(--rm-${h}-l)`}" stroke-width="1.2"/><text x="10" y="14.2" font-size="11.5" text-anchor="middle" fill="${done ? 'var(--m-built-t)' : `var(--rm-${h}-t)`}">${u.letter}</text></svg>`; };
const people = i => (i.needs || []).filter(n => !met(n) && (decision.has(n) || external.has(n)));
const stateBlock = p => {
  if (p === ORDER) return `<aside class="state"><div><p class="n"><b>${of(live, 'built').length}</b> of ${plural(live.length, 'item')} built</p><div class="byarea">${phases.map(x => `<a href="#phase-${esc(x.id)}" data-h="${esc(x.id)}" style="text-decoration:none">${esc(x.id)}</a>${squares(live.filter(i => i.phase === x.id).sort(byPlan))}`).join('')}</div></div></aside>`;
  if (!p.node) return p.stands.length ? `<aside class="state"><div><h3>What stands behind this chapter: ${of(p.stands.map(id => itemAny.get(id)).filter(i => i.state !== 'cut'), 'built').length || 'none'} of ${p.stands.length} built</h3><div class="short">${p.stands.map(id => itemRef(itemAny.get(id))).join('')}</div></div></aside>` : '';
  const l = p.items, begin = [...of(l, 'partial'), ...of(l, 'ready').sort(byWeight)], done = of(l, 'built').sort((a, b) => (builtOn.get(b.id) || '') > (builtOn.get(a.id) || '') ? 1 : -1), asks = [...new Set(of(l, 'waiting').flatMap(people))];
  const groups = [...p.areas].filter(a => !p.told.has(a)).map(a => [areas.get(a) || { title: a }, l.filter(i => areaOf(i) === a).sort((x, y) => rank(x) - rank(y))]).filter(([, x]) => x.length);      // an area told in the text has its squares there
  return `<aside class="state"><div><p class="n"><a href="#work-${esc(p.id)}"><b>${of(l, 'built').length}</b> of ${plural(l.length, 'item')} built</a></p>${groups.length && p.areas.size > 1 ? `<div class="byarea">${groups.map(([a, x]) => `<span>${esc(a.title)}</span>${squares(x)}`).join('')}</div>` : groups.length ? `<div style="margin-top:6px">${squares(groups[0][1])}</div>` : ''}</div>${begin.length ? `<div class="can"><h3 class="short"><span style="display:flex;justify-content:space-between;gap:12px"><span>${of(l, 'partial').length ? 'Begun, or ready to build' : 'Ready to build'}</span><span class="w" title="how many items wait for it">blocks</span></span></h3><div class="short">${begin.slice(0, 5).map(i => itemRef(i, `<span class="w">${weight(i) || ''}</span>`)).join('')}</div>${begin.length > 5 ? `<p class="more-than">and ${begin.length - 5} more</p>` : ''}</div>` : ''}${asks.length ? `<div class="can"><h3>Waiting for people</h3><div class="short">${asks.map(d => askRef(decision.get(d) || external.get(d))).join('')}</div></div>` : ''}${done.length ? `<div class="can"><h3>Built last</h3><div class="short">${done.slice(0, 3).map(i => itemRef(i, `<span class="w">${brief(builtOn.get(i.id))}</span>`)).join('')}</div>${done.length > 3 ? `<p class="more-than">and ${done.length - 3} before</p>` : ''}</div>` : ''}</aside>`;
};
const copyBtn = (text, label) => `<button type="button" class="btn" data-copy="${esc(text)}">${label}</button>`;
const order = i => `Build ${i.id}. Start with: ${TOOL} brief ${i.id}`;
const quoted = r => { const q = r.quote || '', at = `<a class="at" href="#req-${esc(r.id)}" data-r="${esc(r.id)}">${esc(secName(r.at))}</a>`; if (!q) return `<div class="said">all of ${at}</div>`; return q.length > 340 && r.gist ? `<details class="said"><summary>${say(stop(r.gist))} ${at} <span class="txt"></span></summary><p style="margin-top:6px">“${passage(r)}”</p></details>` : `<div class="said">“${passage(r)}” ${at}</div>`; };
const testOf = e => `<span class="held">${e.ok === false ? '<b style="color:var(--missing)">failed</b> ' : ''}<code>${esc(e.test || 'a test')}</code> <span class="muted">${esc(e.file)}${e.ok ? `, passed on ${said(e.on)}` : e.kind ? `, ${esc(e.kind)}` : ''}</span></span>`;
const kv = (t, h) => h ? `<div class="kv"><h4>${t}</h4>${h}</div>` : '';
const itemHTML = i => {
  const w = holds(i.id), an = (i.answers || []).map(r => req.get(r)).filter(Boolean), dec = decisions.filter(d => dstate(d) !== 'open' && ((i.needs || []).includes(d.id) || governs(d, i))), kn = [...notes, ...risks].filter(n => governs(n, i)), re = reuse.filter(r => governs(r, i)), ev = proof.get(i.id) || [], done = i.state === 'built', st = i.state === 'cut' ? 'cut' : state(i);
  const last = done ? brief(builtOn.get(i.id)) : '';
  return `<details class="it" id="${esc(i.id)}"><summary><span class="mk">${markOf(i)}</span><span class="t">${say(i.title)}<span class="sr">, ${st === 'cut' ? 'cut' : SAID[st]}</span></span><span class="m"><code>${esc(i.id)}</code><span class="ph">${esc(i.phase || '')}</span><span class="w">${done ? last && 'built ' + last : w.length || ''}</span>${TONGUE}</span></summary><div class="in2"><div class="l">${kv(st === 'cut' ? 'Outcome it would have had' : 'Outcome: what its test asserts', `<p class="out">${say(stop(cap(i.outcome || 'not written yet')))}</p>`)}${kv('Missing', i.missing && `<p>${say(i.missing)}</p>`)}${kv(st === 'cut' ? 'Why it was cut' : 'Why it is here', i.why && `<p>${say(i.why)}</p>`)}${kv('Note', i.note && `<p>${say(i.note)}</p>`)}${kv(`What the paper says of it`, an.length && `<div>${an.map(quoted).join('')}</div>`)}</div><div class="r">${kv('State', `<p>${st === 'cut' ? 'Cut' : cap(SAID[st])}${past.has(i.id) ? `<span class="muted">; ${esc(past.get(i.id).join(', '))}</span>` : ''}</p>`)}${kv('Needs', (i.needs || []).length && `<div class="lst">${i.needs.map(n => anyRef(n)).join('')}</div>`)}${kv(w.length === 1 ? 'One item waits for it' : `${w.length} items wait for it`, w.length && `<span class="sqs" data-holds="${esc(i.id)}"></span>`)}${kv('Held by', ev.length ? `<div>${ev.map(testOf).join('<br>')}</div>` : st === 'cut' ? '' : `<p class="muted">Nothing yet. A test holds it once it has <code>${esc(MARK + ' ' + i.id)}</code> in a comment above itself and was seen passing.</p>`)}${kv('Decided', dec.length && `<div class="lst">${dec.map(d => `<a href="#${esc(d.id)}" data-d="${esc(d.id)}">${dia(d)}<span>${say(d.title)} <span class="muted">${say(picked(d) || d.said)}</span></span></a>`).join('')}</div>`)}${kv('Bears on it', kn.length && `<p>${kn.map(n => `<a href="#${esc(n.id)}" data-n="${esc(n.id)}">${esc(n.title)}</a>`).join('; ')}</p>`)}${kv('Touches', (i.touches || []).length && `<p>${i.touches.map(t => module.has(t) ? `<a href="#module-${esc(t)}">${esc(module.get(t).title)}</a>` : `<code>${esc(t)}</code>`).join(', ')}</p>`)}${kv('To take from', re.length && `<p>${re.map(r => `<a href="#${esc(r.id)}">${say(r.title)}</a>`).join('; ')}</p>`)}${done || st === 'cut' ? '' : `<p>${copyBtn(order(i), 'Copy for an agent')}</p>`}<p class="muted small">Address: <a href="#${esc(i.id)}">#${esc(i.id)}</a></p></div></div></details>`;
};
const columns = (id = '') => `<span class="cols" title="blocks: how many items wait for it"><span>id</span><span>phase</span><span${id && ` id="${id}"`}>blocks</span></span>`;
const workOf = p => {
  const mine = all.filter(i => home(i) === p), groups = [...p.areas].map(a => [a, mine.filter(i => areaOf(i) === a).sort((x, y) => rank(x) - rank(y))]).filter(([, l]) => l.length);
  if (!mine.length || !p.node) return '';
  return `<section class="sec" id="work-${esc(p.id)}"><div class="hd"><div class="x"><h2>The work</h2><p>An item is one behaviour. It counts as built when a test that names it was seen passing.</p></div><div class="y">${columns()}</div></div>${groups.map(([a, l]) => { const about = plain((areas.get(a) || {}).about).split(' At scale: '); const mine = l.filter(i => i.state !== 'cut'), name = esc((areas.get(a) || { title: a }).title), rest = `${about[0] ? `<p class="ab">${esc(about[0])}${about[1] ? ` At scale: ${esc(about[1])}` : ''}</p>` : ''}${l.map(itemHTML).join('')}`; return groups.length > 2 ? `<details class="grp fold" id="area-${esc(a)}"${mine.some(i => /ready|waiting|partial/.test(state(i))) ? ' open' : ''}><summary><h3><span>${name}</span><em>${count(mine)}${squares(mine)}${TONGUE}</em></h3></summary>${rest}</details>` : `<div class="grp" id="area-${esc(a)}"><h3><span>${name}</span><em>${count(mine)}</em></h3>${rest}</div>`; }).join('')}</section>`;
};
const placesOf = row => [...new Set(all.filter(i => governs(row, i)).map(home))].sort((a, b) => a.k - b.k);
const placeName = p => !p.node ? p.title : p.node.kind === 'other' ? p.node.name : `${p.node.kind === 'track' ? 'track' : 'step'} ${p.node.n}`;
const placeMarks = l => `<span class="places">${l.map(p => `<a href="#guide-${esc(p.id)}" data-p="${esc(p.id)}">${p.mark(8)}<span>${esc(placeName(p))}</span></a>`).join('')}</span>`;
const bearsOn = p => {
  if (!p.items.length) return '';
  const hit = r => p.items.some(i => governs(r, i) || (i.needs || []).includes(r.id)), out = [], to = id => `<p class="small"><a href="#${esc(id)}" class="muted">#${esc(id)}</a></p>`;
  for (const d of [...decisions.filter(hit)]) out.push([dia(d), say(d.title), `<p>${dstate(d) === 'open' ? '<span class="muted">Recommended:</span> ' : ''}${say(stop(picked(d) || d.said))} ${d.why ? say(d.why) : ''}</p>${to(d.id)}`, `<code>${esc(d.id)}</code>, ${DSAID[dstate(d)]}`]);
  for (const x of externals.filter(hit)) out.push([dia(x), esc(x.title), `<p>${say(x.about)}</p>${to(x.id)}`, `<code>${esc(x.id)}</code>, to be provided by ${esc(x.by || '')}`]);
  for (const n of notes.filter(n => n.kind !== 'leave' && (n.for || []).length && hit(n))) out.push(['', esc(n.title), `${n.points.map(x => `<p>${say(x)}</p>`).join('')}${to(n.id)}`, `<code>${esc(n.id)}</code>, a ${n.kind === 'trap' ? 'trap' : 'rule'}`]);
  for (const k of risks.filter(hit)) out.push(['', esc(k.title), `<p>${say(k.plan)}</p>${to(k.id)}`, `<code>${esc(k.id)}</code>, a ${esc(k.level)} risk`]);
  for (const r of reuse.filter(hit)) out.push(['', say(r.title), `${r.change ? `<p>${say(r.change)}</p>` : ''}${to(r.id)}`, `<code>${esc(r.id)}</code>, code to take`]);
  const refs = new Map(); for (const i of p.items) for (const r of i.answers || []) if (req.has(r)) push(refs, req.get(r).at, r);
  const asked = [...refs].map(([at, l]) => [at, new Set(l).size]).sort((a, b) => sections.flatMap(s => [s, ...s.sub]).findIndex(s => s.ref === a[0]) - sections.flatMap(s => [s, ...s.sub]).findIndex(s => s.ref === b[0]));
  if (!out.length && !asked.length) return '';
  return `<section class="sec"><div class="hd"><div class="x"><h2>What bears on it</h2><p>Decisions, rules, traps and risks that somebody who works here has to know.</p></div></div>${out.map(([m, t, l, r]) => `<details class="br"><summary><span class="mk">${m}</span><span class="t">${t}</span><span class="m">${r}${TONGUE}</span></summary><div class="o">${l}</div></details>`).join('')}${asked.length ? `<details class="br"><summary><span class="mk"></span><span class="t">Statements of the paper that it answers</span><span class="m">${asked.reduce((s, x) => s + x[1], 0)}, in ${plural(asked.length, 'section')}${TONGUE}</span></summary><div class="o"><p>${asked.map(([at, n]) => `<span class="nb"><a href="#sec-${esc(at)}" data-c="${esc(at)}">${esc(secName(at))}</a> <span class="muted">${n}</span></span>`).join(', ')}</p></div></details>` : ''}</section>`;
};
const phaseRows = () => `<section class="sec" id="phases"><div class="hd"><div class="x"><h2>The phases</h2><p>Each ends in something that can be shown.</p></div></div>${phases.map((p, n) => { const l = live.filter(i => i.phase === p.id).sort(byPlan), h = F.hueOf(n); return `<div class="rw" id="phase-${esc(p.id)}"><span class="mk" style="padding-top:9px;font-weight:700;color:var(--rm-${h}-t)">${esc(p.id)}</span><div class="l"><span class="t">${esc(p.title)}</span><p>${say(stop(p.goal || ''))}</p>${p.done ? `<p><span class="muted">Done when</span> ${say(stop(p.done))}</p>` : ''}${p.met ? `<p><b class="tick">Met.</b> <span class="muted">${say(p.met)}</span></p>` : ''}</div><div class="r">${squares(l)}<span>${count(l)}${l.some(i => i.hours) ? `, ${Math.round(l.reduce((s, i) => s + (i.hours || 0), 0))} hours estimated` : ''}. <a href="#items-${esc(p.id)}">List them</a></span></div></div>`; }).join('')}</section>`;
const textRows = () => { const l = all.filter(i => home(i) === ORDER).sort(byPlan); return l.length ? `<section class="sec" id="area-paper"><div class="hd"><div class="x"><h2>Texts to publish</h2><p>Each names what it claims, what it rests on, and which literature has to be searched again first.</p></div><div class="y">${columns()}</div></div>${l.map(itemHTML).join('')}</section>` : ''; };
const riskRows = () => risks.length ? `<section class="sec" id="risks"><div class="hd"><div class="x"><h2>Risks</h2><p>And what the project does if one of them comes true.</p></div></div>${['high', 'medium', 'low', undefined].flatMap(l => risks.filter(r => r.level === l)).map(r => `<div class="rw" id="${esc(r.id)}"><span class="mk"></span><div class="l"><span class="t">${esc(r.title)}</span><p>${say(r.plan || '')}</p></div><div class="r"><span>${esc(r.id)}, ${esc(r.level || '')}</span>${placeMarks(placesOf(r))}</div></div>`).join('')}</section>` : '';
const wayRows = p => { const l = notes.filter(n => n.kind === 'leave' && !p.ways.has(n.id)); return l.length ? `<section class="sec" id="ways"><div class="hd"><div class="x"><h2>${p.ways.size ? 'Left for later as well' : 'Left for later'}</h2></div></div>${l.map(n => `<div class="rw" id="${esc(n.id)}"><span class="mk"></span><div class="l"><span class="t">${esc(n.title)}</span>${n.points.map(p => `<p>${say(p).replace(/(First to try:)/, '<br><span class="muted">$1</span>')}</p>`).join('')}</div><div class="r"><span>${esc(n.id)}</span>${(n.for || []).length ? placeMarks(placesOf(n)) : ''}</div></div>`).join('')}</section>` : ''; };
const turn = p => { const a = places[p.k - 1], b = places[p.k + 1], side = (q, d) => q ? `<a href="#guide-${esc(q.id)}" rel="${d === 'Before' ? 'prev' : 'next'}"${a && b ? '' : ''}><span>${q.mark(17)}</span><span class="w"><span class="d">${d}</span><span class="t">${esc(q.title)}</span><span class="s">${esc(q.summary)}</span></span></a>` : '<span></span>'; return `<nav class="turn" aria-label="The chapters before and after">${side(a, 'Before')}${side(b, 'Next')}</nav>`; };
const sheet = p => { const text = textOf(p); return `<article class="view sheet" id="guide-${esc(p.id)}" data-title="${esc(p.title)}" hidden="until-found"><header class="head ${p.hue}"><div class="page"><div class="mk${p.node ? '' : ' low'}">${p.mark(23)}</div><div class="words"><p class="over">${esc(p.over)}</p><h1 tabindex="-1">${esc(p.title)}</h1><p class="sum">${esc(p.summary)}</p></div><div class="map"></div></div>${p === ORDER ? `<div class="strip" aria-hidden="true">${phases.map((_, n) => `<i style="background:var(--rm-${F.hueOf(n)}-l)"></i>`).join('')}</div>` : ''}</header><div class="page"><div class="argue">${stateBlock(p)}${text || '<p class="muted">The guide has no chapter for this yet.</p>'}</div>${turn(p)}${p === ORDER ? phaseRows() + textRows() + riskRows() : p === BEYOND ? wayRows(p) : workOf(p) + bearsOn(p)}<p class="foot"><a href="#now">The figure</a><a href="#guide">All chapters</a></p></div></article>`; };

/* ---- the front: a circuit at work, and what the project wants of it ---- */
const GOAL = byId.get('system.faster');               // "Beat the adder made by hand": the room on the axis belongs to it
const dayOfBuilt = (LOG.filter(r => (r.changes || []).some(c => c[2] === 'built')).pop() || {}).on;
const waitN = open.length + wanted.length;
const inTurn = l => l.sort((a, b) => phases.findIndex(p => p.id === a.by) - phases.findIndex(p => p.id === b.by) || holds(b.id).length - holds(a.id).length);      // the questions in the order in which they are needed
const stretch = () => { const done = phases.filter(p => p.met), at = phases.find(p => !p.met), name = p => `<a href="#phase-${esc(p.id)}" data-h="${esc(p.id)}">${esc(p.id)}, ${esc(p.title)}</a>`; return [done.length && `Met: ${listed(done.map(done.length > 1 ? p => name(p).replace(/, [^<]*<\/a>$/, '</a>') : name))}`, at && `${live.some(i => i.phase === at.id && (i.state === 'built' || i.state === 'partial')) ? 'under way' : 'next'}: ${name(at)}`].filter(Boolean).map((s, k) => k ? s : cap(s)).join('; '); };
const mast = () => {
  const b = of(live, 'built').length, ready = of(live, 'ready').sort(byWeight), one = places[0], soon = inTurn([...open, ...wanted])[0];
  $('#top').innerHTML = `<div class="who"><h1 tabindex="-1">${esc(NAME)}</h1><p class="lead">${say(M.lead)}</p><ul class="facts"><li><i class="sq built"></i><span><a href="#items-built">${b} of ${live.length} items built</a>${dayOfBuilt ? `<span class="muted">, <a href="#history">the last on ${said(dayOfBuilt)}</a></span>` : ''}</span></li><li id="since" hidden></li>${ready.length ? `<li><i class="sq ready"></i><span><a href="#items-ready">${ready.length} ready to build</a><span class="muted">, first <a href="#${esc(ready[0].id)}" data-i="${esc(ready[0].id)}">${say(ready[0].title)}</a></span></span></li>` : ''}${waitN ? `<li><i class="dia open"></i><span><a href="#decisions">${plural(waitN, 'thing')} ${waitN === 1 ? 'waits' : 'wait'} for the author</a><span class="muted">, first <a href="#${esc(soon.id)}" data-d="${esc(soon.id)}">${say(soon.title)}</a></span></span></li>` : ''}<li class="muted"><i class="ph3"></i><span>${stretch()}</span></li></ul><p class="begin">New here? Read <a href="#guide-${esc(one.id)}" data-p="${esc(one.id)}">the first chapter</a> or see <a href="#guide" class="nb">all ${told.length}</a></p></div><div class="works" id="works"></div>`;
  works($('#works'));
};
/* The serial adder of the sheet. A run without input and three runs with one tell how many generations after its
   input each cell can first differ: with that, a pulse can be given the colour of the sum it belongs to. */
/* the sums: ground, line and ink in the light, and the one tone of the dark */
const HUES = [['#aed0ff', '#5388cd', '#27538b', '#93abff'], ['#f8c195', '#ba7331', '#7b4200', '#f2a56b'], ['#8be0d5', '#099b8f', '#026058', '#5fd0c4'], ['#f7b8db', '#b86797', '#7a3860', '#f08fce'], ['#d6c2fe', '#9274c3', '#5c4383', '#b9a8ff'], ['#eddf9e', '#ac9834', '#605200', '#dcc65c']];
const works = host => {
  const c = G.circuits.get('adder-8bit'); if (!c) { host.remove(); return; }
  const [A, B] = c.ins, [S] = c.outs, FRAME = 12, ON = 13, idx = (x, y) => y * c.w + x, size = c.w * c.h;
  const runOf = (a, b) => { const w = G.worldOf('adder-8bit', 200), out = []; if (a) w.set(A.x, A.y, ON); if (b) w.set(B.x, B.y, ON); for (let t = 0; t < 200; t++) { out.push(w.s.slice(0, size)); w.step(); } return out; };
  const quiet = runOf(0, 0), lag = new Int16Array(size).fill(-1);
  for (const r of [runOf(1, 1), runOf(1, 0), runOf(0, 1)]) for (let i = 0; i < size; i++) { const t = r.findIndex((s, t) => s[i] !== quiet[t][i]); if (t >= 0 && (lag[i] < 0 || t < lag[i])) lag[i] = t; }
  const LATE = lag[idx(S.x, S.y)], LEAST = Math.abs(S.x - A.x) + Math.abs(S.y - A.y);
  let x0 = c.w, x1 = 0, y0 = c.h, y1 = 0; for (let y = 0; y < c.h; y++) for (let x = 0; x < c.w; x++) if (c.cells[idx(x, y)]) { x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y); }
  const cols = x1 - x0 + 1, rows = y1 - y0 + 1, frame = [S.x - A.x + 1, rows];
  host.innerHTML = `<form class="give"><label><span class="lb">Give it two numbers:</span> <input type="number" min="0" max="255" value="91" inputmode="numeric" aria-label="first number, 0 to 255"></label> <span>+</span> <input type="number" min="0" max="255" value="54" inputmode="numeric" aria-label="second number, 0 to 255"> <button class="btn main">Add</button><output aria-live="polite"></output><button type="button" class="txt" style="margin-left:auto" data-run></button></form><canvas role="img" aria-label="An 8-bit adder of ${frame[0]} by ${frame[1]} cells at work: pulses run through it, a colour for each sum"></canvas><div class="axis"><span style="left:0">question</span><span class="least" style="--at:${f1(LEAST / LATE * 100)}%"><b>${LEAST}</b> by a bare wire between its ports</span><span style="right:0"><b>${LATE}</b> by hand</span>${GOAL ? `<a class="goal" href="#${esc(GOAL.id)}" data-i="${esc(GOAL.id)}" style="--at:${f1(LEAST / LATE * 100)}%">${sq(GOAL)}${esc(GOAL.title)}</a>` : ''}</div><p class="cap">An adder that a person laid out, ${frame[0]} × ${frame[1]} cells of the rule Hutton32b, run here by the rule itself. Each colour is one sum: its bits go in at the left, the lowest first, and come out at the right ${LATE} generations later, while the next sums are already on their way. The aim is a program that is given the description of such a circuit and returns the pattern, with a proof, and a sooner answer.</p>`;
  const caption = $('.cap', host), about = caption.innerHTML, tell = h => { if (caption.innerHTML === h) return; caption.style.minHeight = caption.offsetHeight + 'px'; caption.innerHTML = h; };
  const canvas = $('canvas', host), g = canvas.getContext('2d'), form = $('form', host), [ia, ib] = $$('input', form), out = $('output', form), go = $('[data-run]', form);
  const base = document.createElement('canvas'), bg = base.getContext('2d');
  let w = G.worldOf('adder-8bit', 200), t = 0, W = 0, cs = 0, H = 0, k = null, next = 0, born = 0, going = !still, seen = false, asleep = true, lastT = 0, due = 0, mine = null;
  const jobs = [], AX = 46, RATE = 26, tones = j => k.soft ? j.hue : [j.hue[3], j.hue[3], k.paper];
  const add = (a, b, own) => { const before = jobs.length ? jobs[jobs.length - 1].at : -99, at = own ? Math.max(t + 1, before + 22) : Math.max(t + 1, next), j = { a, b, at, sum: 0, hue: HUES[born++ % HUES.length], own }; next = at + 38; jobs.push(j); return j; };
  const feed = () => {
    for (const j of jobs) { const i = t - j.at; if (i >= 0 && i < 8) { if (j.a >> i & 1) w.set(A.x, A.y, ON); if (j.b >> i & 1) w.set(B.x, B.y, ON); } const o = i - LATE; if (o >= 0 && o < 9 && G.lit(w.get(S.x, S.y))) j.sum += 2 ** o; if (o === 9 && j === mine) { out.textContent = `= ${j.sum}`; if (j.sum !== j.a + j.b) tell(`<b>${j.a} + ${j.b} is ${j.a + j.b}, and the pattern says ${j.sum}.</b> A carry travels eight bits in this chain and no further, so the ninth bit is lost. A list of examples might never show it. A contract has to say it: <a href="#guide-s2">Say what a pattern does</a>`); } }
    while (jobs.length && t - jobs[0].at > LATE + 34) jobs.shift();
    if (t + 1 >= next && !jobs.some(j => j.at > t)) add(Math.floor(Math.random() * 128), Math.floor(Math.random() * 128));
  };
  const cell = (q, x, y, s, [fill, line, mark]) => {
    const px = (x - x0) * cs, py = (y - y0) * cs, m = cs / 2;
    if (cs < 9) { q.fillStyle = line; q.fillRect(px + .4, py + .4, cs - .8, cs - .8); }      // no room for two tones
    else { q.fillStyle = fill; q.beginPath(); q.roundRect(px + .9, py + .9, cs - 1.8, cs - 1.8, cs * .16); q.fill(); if (line !== fill) { q.strokeStyle = line; q.lineWidth = 1; q.beginPath(); q.roundRect(px + 1.4, py + 1.4, cs - 2.8, cs - 2.8, cs * .13); q.stroke(); } }
    if (cs < 7) return;
    if (G.isArrow(s)) { const r = cs * .23; q.save(); q.translate(px + m, py + m); q.rotate([0, -Math.PI / 2, Math.PI, Math.PI / 2][(s - 9) % 4]); q.beginPath(); q.moveTo(-r * .8, -r); q.lineTo(r, 0); q.lineTo(-r * .8, r); q.closePath(); q.fillStyle = mark; q.fill(); q.restore(); }
    else { q.beginPath(); q.arc(px + m, py + m, cs * .23, 0, 2 * Math.PI); q.strokeStyle = mark; q.lineWidth = Math.max(1.1, cs * .1); q.stroke(); }
  };
  const ground = d => {
    base.width = Math.round(W * d); base.height = Math.round(rows * cs * d); bg.setTransform(d, 0, 0, d, 0, 0);
    bg.strokeStyle = k.line; bg.lineWidth = .5; bg.beginPath(); for (let x = 0; x <= cols; x++) { bg.moveTo(x * cs, 0); bg.lineTo(x * cs, rows * cs); } for (let y = 0; y <= rows; y++) { bg.moveTo(0, y * cs); bg.lineTo(cols * cs, y * cs); } bg.stroke();
    for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) { const s = c.cells[idx(x, y)]; if (s) cell(bg, x, y, s, s >= 25 ? [k.conf, k.conf, k.ring] : [k.wire, k.wire, k.arrow]); }
  };
  const paint = () => {
    g.clearRect(0, 0, W, H); g.drawImage(base, 0, 0, W, rows * cs);
    for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) {
      const i = idx(x, y), s = w.s[i], on = G.lit(s) || s > 25; if (!on) continue;
      const j = lag[i] < 0 ? null : jobs.find(j => { const a = t - lag[i] - j.at; return a >= 0 && a < FRAME; });
      if (!j && s > 25) continue;                     // a confluent cell that is full for no sum's sake looks like one at rest
      cell(g, x, y, s, j ? tones(j) : k.stray);
    }
    // the axis of generations: every sum travels from its question to its answer
    const X = a => 1 + a / LATE * (W - 2), ay = rows * cs + 34; g.lineWidth = 1.2; g.strokeStyle = k.fg; g.beginPath(); g.moveTo(X(0), ay); g.lineTo(X(LEAST), ay); g.stroke();
    g.setLineDash([5, 4]); g.beginPath(); g.moveTo(X(LEAST), ay); g.lineTo(X(LATE), ay); g.stroke(); g.setLineDash([]);
    for (const a of [0, LEAST, LATE]) { g.beginPath(); g.moveTo(X(a), ay - 4); g.lineTo(X(a), ay + 5); g.stroke(); }
    g.font = `500 ${W < 500 ? 11.5 : 13}px ${k.font}`; g.textBaseline = 'alphabetic';
    const texts = jobs.filter(j => j.at <= t).map(j => { const a = t - j.at, done = a >= LATE + 9, x = X(Math.min(a, LATE)), text = done ? `= ${j.sum}` : `${j.a} + ${j.b}`, half = g.measureText(text).width / 2 + 1; return { j, a, done, x, text, half, l: Math.max(half, Math.min(W - half, x)) }; });
    texts.forEach((e, n) => { const f = texts[n + 1]; if (f && !e.gone && f.l + f.half + 7 > e.l - e.half) (e.j.own && !f.j.own ? f : e).gone = true; });      // no number over another
    for (const { j, a, done, x, text, l, gone } of texts) {
      g.globalAlpha = done ? Math.max(0, 1 - (a - LATE - 9) / 24) : Math.min(1, (a + 2) / 6); const [soft, line] = tones(j); g.fillStyle = soft;
      g.beginPath(); g.arc(x, ay, j.own ? 5 : 4, 0, 2 * Math.PI); g.fill(); if (line !== soft) { g.strokeStyle = line; g.stroke(); }
      g.fillStyle = j.hue[k.soft ? 2 : 3];
      if (!gone) { if (j.own) g.font = g.font.replace('500', '700'); g.textAlign = 'center'; g.fillText(text, l, ay - 11); if (j.own) g.font = g.font.replace('700', '500'); }
      g.globalAlpha = 1;
    }
  };
  const fit = () => { const a = Math.floor(host.clientWidth); if (a < 60) return; W = a; cs = W / cols; H = Math.round(rows * cs + AX); const d = Math.min(3, devicePixelRatio || 1); canvas.width = Math.round(W * d); canvas.height = Math.round(H * d); canvas.style.height = H + 'px'; g.setTransform(d, 0, 0, d, 0, 0); k = G.colours(); ground(d); paint(); };
  const tick = () => { w.step(); t++; feed(); };
  const loop = now => { if (!going || !seen) { asleep = true; return; } if (lastT) due += Math.min(.2, (now - lastT) / 1000) * RATE; lastT = now; if (due >= 1) { while (due >= 1) { tick(); due--; } paint(); } requestAnimationFrame(loop); };
  const wake = () => { go.textContent = going ? 'pause' : 'run'; if (asleep && going && seen) { asleep = false; lastT = 0; requestAnimationFrame(loop); } };
  for (let n = 0; n < 130; n++) tick();
  mine = add(91, 54, true); while (t < mine.at + 9) tick();
  go.addEventListener('click', () => { going = !going; wake(); });
  form.addEventListener('submit', e => { e.preventDefault(); const v = i => { const n = Math.max(0, Math.min(255, Math.round(+i.value || 0))); i.value = n; return n; }; mine = add(v(ia), v(ib), true); out.textContent = ''; tell(about); going = true; wake(); });
  new IntersectionObserver(es => { seen = es[es.length - 1].isIntersecting; wake(); }).observe(canvas);
  new ResizeObserver(fit).observe(host); matchMedia('(prefers-color-scheme:dark)').addEventListener('change', fit); for (const n of ['typeset', 'theme']) addEventListener(n, fit);
  works.facts = { late: LATE, least: LEAST, frame, lagged: lag.filter(x => x >= 0).length };
};

/* a chapter in words, for the drawer and for the turned figure */
const runs = p => p.lines.some(l => l.startsWith('::: demo'));
const entry = (p, m) => `<a class="ch" href="#guide-${esc(p.id)}" data-key="${esc(p.id)}"><span class="mk">${m || p.mark(9.5)}</span><span><span class="t">${esc(p.title)}</span><span class="s">${esc(p.summary)}${runs(p) ? '. <span class="runs nb">Live circuit</span>' : ''}</span>${p.node ? `<span class="st"><span>${esc(p.node.name)}, ${count(p.items)}</span><span class="sqs" aria-hidden="true">${[...p.areas].flatMap(a => p.items.filter(i => areaOf(i) === a).sort((x, y) => rank(x) - rank(y))).map(sq).join('')}</span></span>` : ''}</span></a>`;
const NARROW = matchMedia('(max-width:940px)');
/* The figure turned on its side, for a screen it does not fit: the spine runs down, what forks off it stands to the
   right, and every row is a chapter with the squares of its items. The lines are drawn between the marks as they lie. */
const downCell = s => `<svg class="circ" width="${s}" height="${s}" viewBox="0 0 20 20" aria-hidden="true"><rect x="1.4" y="1.4" width="17.2" height="17.2" rx="3" fill="var(--rm-yellow)" stroke="var(--rm-yellow-l)" stroke-width="1.2"/><path d="M5.8 7.2L10 14L14.2 7.2Z" fill="var(--rm-yellow-l)"/></svg>`;
const turned = () => {
  if (!NARROW.matches) { $('#turned').innerHTML = ''; return; }
  const at = k => byNode(nodes.get(k)), rows = [], put = (p, lane, from, how = {}) => p && rows.push({ p, lane, from, ...how }), tracks = [...nodes.values()].filter(n => n.kind === 'track' && n.items.length), after = n => tracks.filter(t => !t.once && t.after === n).sort((a, b) => b.n - a.n).forEach(t => put(byNode(t), 2, 's' + n, { c: 'var(--rm-purple-l)' }));
  lead.forEach((p, k) => put(p, 0, k ? lead[k - 1].id : null, { head: p.no === 1 && p.part.title, c: 'var(--rm-yellow-l)', cell: true }));
  F.SPINE.forEach((n, k) => { put(at('s' + n), 0, k ? 's' + F.SPINE[k - 1] : lead.length ? lead[lead.length - 1].id : null, { head: !k && 'The programme' }); after(n); });
  put(at('s' + F.ASIDE), 2, null, { to: 's' + F.FORK[0] });
  F.FORK.forEach((n, k) => { put(at('s' + n), 1, k ? 's' + F.FORK[k - 1] : 's' + F.SPINE[F.SPINE.length - 2]); after(n); });
  put(at('s' + F.AFTER), 0, 's' + F.FLOW); after(F.AFTER);
  tracks.filter(t => t.once).forEach((t, k) => put(byNode(t), 0, null, { head: !k && 'Tracks that begin at once' }));
  put(at('s' + F.BESIDE), 0, null, { head: 'Beside every step' });
  for (const n of nodes.values()) if (n.kind === 'other' && n.items.length) put(byNode(n), 0, null);
  put(ORDER, 0, null, { head: ORDER.part.title }); if (BEYOND !== ORDER) put(BEYOND, 0, null);
  $('#turned').innerHTML = `<h2 id="h-turned">The programme</h2><p class="muted">The steps run down, what forks off them stands to the right, research in purple. Every row is a chapter, every square an item.</p><div class="lanes"><svg aria-hidden="true"></svg>${rows.map(r => `${r.head ? `<h3>${esc(r.head)}</h3>` : ''}${entry(r.p, r.cell ? downCell(20) : null).replace('class="ch"', `class="ch${r.p.node ? ' on' : ''}" style="--l:${r.lane}"`)}`).join('')}</div>`;
  const box = $('.lanes'), svg = $('svg', box), draw = () => {
    const b = box.getBoundingClientRect(); if (!b.width) return;
    const mid = new Map($$('.ch', box).map(e => { const r = $('.mk svg', e).getBoundingClientRect(); return [e.dataset.key, [r.left - b.left + r.width / 2, r.top - b.top + r.height / 2]]; })), o = [], R = 11;
    for (const r of rows) {
      const [x, y] = mid.get(r.p.id), c = r.c || 'var(--rm-edge)';
      if (r.from && mid.has(r.from)) { const [a, d] = mid.get(r.from); o.push(`<path d="${a === x ? `M${f1(x)} ${f1(d + R)}V${f1(y - R)}` : `M${f1(a + R)} ${f1(d)}H${f1(x - 7)}Q${f1(x)} ${f1(d)} ${f1(x)} ${f1(d + 7)}V${f1(y - R)}`}" fill="none" stroke="${c}" stroke-width="1.5"/>`); }
      if (r.to && mid.has(r.to)) { const [a, d] = mid.get(r.to); o.push(`<path d="M${f1(x)} ${f1(y + R)}V${f1(d - 7)}Q${f1(x)} ${f1(d)} ${f1(x - 7)} ${f1(d)}H${f1(a + R)}" fill="none" stroke="${c}" stroke-width="1.5" stroke-dasharray="4 3"/>`); }
    }
    svg.setAttribute('width', b.width); svg.setAttribute('height', b.height); svg.innerHTML = o.join('');
  };
  new ResizeObserver(draw).observe(box); draw();
};
const riskSaid = () => { const h = risks.filter(r => r.level === 'high').length; return `${plural(risks.length, 'risk')}${h ? `, ${h} of them high` : ''}`; };
const lists = () => {
  const bars = (() => { const n = farthest + 2, s = [...Array(n)].map((_, k) => live.filter(i => far(i.id) === k - 1)), top = Math.max(...s.map(l => l.length)), u = Math.min(4, 80 / top); return `<svg width="${n * 11}" height="82" viewBox="0 0 ${n * 11} 82" aria-hidden="true">${s.map((l, k) => { let y = 81; const x = k * 11 + (k ? 4 : 0); return STATES.map(st => { const h = of(l, st).length * u; y -= h; return !h ? '' : h > 3 ? F.square(x, y, 8, st, { h: h - .6, r: .8 }) : `<rect x="${x}" y="${f1(y)}" width="8" height="${f1(Math.max(.5, h - .6))}" fill="var(--m-${st}-l)"/>`; }).join(''); }).join('')}<path d="M11.8 0V82" stroke="var(--rm-green-l)" stroke-width="1.6"/></svg>`; })();
  const asks = `<svg width="176" height="82" viewBox="0 0 176 82" aria-hidden="true">${phases.map((p, n) => [...decisions, ...externals].filter(d => d.by === p.id).map((d, k) => `<rect x="${n * 22 + 6}" y="${66 - k * 14}" width="8.4" height="8.4" rx="1.4" transform="rotate(45 ${n * 22 + 10.2} ${70.2 - k * 14})" ${toned({ open: 'waiting', assumed: 'partial', decided: 'built', done: 'built' }[external.has(d.id) ? d.state || 'open' : dstate(d)])}/>`).join('') + `<path d="M${n * 22} 81.4H${n * 22 + 20}" stroke="var(--rm-${F.hueOf(n)}-l)" stroke-width="1.6"/>`).join('')}</svg>`;
  const cover = coverOf(3.7, 3, true);
  const log = LOG.filter(r => r.on), pts = progress(), curve = pts.length > 1 ? (() => { const a = pts[0].t, b = pts[pts.length - 1].t || a + 1, top = Math.max(...pts.map(p => p.scope)), x = t => (t - a) / Math.max(1, b - a) * 170, y = v => 80 - v / top * 76; return `<svg width="176" height="82" viewBox="0 0 176 82" aria-hidden="true"><path d="${pts.map((p, n) => (n ? `H${f1(x(p.t))}V` : `M${f1(x(p.t))} `) + f1(y(p.scope))).join('')}" fill="none" stroke="var(--line-2)" stroke-width="1.4"/><path d="${pts.map((p, n) => (n ? `H${f1(x(p.t))}V` : `M${f1(x(p.t))} `) + f1(y(p.built))).join('')}" fill="none" stroke="var(--m-built-m)" stroke-width="1.8"/></svg>`; })() : '';
  const a = reqs.filter(r => !r.aside);
  $('#lists').innerHTML = `<a href="#items"><span class="pic">${bars}</span><span class="t">Items</span><span class="small muted">All ${live.length}, by how far each lies from now, and what moved. Filter them, or hand one to an agent.</span></a><a href="#decisions"><span class="pic">${asks}</span><span class="t">Decisions</span><span class="small muted">${decided.length} taken, ${assumed.length} assumed, ${open.length} open, and ${plural(wanted.length, 'thing')} to provide, by the phase that needs them.</span></a><a href="#paper"><span class="pic">${cover}</span><span class="t">The paper, statement by statement</span><span class="small muted">${a.filter(r => held(r) === 'built').length} of ${a.length} statements met; ${reqs.length - a.length} passages set aside with a reason.</span></a><a href="#rules"><span class="pic">${moduleGraph(true)}</span><span class="t">Rules, risks and code</span><span class="small muted">What holds for all work, what has misled before, ${riskSaid()}, what the code is made of, and how this plan is kept.</span></a>`;
  if (curve) lists.curve = curve;
};

/* ---- the same facts as lists. Items: how far each lies from now, then the rows ---- */
const headOf = (mark, title, sum, extra = '') => `<header class="head grey list"><div class="page"><div class="mk">${mark}</div><div class="words"><h1 tabindex="-1">${title}</h1><p class="sum">${sum}</p>${extra}</div><div class="map"></div></div></header>`;
const bigSquare = '<svg class="circ" width="44" height="44" viewBox="0 0 44 44" aria-hidden="true"><rect x="5.8" y="5.8" width="32.4" height="32.4" rx="6.4" fill="var(--m-ready)" stroke="var(--m-ready-l)" stroke-width="1.6"/></svg>', bigDia = '<svg class="circ" width="48" height="48" viewBox="0 0 48 48" aria-hidden="true"><rect x="9.8" y="9.8" width="28.4" height="28.4" rx="3.9" transform="rotate(45 24 24)" fill="var(--m-waiting)" stroke="var(--m-waiting-l)" stroke-width="1.6"/></svg>', bigSec = '<svg class="circ" width="44" height="48" viewBox="0 0 44 48" aria-hidden="true"><text x="20" y="38" font-size="44" text-anchor="middle" fill="var(--fg)" style="font-family:var(--serif);font-weight:400">§</text></svg>', bigRule = '<svg class="circ" width="46" height="46" viewBox="0 0 46 46" aria-hidden="true"><g fill="none" stroke="var(--fg)" stroke-width="1.8"><path d="M4 12H42M4 23H42M4 34H28"/></g></svg>';
const rowsOfChart = () => [...places.filter(p => p.node).sort((a, b) => (a.node.kind === 'track') - (b.node.kind === 'track') || a.node.n - b.node.n), ...(ORDER.items.length ? [ORDER] : [])];
const distance = W => {
  const slim = W < 700, P = slim ? 8.6 : 10, S = slim ? 7 : 8, rs = rowsOfChart(), A = parseFloat(getComputedStyle($('#distance')).getPropertyValue('--a')) || 64, up = slim ? 17 : 0, left = slim ? 0 : A + 198, C = farthest + 2, gap = slim ? 7 : 11, room = Math.floor((W - left - gap * C) / P);
  const at = rs.map(p => [...Array(C)].map((_, c) => p.items.filter(i => far(i.id) === c - 1).sort((a, b) => STATES.indexOf(state(a)) - STATES.indexOf(state(b)) || byPlan(a, b))));
  const least = Array(C).fill(1); least[0] = slim ? 4 : 3; least[1] = 3; if (slim) for (let c = 11; c < C; c++) least[c] = 2; const w = [...least], lines = (r, w) => Math.max(1, ...at[r].map((l, c) => Math.ceil(l.length / w[c]))), high = w => rs.reduce((s, _, r) => s + Math.max(19, lines(r, w) * P + 9) + up, 0);
  for (let n = room - w.reduce((a, b) => a + b, 0); n > 0; n--) { let best = null; for (let c = 0; c < C; c++) { w[c]++; const h = high(w) - Math.max(...at.map(l => l[c].length)) / 1e3 / w[c]; w[c]--; if (!best || h < best[0]) best = [h, c]; } w[best[1]]++; }
  // give back what does not help, and spread it evenly
  for (let c = 0; c < C; c++) while (w[c] > least[c]) { const h = high(w); w[c]--; if (high(w) > h) { w[c]++; break; } }
  let spare = room - w.reduce((a, b) => a + b, 0); const pad = Math.min(3, Math.max(0, spare / C)) * P;
  const x = []; let q = left; for (let c = 0; c < C; c++) { x.push(q); q += w[c] * P + gap + pad; }
  const o = [], top = 40; let y = top;
  const heads = [...Array(C)].map((_, c) => c === 0 ? 'built' : c === 1 ? 'now' : String(c - 1)), sums = [...Array(C)].map((_, c) => at.reduce((s, r) => s + r[c].length, 0)), H = top + high(w) + 4;
  for (let c = 2; c < C; c++) o.push(`<path d="M${f1(x[c] - gap / 2 - 1)} ${top - 4}V${H}" stroke="var(--line)" stroke-width="1"/>`);
  const fx = x[1] - gap / 2 - 1; o.push(`<path d="M${f1(fx)} 2V${H}" stroke="var(--rm-green-l)" stroke-width="2"/>`);      // before the names, which on a phone lie over the lines
  heads.forEach((h, c) => o.push(`<a href="#items-far-${c - 1}" class="hd" data-far="${c - 1}" aria-label="${c ? c === 1 ? 'at the front' : `after ${plural(c - 1, 'item')}` : 'built'}: ${plural(sums[c], 'item')}"><rect x="${f1(x[c] - 3)}" y="0" width="${f1(w[c] * P + pad + 4)}" height="${top - 6}" fill="transparent"/><text x="${f1(x[c])}" y="13" font-size="${slim ? 11.5 : 12.5}" font-weight="${c < 2 ? 700 : 500}" fill="var(--fg)">${h}</text><text x="${f1(x[c])}" y="28" font-size="${slim ? 10.5 : 11.5}" fill="var(--muted)">${sums[c]}</text></a>`));
  rs.forEach((p, r) => {
    const h = Math.max(19, lines(r, w) * P + 9) + up, cx = slim ? 8 : A - 21;
    o.push(`<path d="M0 ${f1(y - .5)}H${W}" stroke="var(--line)" stroke-width="1"/><a href="#guide-${esc(p.id)}" data-p="${esc(p.id)}"><rect x="0" y="${f1(y)}" width="${slim ? 200 : left - 8}" height="${slim ? 18 : f1(h)}" fill="transparent"/>${p.node ? `<circle cx="${cx}" cy="${f1(y + 9.5)}" r="7" fill="var(--rm-${p.hue})" stroke="var(--rm-${p.hue}-l)" stroke-width="1.2"/><text x="${cx}" y="${f1(y + 13)}" font-size="9.5" font-weight="700" text-anchor="middle" fill="var(--rm-${p.hue}-t)">${esc(p.node.n)}</text>` : ''}<text x="${slim ? 20 : A}" y="${f1(y + 13.8)}" font-size="12.5" fill="var(--fg)"${slim ? ' class="over"' : ''}>${esc(p.node ? p.node.name : 'Texts to publish')}</text></a>`);
    at[r].forEach((l, c) => l.forEach((i, k) => { const px = x[c] + (k % w[c]) * P, py = y + up + 5 + Math.floor(k / w[c]) * P; o.push(`<a href="#${esc(i.id)}" data-i="${esc(i.id)}" class="s" tabindex="-1" aria-hidden="true"><rect x="${f1(px - 1)}" y="${f1(py - 1)}" width="${P}" height="${P}" fill="transparent"/>${F.square(px, py, S, state(i))}</a>`); }));
    y += h;
  });
  return `<svg class="front12" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" role="group" aria-label="The items by how many others have to be built before them, one after another">${o.join('')}</svg>`;
};
const NONE = { state: '', phase: '', place: '', far: '', q: '', own: true }, FILTER = { ...NONE, state: 'ready', own: false };      // own: the reader has chosen, and typing a word does not undo it
const hay = new Map(all.map(i => [i.id, [i.id, i.title, i.outcome, i.note, i.missing, i.why, ...(i.answers || []).map(r => { const q = req.get(r) || {}; return `${r} ${q.quote || ''} ${q.gist || ''}`; }), ...(proof.get(i.id) || []).flatMap(e => [e.file, e.test])].join(' ').toLowerCase()]));
const terms = q => q.trim().toLowerCase().split(/\s+/).filter(Boolean);
const laned = its => {                                // items that touch something in common go one after another
  let g = [];
  for (const i of its) { const a = areaOf(i), p = (i.touches || []).map(t => t.replace(/\/$/, '')), near = g.filter(x => x.areas.has(a) || [...x.paths].some(q => p.some(b => q === b || q.startsWith(b + '/') || b.startsWith(q + '/')))), w = { areas: new Set([a]), paths: new Set(p), items: [i] }; for (const x of near) { x.areas.forEach(v => w.areas.add(v)); x.paths.forEach(v => w.paths.add(v)); w.items = [...x.items, ...w.items]; } g = [...g.filter(x => !near.includes(x)), w]; }
  return g.map(l => l.items.sort((a, b) => weight(b) - weight(a))).sort((a, b) => weight(b[0]) - weight(a[0]));
};
const TONGUE = '<svg class="opens" width="9" height="12" viewBox="0 0 9 12" aria-hidden="true"><path d="M2 1.5L7 6L2 10.5" fill="none" stroke="currentColor" stroke-width="1.4"/></svg>';      // a row that opens
const lineOf = (i, full) => `<div class="lr"><span class="mk">${markOf(i)}</span><div class="t"><b><a href="#${esc(i.id)}" data-i="${esc(i.id)}" data-quiet="" style="text-decoration:none">${say(i.title)}</a></b>${full ? `<p>${say(stop(cap(i.outcome || '')))}</p>` : ''}</div><span class="m"><code>${esc(i.id)}</code><span class="ph">${esc(i.phase || '')}</span><span class="w">${i.state === 'built' ? brief(builtOn.get(i.id)) : weight(i) || ''}</span>${full && state(i) === 'ready' ? `<button type="button" class="txt quiet" data-copy="${esc(order(i))}">Copy for an agent</button>` : ''}</span></div>`;
const listItems = () => {
  const f = FILTER, q = terms(f.q), base = f.state === 'cut' ? cut : live;
  const tests = [['state', i => f.state === 'cut' || state(i) === f.state], ['phase', i => i.phase === f.phase], ['place', i => home(i).id === f.place], ['far', i => far(i.id) === +f.far], ['q', i => q.every(w => hay.get(i.id).includes(w))]].filter(([k]) => f[k] !== '');
  const l = base.filter(i => tests.every(([, t]) => t(i))), box = $('#rows'), name = { state: v => v === 'cut' ? 'cut' : SAID[v], phase: v => 'in ' + v, place: v => 'in ' + places.find(p => p.id === v).over.replace(/,.*/, ''), far: v => +v < 0 ? 'built' : +v ? `${v} after now` : 'at the front', q: v => `with “${v}”` };
  for (const b of $$('#items .tg')) b.setAttribute('aria-pressed', String(f[b.dataset.k]) === b.dataset.v);
  for (const b of $$('#items .tg[data-k="state"]')) { const s = b.dataset.v, m = (s === 'cut' ? cut : of(live, s)).filter(i => tests.every(([k, t]) => k === 'state' || t(i))).length; $('b', b).textContent = m; b.classList.toggle('no', !m); }      // each state with what the other conditions leave of it
  if ($('#iq').value !== f.q) $('#iq').value = f.q;
  $('#ires').innerHTML = `${l.length === base.length ? `All ${l.length}` : `${l.length} of ${base.length}`}${tests.some(([k]) => k !== 'q') ? ` <button type="button" class="txt" data-clear>${q.length ? 'in every state and phase' : 'show all'}</button>` : ''}`;
  $('#lanes').hidden = f.state !== 'ready' || !l.length;
  if (!l.length) {
    box.innerHTML = `<div class="none"><p><b>No item is ${listed(tests.map(([k]) => esc(name[k](f[k]))))}.</b></p>${tests.length > 1 ? `<p>Without one of these conditions there are some:</p><p>${tests.map(([k]) => { const n = base.filter(i => tests.every(([x, t]) => x === k || t(i))).length; return n ? `<button type="button" class="txt" data-drop="${k}">not only ${esc(name[k](f[k]))}: ${plural(n, 'item')}</button>` : ''; }).filter(Boolean).join('<br>') || '<button type="button" class="txt" data-clear>show all items</button>'}</p>` : q.length ? `<p>${nearWords(q)}</p>` : ''}</div>`;
    return;
  }
  const full = l.length <= 45, byPhase = phases.map(p => [p, l.filter(i => i.phase === p.id)]).filter(([, x]) => x.length), rest = l.filter(i => !phase.has(i.phase));
  box.innerHTML = [...byPhase, ...(rest.length ? [[{ id: '', title: 'Without a phase' }, rest]] : [])].map(([p, x]) => `<div class="grp"><h3><span>${esc(p.id)} ${esc(p.title)}</span><em>${plural(x.length, 'item')}</em></h3>${f.state === 'ready' ? laned(x).map(g => `<div class="lane"><h4>${listed([...new Set(g.map(areaOf))].sort((a, b) => areaAt.get(a) - areaAt.get(b)).map(a => esc((areas.get(a) || { title: a }).title)))}</h4>${g.map(i => lineOf(i, full)).join('')}</div>`).join('') : x.sort(f.state === 'built' ? byDay : byPlan).map(i => lineOf(i, full)).join('')}</div>`).join('');
  $('#col').textContent = f.state === 'built' ? 'built on' : 'blocks';
};
const progress = () => { const st = new Map(), pts = []; for (const r of LOG.filter(r => r.on)) { for (const [i, , to] of r.changes || []) to === 'removed' ? st.delete(i) : st.set(i, to); const v = [...st.values()]; pts.push({ r, scope: v.filter(s => s !== 'cut').length, built: v.filter(s => s === 'built').length, t: +new Date(r.on) }); } return pts; };
const curveOf = W => {
  const p = progress(); if (p.length < 2) return '';
  const H = 190, l = 30, rr = 120, b = 22, t0 = p[0].t, t1 = Math.max(p[p.length - 1].t, t0 + 1), top = Math.max(...p.map(q => q.scope), 1), x = t => l + (t - t0) / (t1 - t0) * (W - l - rr), y = v => H - b - v / top * (H - b - 12), line = k => p.map((q, n) => (n ? `H${f1(x(q.t))}V` : `M${f1(x(q.t))} `) + f1(y(q[k]))).join(''), e = p[p.length - 1], yb = y(e.built), ys = Math.min(y(e.scope), yb - 15);
  return `<svg class="chart" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" role="img" aria-label="${e.built} of ${e.scope} items built by ${said(e.r.on)}"><path d="M${l} ${H - b}H${W - rr}" stroke="var(--line-2)"/><path d="${line('built')}V${H - b}H${f1(x(t0))}Z" fill="var(--rm-green)" opacity=".6"/><path d="${line('scope')}" fill="none" stroke="var(--muted)" stroke-width="1.4"/><path d="${line('built')}" fill="none" stroke="var(--m-built-m)" stroke-width="2"/><text x="${l - 6}" y="${H - b + 4}" text-anchor="end" font-size="11.5" fill="var(--muted)">0</text><text x="${l - 6}" y="${f1(y(top) + 4)}" text-anchor="end" font-size="11.5" fill="var(--muted)">${top}</text><text x="${W - rr + 8}" y="${f1(ys + 4)}" font-size="12.5" fill="var(--fg)">${e.scope} in the plan</text><text x="${W - rr + 8}" y="${f1(yb + 4)}" font-size="12.5" font-weight="600" fill="var(--done)">${e.built} built</text><text x="${l}" y="${H - 5}" font-size="11.5" fill="var(--muted)">${said(p[0].r.on)}</text><text x="${W - rr}" y="${H - 5}" text-anchor="end" font-size="11.5" fill="var(--muted)">${said(e.r.on)}</text></svg>`;
};
const movedIn = r => { const ch = r.changes || [], built = ch.filter(c => c[2] === 'built').map(c => itemAny.get(c[0])).filter(Boolean), added = ch.filter(c => c[1] === null).length, other = ch.filter(c => c[1] !== null && c[2] !== 'built'); return [built.length ? `${plural(built.length, 'item')} built${built.length > 3 ? squares(built) : ''}<span class="short">${built.slice(0, 3).map(i => itemRef(i)).join('')}</span>${built.length > 3 ? `<span class="more-than">and ${built.length - 3} more</span>` : ''}` : '', added ? `${plural(added, 'item')} added` : '', other.length ? other.slice(0, 5).map(c => `<a href="#${esc(c[0])}">${esc(c[0])}</a> ${esc(c[2])}`).join(', ') + (other.length > 5 ? ` and ${other.length - 5} more` : '') : ''].filter(Boolean).map(x => `<div>${x}</div>`).join(''); };
const logRows = () => { const l = [...LOG].reverse(), row = r => `<div class="rw"><span class="mk"></span><div class="l"><span class="t">${esc(r.subject || (r.commit ? '' : 'What this version of the page holds and no commit has yet'))}</span><p class="muted">${said(r.on)}${r.commit ? `, <code>${esc(r.commit)}</code>` : ''}</p></div><div class="r">${movedIn(r)}</div></div>`; return `${l.slice(0, 12).map(row).join('')}${l.length > 12 ? `<details><summary class="tools txt">${plural(l.length - 12, 'earlier commit')}</summary>${l.slice(12).map(row).join('')}</details>` : ''}`; };
const facts = () => {
  const built = of(live, 'built'), by = i => proof.get(i.id) || [], ran = built.filter(i => by(i).length && by(i).every(e => e.ok)), other = built.filter(i => by(i).some(e => e.kind && !e.ok && e.ok !== false)), bad = built.filter(i => (proof.get(i.id) || []).some(e => e.ok === false)), out = [];
  if (built.length) out.push(`Of ${plural(built.length, 'built item')}, ${ran.length} passed in the last recorded run of their tests${lastRun ? `, on ${said(lastRun)}` : ''}.${other.length ? ` ${other.length === 1 ? 'One is' : other.length + ' are'} held by a check outside of it or by a record, of which this page has no result: ${other.map(i => `<a href="#${esc(i.id)}" data-i="${esc(i.id)}">${esc(i.id)}</a>`).join(', ')}.` : ''}${bad.length ? ` <b>Failing: ${bad.map(i => `<a href="#${esc(i.id)}">${esc(i.id)}</a>`).join(', ')}.</b>` : ''}`);
  const last = (LOG[LOG.length - 1] || {}).on || '', from = new Date(new Date(day(last)) - 13 * 864e5).toISOString(), hits = new Set(LOG.filter(r => day(r.on) >= day(from)).flatMap(r => (r.changes || []).filter(c => c[2] === 'built').map(c => c[0])));
  if (last && hits.size) out.push(`${plural(hits.size, 'item')} built in the fortnight up to ${said(last)}.`);
  return out.join(' ');
};
const itemsView = () => {
  const deep = live.filter(i => far(i.id) === farthest)[0], chain = deep ? chainTo(deep.id) : [];
  const tg = (k, v, html) => `<button type="button" class="tg" data-k="${k}" data-v="${esc(v)}" aria-pressed="false">${html}</button>`;
  return `<article class="view" id="items" data-title="Items" hidden="until-found">${headOf(bigSquare, 'Items', `${live.length} behaviours, each with an outcome that a test asserts. An item counts as built when a test that names it was seen passing.`)}<div class="page"><section class="sec" style="border:0;margin-top:30px;padding-top:0"><div class="hd"><div class="x"><h2>How far each lies from now</h2><p>The number of items that have to be built before it, one after another. The green line is the front of the work: what is built lies behind it, what is ready stands on it.${chain.length > 2 ? ` The longest way goes from <a href="#${esc(chain[0])}" data-i="${esc(chain[0])}">${esc(byId.get(chain[0]).title)}</a> to <a href="#${esc(deep.id)}" data-i="${esc(deep.id)}">${esc(deep.title)}</a>.` : ''}</p></div></div><div id="distance"></div></section><section class="sec" id="next"><div class="hd"><div class="x"><h2>The list</h2></div><div class="y">${columns('col')}</div></div><div class="tools">${STATES.filter(s => of(live, s).length).map(s => tg('state', s, `<i class="sq ${s}"></i><span><b></b> ${SAID[s]}</span>`)).join('')}${cut.length ? tg('state', 'cut', `<i class="sq cut"></i><span><b></b> cut</span>`) : ''}</div><div class="tools">${phases.map((p, n) => tg('phase', p.id, `<span title="${esc(p.title)}" style="color:var(--rm-${F.hueOf(n)}-t)">${esc(p.id)}</span>`)).join('')}<input type="search" id="iq" placeholder="Filter by words" aria-label="Filter the items by words"><span class="res" id="ires" aria-live="polite"></span></div><p class="muted lanes-said" id="lanes">The items are set in lanes. What stands in different lanes of a phase touches nothing in common and can be built at the same time; within a lane, one after another.</p><div id="rows"></div></section><section class="sec" id="history"><div class="hd"><div class="x"><h2>What moved</h2><p>From the log of the repository: every commit in which an item was added or changed its state. ${facts()}</p></div></div><div id="curve" style="margin:0 0 14px var(--a)"></div>${logRows()}</section></div></article>`;
};

/* ---- decisions: when each is needed, then the questions, with what they hold up in the margin ---- */
const askHTML = d => {
  const x = external.has(d.id), s = x ? d.state === 'done' ? 'done' : 'open' : dstate(d), h = holds(d.id).map(i => byId.get(i)).sort(byPlan), shaped = x ? [] : live.filter(i => governs(d, i));
  const right = `${kv('State', `<p>${x ? d.state === 'done' ? 'Provided' : 'To be provided' : s === 'open' ? 'Open' : cap(DSAID[s])}${d.on && s !== 'open' ? `, on ${said(d.on)}` : ''}${d.who ? s === 'decided' || s === 'done' ? `, by ${esc(d.who)}` : x ? ` by ${esc(d.who)}` : `; ${esc(d.who)} decides` : ''}${d.by && !/decided|done/.test(s) ? `; needed by <a href="#phase-${esc(d.by)}" data-h="${esc(d.by)}">${esc(d.by)}</a>` : ''}</p>`)}${h.length ? kv(s === 'decided' || s === 'done' ? `${plural(h.length, 'item')} still to be built rest${h.length === 1 ? 's' : ''} on it` : `Holds up ${plural(h.length, 'item')}`, squares(h)) : kv(shaped.length ? `Shapes ${plural(shaped.length, 'item')}` : '', shaped.length && squares(shaped))}${d.why ? kv(s === 'open' ? 'Why the recommendation' : 'Why this one', `<p>${say(d.why)}</p>`) : ''}${d.said && s !== 'open' ? kv('In the author\'s words', `<p>“${say(d.said)}”</p>`) : ''}`;
  const opts = (d.options || []).map((o, n) => { const pick = n === d.pick, w = pick ? s === 'open' ? 'recommended' : s === 'assumed' ? 'assumed' : 'chosen' : ''; return s === 'decided' ? `<div class="opt" style="cursor:default"><span>${pick ? '<span class="tick" aria-hidden="true">✓</span>' : ''}</span><span><b${pick ? '' : ' style="font-weight:400"'}>${say(o[0])}</b>${w ? `<span class="rec" style="color:var(--done)">${w}</span>` : ''}</span><span class="d">${say(o[1])}</span></div>` : `<label class="opt"><input type="radio" name="o-${esc(d.id)}" data-pick="${esc(d.id)}" value="${n}"><span><b>${say(o[0])}</b>${w ? `<span class="rec">${w}</span>` : ''}</span><span class="d">${say(o[1])}</span></label>`; }).join('');
  return `<section class="q" id="${esc(d.id)}"><span class="mk">${dia(d)}</span><div class="l"><h3>${say(d.title)} <span class="mono muted" style="font-weight:400;font-size:13px">${esc(d.id)}</span></h3>${d.about ? `<p class="about">${say(d.about)}</p>` : ''}${opts ? `<fieldset class="opts" aria-label="Options">${opts}</fieldset>` : ''}${s === 'open' || s === 'assumed' ? `<label class="own">${x ? 'It is there: where, or what to know about it' : 'Or in your own words'}<input type="text" data-own="${esc(d.id)}" autocomplete="off"></label><button type="button" class="txt small" data-unpick="${esc(d.id)}" hidden>Take this answer back</button>` : ''}</div><div class="r">${right}</div></section>`;
};
const decisionsView = () => {
  const by = inTurn, group = (t, p, l) => l.length ? `<section class="sec" style="padding-top:26px"><div class="hd" style="margin-bottom:14px"><div class="x"><h2>${t} <span class="muted" style="font-weight:400">${l.length}</span></h2>${p ? `<p>${p}</p>` : ''}</div></div>${l.map(askHTML).join('')}</section>` : '';
  const when = `<div class="when">${phases.map((p, n) => { const h = F.hueOf(n), l = by([...decisions, ...externals].filter(d => d.by === p.id)), done = l.filter(d => /decided|done/.test(external.has(d.id) ? d.state || '' : dstate(d))), rest = l.filter(d => !done.includes(d)); return l.length ? `<div><a class="pb" href="#phase-${esc(p.id)}" data-h="${esc(p.id)}" style="background:var(--rm-${h});border-color:var(--rm-${h}-l);color:var(--rm-${h}-t)"><b>${esc(p.id)}</b> ${esc(p.title)}</a><div class="lst">${rest.map(d => askRef(d)).join('')}${done.length ? `<p class="muted">${rest.length ? 'and ' : ''}${done.length} ${external.has(done[0].id) ? 'provided' : 'decided'}: ${done.map(d => `<a href="#${esc(d.id)}" data-d="${esc(d.id)}">${esc(d.id)}</a>`).join(', ')}</p>` : ''}</div></div>` : ''; }).join('')}</div>`;
  const soon = by([...open, ...wanted])[0];
  return `<article class="view" id="decisions" data-title="Decisions" hidden="until-found">${headOf(bigDia, 'Decisions', 'What a person has to say or to provide. Choose here and copy the answers for the agent, who records them in the plan.')}<div class="page"><section class="sec" style="border:0;margin-top:30px;padding-top:0"><div class="hd"><div class="x"><h2>When each is needed</h2>${soon ? `<p>${listed([open.length && plural(open.length, 'question'), wanted.length && plural(wanted.length, 'thing') + ' to provide'].filter(Boolean))} hold up ${plural(of(live, 'waiting').length, 'item')} directly, and ${new Set([...open, ...wanted].flatMap(d => holds(d.id))).size} with those that come after.</p>` : '<p>Nothing waits for a person.</p>'}<p class="leg"><span><i class="dia open"></i>open, or to be provided</span><span><i class="dia assumed"></i>assumed, to be confirmed</span></p></div></div>${when}</section>${group('To decide', '', by(open))}${group('To provide', '', by(wanted))}${group('To confirm', 'The work goes on as if these were decided. They were chosen so that they can still change.', assumed)}${group('Decided', '', decided)}${group('Provided', '', externals.filter(x => x.state === 'done'))}<div class="tray" id="tray" hidden><span id="tray-n"></span><button type="button" class="btn" id="tray-clear">Clear</button><button type="button" class="btn main" id="tray-copy">Copy the answers for the agent</button></div></div></article>`;
};

/* ---- the paper, statement by statement ---- */
const KEEP = { built: 'built', partial: 'partial', planned: 'queued', none: 'none' };      // the state of an item that has the colour of a statement's
const coverNarrow = W => { const P = 13; return `<div class="cn">${sections.filter(x => x.reqs.length || x.sub.some(y => y.reqs.length)).map(x => `<a class="nm" href="#sec-${esc(x.ref)}">${x.no ? `<span class="muted">${esc(x.no)}.</span> ` : ''}${esc(x.name)}</a><div>${[x, ...x.sub].filter(y => y.reqs.length).map(z => `<span>${z.reqs.map(e => `<a href="#req-${esc(e.id)}" tabindex="-1" aria-hidden="true"><i class="sq ${{ built: 'built', partial: 'partial', planned: '', none: 'none', aside: 'cut' }[held(e)]}"></i></a>`).join('')}</span>`).join('')}</div>`).join('')}</div>`; };
const coverOf = (P, G2, small) => {
  const s = P - (small ? 1 : 2), rows = sections.filter(x => x.reqs.length || x.sub.some(y => y.reqs.length)), left = small ? 0 : 340, w = Math.max(...rows.map(x => [x, ...x.sub].filter(y => y.reqs.length).reduce((n, y) => n + y.reqs.length * P + G2, 0))) + left, rh = small ? 7.4 : 22;
  return `<svg class="cover" width="${f1(w)}" height="${f1(rows.length * rh)}" viewBox="0 0 ${f1(w)} ${f1(rows.length * rh)}" ${small ? 'aria-hidden="true"' : 'role="group" aria-label="Every statement of the paper, by section"'}>${rows.map((x, r) => { let q = left; const y = r * rh; return (small ? '' : `<a href="#sec-${esc(x.ref)}" data-c="${esc(x.ref)}"><rect x="0" y="${y}" width="${left - 8}" height="${rh}" fill="transparent"/>${x.no ? `<text x="0" y="${y + 12.5}" font-size="13" fill="var(--muted)">${esc(x.no)}.</text>` : ''}<text x="64" y="${y + 12.5}" font-size="13.5" fill="var(--fg)">${esc(x.name)}</text></a>`) + [x, ...x.sub].filter(y => y.reqs.length).map(z => { const h = z.reqs.map((e, k) => { const st = held(e), qx = q + k * P, qy = y + (small ? .6 : 3), c = st === 'aside' ? `<rect x="${f1(qx)}" y="${f1(qy)}" width="${f1(s)}" height="${f1(s)}" rx="${small ? .8 : 1.8}" fill="none" stroke="var(--line-2)" stroke-width="1"/>` : F.square(qx, qy, s, KEEP[st], small ? { w: .7, r: .5 } : {}); return small ? c : `<a href="#req-${esc(e.id)}" data-r="${esc(e.id)}" tabindex="-1" aria-hidden="true"><rect x="${f1(q + k * P - 1)}" y="${y + 1}" width="${P}" height="${P + 2}" fill="transparent"/>${c}</a>`; }).join(''); q += z.reqs.length * P + G2; return h; }).join(''); }).join('')}</svg>`;
};
const reqRow = r => { const l = answers.get(r.id) || [], st = held(r); return `<div class="rw" id="req-${esc(r.id)}" data-held="${st}"><span class="mk"><i class="sq ${{ built: 'built', partial: 'partial', planned: '', none: 'none', aside: 'cut' }[st]}"></i></span><div class="l">${r.quote ? `<p class="said">“${passage(r)}”</p>` : '<p class="muted">all of this section</p>'}${r.gist ? `<p class="small muted">${say(r.gist)}</p>` : ''}${r.at === 'said' ? `<p class="small muted">${esc([r.who, r.on && said(r.on)].filter(Boolean).join(', '))}</p>` : ''}</div><div class="r">${r.aside ? `<span>Set aside: ${say(r.why || r.aside)}</span>` : l.length ? `<div class="short" style="color:var(--fg)">${l.map(i => itemRef(i)).join('')}</div>` : '<span>answered by nothing yet</span>'}</div></div>`; };
const PAPER = ($('.out a') || {}).href;
const paperView = () => {
  const a = reqs.filter(r => !r.aside), n = s => reqs.filter(r => held(r) === s).length, unread = [...secOf.values()].reduce((s, x) => s + x.unread.length, 0);
  const part = x => `<div class="grp" id="sec-${esc(x.ref)}">${x.sub.length || x.level > 2 ? `<h3><span>${x.no ? `§${esc(x.no)} ` : ''}${esc(x.name)}</span><em>${plural(x.reqs.length, 'statement')}${(l => l.length ? `, answered by ${plural(l.length, 'item')} ${squares(l)}` : '')([...new Set(x.reqs.flatMap(askedOf))].sort(byPlan))}</em></h3>` : ''}${x.reqs.map(reqRow).join('')}${x.unread.map(u => `<div class="rw"><span class="mk"><i class="sq none"></i></span><div class="l"><p class="said">${say(u)}</p></div><div class="r"><span>in no requirement yet</span></div></div>`).join('')}</div>`;
  const legend = [['built', 'met'], ['partial', 'partly met'], ['planned', 'planned'], ['none', 'answered by nothing yet'], ['aside', 'set aside with a reason']].filter(([s]) => n(s)).map(([s, t]) => `<button type="button" class="tg" data-held="${s}" aria-pressed="false"><i class="sq ${{ built: 'built', partial: 'partial', planned: '', none: 'none', aside: 'cut' }[s]}"></i>${n(s)} ${t}</button>`).join('');
  return `<article class="view" id="paper" data-title="The paper, statement by statement" hidden="until-found">${headOf(bigSec, 'The paper, statement by statement', `What ${PAPER ? `<a href="${esc(PAPER)}">the paper</a>` : 'the paper'} says and asks for, word for word, and the items that answer it: ${a.length} statements to be met, ${reqs.length - a.length} passages set aside with a reason.${''}${unread ? ` ${plural(unread, 'statement')} stand in no requirement yet.` : ''}`)}<div class="page"><section class="sec" id="paper-map" style="border:0;margin-top:30px;padding-top:0"><div class="hd"><div class="x"><h2>Its sections</h2><p>Every square is a statement. A click goes to it.</p></div></div><div class="wide only-wide">${coverOf(12, 9)}</div><div class="only-narrow">${coverNarrow()}</div><div class="tools" style="margin-left:0" id="helds">${legend}<span class="res" id="hres"></span></div></section>${[...sections.filter(x => x.reqs.length || x.unread.length || x.sub.some(y => y.reqs.length || y.unread.length)), ...(loose.length ? [{ ref: 'said', no: '', name: 'Said since, not written in the paper', reqs: loose, unread: [], sub: [] }] : [])].map(x => { const l = [x, ...x.sub].flatMap(y => y.reqs), b = l.filter(r => held(r) === 'built').length, w = l.filter(r => !r.aside).length; return `<details class="top"${''}><summary><span class="no">${x.no ? esc(x.no) + '.' : ''}</span><h2>${esc(x.name)}</h2><span class="muted">${w ? `${b} of ${plural(w, 'statement')} met` : 'nothing to be met'}${TONGUE}</span></summary>${[x, ...x.sub].filter(y => y.reqs.length || y.unread.length || y === x).map(part).join('')}</details>`; }).join('')}</div></article>`;
};

/* ---- rules, risks, code, and how the plan is kept ---- */
const moduleGraph = small => {
  const ids = modules.map(m => m.id), all = new Map(modules.map(m => [m.id, (m.uses || []).filter(u => u !== m.id && module.has(u))])), memo = f => { const known = new Map(), g = id => { if (!known.has(id)) { known.set(id, undefined); known.set(id, f(id, g)); } return known.get(id); }; return g; };
  const reach = memo((id, g) => new Set(all.get(id).flatMap(u => [u, ...(g(u) || [])]))), uses = new Map(ids.map(id => [id, all.get(id).filter(u => !all.get(id).some(v => v !== u && reach(v).has(u)))]));   // what is used through another is not drawn
  const up = new Map(ids.map(id => [id, []])); for (const id of ids) for (const u of uses.get(id)) up.get(u).push(id);
  const high = memo((id, g) => Math.max(-1, ...uses.get(id).map(u => g(u) ?? 0)) + 1), level = memo((id, g) => up.get(id).length ? Math.max(high(id), Math.min(...up.get(id).map(p => g(p) ?? 0)) - 1) : high(id)), top = Math.max(0, ...ids.map(level));
  const wide = id => small ? 6 : id[0] === '|' ? 10 : module.get(id).title.length * 6.5 + 20, gap = small ? 12 : 16, W = small ? 176 : 680, rh = small ? 76 / Math.max(1, top) : 66, H = top * rh + (small ? 8 : 30);
  const layers = [...Array(top + 1)].map(() => []), links = [], near = new Map(), join = (a, b) => { links.push([a, b]); push(near, a, b); push(near, b, a); };
  for (const id of ids) layers[level(id)].push(id);
  for (const id of ids) for (const u of uses.get(id)) { let a = id; for (let l = level(id) - 1; l > level(u); l--) { const d = `|${id}|${u}|${l}`; layers[l].push(d); join(a, d); a = d; } join(a, u); }      // a long line gets a place of its own in every layer it passes
  const x = new Map(); for (const l of layers) { let q = (W - l.reduce((s, id) => s + wide(id) + gap, -gap)) / 2; for (const id of l) { x.set(id, q + wide(id) / 2); q += wide(id) + gap; } }
  for (let n = 0; n < 24; n++) for (const l of n % 2 ? layers : [...layers].reverse()) {
    const want = new Map(l.map(id => [id, (near.get(id) || []).length ? near.get(id).reduce((s, v) => s + x.get(v), 0) / near.get(id).length : x.get(id)])); l.sort((a, b) => want.get(a) - want.get(b));
    let q = 0; for (const id of l) { q = Math.max(q + wide(id) / 2, want.get(id)); x.set(id, q); q += wide(id) / 2 + gap; }
    q = W; for (const id of [...l].reverse()) { q = Math.min(q - wide(id) / 2, x.get(id)); x.set(id, q); q -= wide(id) / 2 + gap; }
  }
  const mid = (Math.min(...ids.map(id => x.get(id) - wide(id) / 2)) + Math.max(...ids.map(id => x.get(id) + wide(id) / 2))) / 2; for (const [id, v] of x) x.set(id, v + W / 2 - mid);
  const y = id => H - (small ? 4 : 15) - (id[0] === '|' ? +id.split('|')[3] : level(id)) * rh, o = small ? 0 : 13;
  const lines = links.map(([a, b]) => { const y1 = y(a) + (a[0] === '|' ? 0 : o), y2 = y(b) - (b[0] === '|' ? 0 : o), m = (y1 + y2) / 2; return `<path d="M${f1(x.get(a))} ${f1(y1)}C${f1(x.get(a))} ${f1(m)} ${f1(x.get(b))} ${f1(m)} ${f1(x.get(b))} ${f1(y2)}" fill="none" stroke="var(--rm-edge)" stroke-width="${small ? 1 : 1.3}"/>`; }).join('');
  const marks = ids.map(id => small ? `<circle cx="${f1(x.get(id))}" cy="${f1(y(id))}" r="3" fill="var(--rm-blue)" stroke="var(--rm-blue-l)" stroke-width="1.2"/>` : `<a href="#module-${esc(id)}"><rect x="${f1(x.get(id) - wide(id) / 2)}" y="${f1(y(id) - 13)}" width="${f1(wide(id))}" height="26" rx="4" fill="var(--rm-blue)" stroke="var(--rm-blue-l)" stroke-width="1.1"/><text x="${f1(x.get(id))}" y="${f1(y(id) + 4.4)}" font-size="12.5" text-anchor="middle" fill="var(--rm-blue-t)">${esc(module.get(id).title)}</text></a>`).join('');
  return `<svg class="mods" width="${W}" height="${f1(H)}" viewBox="0 0 ${W} ${f1(H)}" ${small ? 'aria-hidden="true"' : 'role="group" aria-label="The modules: a line leads down to what a module uses"'}>${lines}${marks}</svg>`;
};
const MODE = { 'as-is': 'to copy unchanged', adapt: 'to copy, and change as noted', pattern: 'its design, in new code', reference: 'to read before building' };
const rulesView = () => {
  const row = (id, m, t, body, r) => `<div class="rw" id="${esc(id)}"><span class="mk">${m}</span><div class="l"><span class="t">${t}</span>${body}</div><div class="r">${r}</div></div>`, sec = (id, t, p, h) => h ? `<section class="sec" id="${id}"><div class="hd"><div class="x"><h2>${t}</h2>${p ? `<p>${p}</p>` : ''}</div></div>${h}</section>` : '';
  const noteRow = n => row(n.id, '', esc(n.title), n.points.map(p => `<p>${say(p)}</p>`).join(''), `<span>${esc(n.id)}${(n.for || []).length ? '' : ', for all work'}</span>${(n.for || []).length ? placeMarks(placesOf(n)) : ''}`);
  const src = new Map((M.sources || []).map(s => [s.id, s]));
  const cmds = [['next', 'what can be built now'], ['brief ID', 'everything it takes to build one item'], ['ask', 'what waits for a person'], ['status --since 2026-01-31', 'what moved since a date or a commit'], ['claim ID built -- COMMAND', 'run its test, and claim the item if it passes'], ['claim ID partial --missing "…"', 'a part of it'], ['claim D01 decided --pick 0 --by "…"', 'what somebody decided'], ['apply FILE', 'add entries, or change them'], ['spec --gaps', 'what the paper says that no requirement holds'], ['check --strict', 'hold the plan to every rule']], proj = Object.entries(M.commands || {});
  return `<article class="view" id="rules-view" data-title="Rules, risks and code" hidden="until-found">${headOf(bigRule, 'Rules, risks and code', 'What holds for all work, what has misled before, what the code is made of, and how this plan is kept. In the margin stand the places that a row bears on.', `<p class="to">${riskSaid()}: they stand where the order of the work is explained, <a href="#risks">under Risks</a></p>`)}<div class="page">${sec('rules-all', 'Rules', '', notes.filter(n => (n.kind || 'rule') === 'rule').map(noteRow).join(''))}${sec('traps', 'Traps', 'What looks right and is not.', notes.filter(n => n.kind === 'trap').map(noteRow).join(''))}${sec('modules', 'What the code is made of', 'A line leads down to what a module uses. What it uses through another is not drawn.', modules.length ? `<div class="wide" style="margin:6px 0 18px var(--a)">${moduleGraph(false)}</div>${modules.map(m => { const its = live.filter(i => (i.touches || []).includes(m.id)); return row('module-' + m.id, '', esc(m.title), `<p>${say(m.about || '')} <code class="muted">${esc(m.path || '')}</code></p>`, `${(m.uses || []).length ? `<span>uses ${m.uses.map(u => module.has(u) ? `<a href="#module-${esc(u)}">${esc(module.get(u).title)}</a>` : esc(u)).join(', ')}</span>` : ''}${its.length ? squares(its) : ''}`); }).join('')}` : '')}${sec('reuse', 'Code to take', 'Where something like it exists already.', reuse.map(r => row(r.id, '', say(r.title), `${r.change ? `<p>${say(r.change)}</p>` : ''}${(r.paths || []).length ? `<p>${r.paths.map(p => `<code>${esc(p)}</code>`).join(', ')} <button type="button" class="txt" data-copy="${esc(r.paths.join('\n'))}">Copy the paths</button></p>` : ''}`, `<span>${esc(r.id)}, ${MODE[r.mode || 'reference']}</span><span>${/^https?:/.test((src.get(r.from) || {}).path || '') ? `<a href="${esc(src.get(r.from).path)}">${esc(src.get(r.from).title)}</a>` : esc((src.get(r.from) || {}).title || r.from)}</span>${placeMarks(placesOf(r))}`)).join(''))}${sec('loop', 'How this plan is kept', '', `<div class="rw"><span class="mk"></span><div class="l"><p><b>A test names the item it holds</b>, in a comment above itself: <code>${esc(MARK)} check.tiles</code>. What no test can show is held by a report in the repository that names the item in the same way. <b>Built is refused</b> unless a test names the item and was seen passing; nobody types ready, queued or waiting, which follow from what an item needs.</p><p><b>A statement quotes the paper word for word.</b> When the paper changes, the quotations that no longer hold are named, and with them the items that rest on them. <b>Cut, never deleted</b>: an id is for good, because tests and commits carry it. <b>The history is the repository's log</b>: code, test and claim go in one commit.</p><p><b>To build one item</b>: take one from a lane nobody is in; read its brief; write the test of its outcome first, with its name above it, and see it fail; build until it passes; claim it; commit code, test and plan together.</p></div><div class="r"></div></div><div class="cmd"><div><h3>Commands of the plan</h3>${copyBtn(cmds.map(([c, t]) => `${TOOL} ${c}   # ${t}`).join('\n'), 'Copy')}</div><pre>${cmds.map(([c, t]) => `${esc(TOOL)} ${esc(c)}   <span class="muted"># ${esc(t)}</span>`).join('\n')}</pre>${proj.length ? `<div><h3>Commands of the project</h3>${copyBtn(proj.map(([k, c]) => `${c}   # ${k}`).join('\n'), 'Copy')}</div><pre>${proj.map(([k, c]) => `${esc(c)}   <span class="muted"># ${esc(k)}</span>`).join('\n')}</pre>` : ''}</div>`)}</div></article>`;
};

/* ---- search: everything that has an address ---- */
const INDEX = [
  ...places.map(p => ({ kind: 'Chapters', id: p.id, href: 'guide-' + p.id, t: p.title, s: p.over, m: () => p.mark(8), hay: [p.title, p.summary, p.over, p.lines.join(' ')].join(' ').toLowerCase(), k: 3 })),
  ...all.map(i => ({ kind: 'Items', id: i.id, href: i.id, t: i.title, s: i.id, w: i.state === 'cut' ? 'cut' : SAID[state(i)], m: () => sq(i), hay: hay.get(i.id), k: 2 })),
  ...[...decisions, ...externals].map(d => ({ kind: 'Decisions', id: d.id, href: d.id, t: plain(d.title), s: d.id, w: external.has(d.id) ? 'to provide' : dstate(d), m: () => dia(d), hay: [d.id, d.title, d.about, d.why, ...(d.options || []).flat()].join(' ').toLowerCase(), k: 2 })),
  ...[...notes, ...risks].map(n => ({ kind: 'Rules and risks', id: n.id, href: n.id, t: n.title, s: n.id, w: n.level ? 'risk' : { trap: 'trap', leave: 'left for later' }[n.kind] || 'rule', m: () => '', hay: [n.id, n.title, n.plan, ...(n.points || [])].join(' ').toLowerCase(), k: 1 })),
  ...reuse.map(n => ({ kind: 'Rules and risks', id: n.id, href: n.id, t: plain(n.title), s: n.id, w: 'code to take', m: () => '', hay: [n.id, n.title, n.change, ...(n.paths || [])].join(' ').toLowerCase(), k: 1 })),
  ...modules.map(n => ({ kind: 'Rules and risks', id: n.id, href: 'module-' + n.id, t: n.title, s: n.path, w: 'module', m: () => '', hay: [n.id, n.title, n.path, n.about].join(' ').toLowerCase(), k: 1 })),
  ...phases.map((p, n) => ({ kind: 'Rules and risks', id: p.id, href: 'phase-' + p.id, t: `${p.id} ${p.title}`, s: '', w: 'phase', m: () => '', hay: [p.id, p.title, p.goal, p.done].join(' ').toLowerCase(), k: 1 })),
  ...reqs.map(r => ({ kind: 'Statements of the paper', id: r.id, href: 'req-' + r.id, t: plain(r.gist || r.quote || r.at), s: secName(r.at), m: () => '', hay: [r.id, r.quote, r.gist, r.why].join(' ').toLowerCase(), k: 0 })),
];
const KINDS = ['Chapters', 'Items', 'Decisions', 'Rules and risks', 'Statements of the paper'];
const vocabulary = new Map(); for (const e of INDEX) if (e.k) for (const w of new Set((e.t + ' ' + e.s).toLowerCase().match(/[a-z][a-z-]{3,}/g) || [])) vocabulary.set(w, (vocabulary.get(w) || 0) + 1);
const apart = (a, b) => { let p = [...Array(b.length + 1).keys()]; for (let i = 1; i <= a.length; i++) { const q = [i]; for (let j = 1; j <= b.length; j++) q[j] = Math.min(p[j] + 1, q[j - 1] + 1, p[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1)); p = q; } return p[b.length]; };
const near = (w, words, n = 3) => [...words].map(v => [v, v.startsWith(w) || w.startsWith(v) ? 1 : apart(w, v)]).filter(([v, d]) => d <= Math.max(1, Math.floor(w.length / 3))).sort((a, b) => a[1] - b[1] || a[0].length - b[0].length).slice(0, n).map(x => x[0]);
const nearWords = q => { const l = [...new Set(q.filter(w => !INDEX.some(e => e.hay.includes(w))).flatMap(w => near(w, vocabulary.keys())))]; return l.length ? `Close to it: ${l.map(w => `<button type="button" class="txt" data-word="${esc(w)}">${esc(w)}</button>`).join(', ')}` : 'Nothing in the plan is spelt like it either.'; };
const find = q => { const w = terms(q); if (!w.length) return []; return INDEX.map(e => { if (!w.every(x => e.hay.includes(x))) return null; const t = e.t.toLowerCase(), id = e.id.toLowerCase(), whole = q.trim().toLowerCase(); return [(id === whole ? 100 : 0) + (id.startsWith(whole) ? 30 : 0) + (t.startsWith(whole) ? 24 : 0) + w.reduce((s, x) => s + (t.includes(x) ? 10 : id.includes(x) ? 8 : 0), 0) + e.k * 2, e]; }).filter(Boolean).sort((a, b) => b[0] - a[0]).map(x => x[1]); };
const pal = document.createElement('dialog'); pal.className = 'pal'; pal.setAttribute('aria-label', 'Search');
pal.innerHTML = `<div class="f"><svg width="18" height="18" viewBox="0 0 18 18" fill="none" stroke="var(--muted)" stroke-width="1.6" aria-hidden="true"><circle cx="7.6" cy="7.6" r="5.2"/><path d="M11.6 11.6L16 16"/></svg><input type="search" placeholder="Search chapters, items, decisions, rules, the paper" aria-label="Search" autocomplete="off" spellcheck="false" role="combobox" aria-expanded="true" aria-controls="found"></div><div class="rs" id="found" role="listbox"></div>`;
document.body.append(pal);
const lit = (s, w) => { let h = esc(s); for (const x of w) if (x.length > 3 || w.length === 1) h = h.replace(new RegExp(`(${x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')})(?![^<]*>)`, 'ig'), '<mark>$1</mark>'); return h; };
const look = (() => {
  const input = $('input', pal), box = $('.rs', pal); let at = 0, shown = [];
  const pick = n => { shown = $$('.o', box); at = Math.max(0, Math.min(shown.length - 1, n)); shown.forEach((o, k) => o.setAttribute('aria-selected', k === at)); if (shown[at]) shown[at].scrollIntoView({ block: 'nearest' }); };
  const row = (e, w) => `<a class="o" role="option" href="#${esc(e.href)}"><span class="mk">${e.m()}</span><span class="t">${lit(e.t, w)}${e.s ? `<small>${lit(e.s, w)}</small>` : ''}</span><span class="w">${esc(e.w || '')}</span></a>`;
  const paint = () => {
    const q = input.value, w = terms(q), l = find(q);
    if (!w.length) box.innerHTML = `<h3>Lists</h3>${[['items-all', `All ${live.length} items`, ''], ['items-ready', 'Items ready to build', of(live, 'ready').length], ['decisions', 'Decisions', waitN ? `${waitN} wait for the author` : ''], ['paper', 'The paper, statement by statement', reqs.length], ['rules', 'Rules, risks and code', ''], ['risks', 'Risks', risks.length], ['history', 'What moved', ''], ['text', 'All chapters in one text', '']].map(([h, t, n]) => `<a class="o" role="option" href="#${h}"><span></span><span class="t">${t}</span><span class="w">${n}</span></a>`).join('')}<h3>Chapters</h3>${INDEX.filter(e => e.kind === 'Chapters').map(e => row(e, [])).join('')}`;
    else if (!l.length) box.innerHTML = `<div class="no"><p><b>Nothing has “${esc(q.trim())}” in it.</b></p><p class="muted">Searched: ${places.length} chapters, ${all.length} items, ${decisions.length + externals.length} decisions, ${notes.length + risks.length} rules and risks, ${reqs.length} statements of the paper. Every word has to occur.</p><p>${nearWords(w)}</p>${w.length > 1 ? `<p>${w.map(x => [x, find(x).length]).filter(x => x[1]).map(([x, n]) => `<button type="button" class="txt" data-word="${esc(x)}">only “${esc(x)}”</button> <span class="muted">${n}</span>`).join(', ')}</p>` : ''}</div>`;
    else box.innerHTML = KINDS.map(k => [k, l.filter(e => e.kind === k)]).filter(([, x]) => x.length).sort((a, b) => l.indexOf(a[1][0]) - l.indexOf(b[1][0])).map(([k, x]) => `<h3>${k} <span>${x.length}</span></h3>${x.slice(0, 6).map(e => row(e, w)).join('')}${x.length > 6 && k === 'Items' ? `<a class="o" role="option" href="#items-with-${esc(encodeURIComponent(q.trim()))}"><span></span><span class="t">All ${x.length} items with “${esc(q.trim())}”</span><span></span></a>` : ''}`).join('');
    pick(0);
  };
  input.addEventListener('input', paint);
  input.addEventListener('keydown', e => { if (e.key === 'Escape') { e.preventDefault(); pal.close(); } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); pick(at + (e.key === 'ArrowDown' ? 1 : -1)); } else if (e.key === 'Enter' && shown[at]) { e.preventDefault(); shown[at].click(); } });
  box.addEventListener('click', e => { const w = e.target.closest('[data-word]'); if (w) { input.value = w.dataset.word; paint(); input.focus(); return; } if (e.target.closest('a')) pal.close(); });
  box.addEventListener('pointermove', e => { const o = e.target.closest('.o'); if (o && shown.indexOf(o) !== at) { const top = box.scrollTop; pick(shown.indexOf(o)); box.scrollTop = top; } });
  pal.addEventListener('click', e => { if (e.target === pal) pal.close(); });
  return (q = '') => { input.value = q; if (!pal.open) pal.showModal(); paint(); input.focus(); input.select(); };
})();

/* ---- put it on the page ---- */
const main = $('#main'), front = $('#front');
front.dataset.title = '';
mast(); turned(); lists(); NARROW.addEventListener('change', turned);
$('#now').insertAdjacentHTML('beforeend', '<p class="whole"><button type="button" class="txt" data-whole>Show the whole figure</button><span class="muted">, which is wider than this screen and moves sideways</span></p>');
main.insertAdjacentHTML('beforeend', `<article class="view" id="text" data-title="The whole text" hidden="until-found"><div class="page"><h1 tabindex="-1">${esc(NAME)}</h1><p class="lead">${say(M.lead)}</p><p class="muted">The ${told.length} chapters as one text, to read or to print. <a href="#guide">One by one</a></p></div></article>` + places.map(sheet).join('') + itemsView() + decisionsView() + paperView() + rulesView());
for (const host of $$('.demo')) G.DEMOS[host.dataset.demo](host);
const SIDE = '<svg width="18" height="16" viewBox="0 0 18 16" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true"><rect x=".8" y=".8" width="16.4" height="14.4" rx="2.4"/><path d="M6.8 .8V15.2M2.9 4.4H4.7M2.9 7.4H4.7"/></svg>';      // a page with its drawer
$('#bar').innerHTML = `<button type="button" class="side" data-drawer aria-controls="drawer" aria-expanded="false" aria-label="Chapters and theme" title="Chapters and theme">${SIDE}</button><div class="page"><a class="home" href="#top" aria-label="${esc(NAME)}: the front"><svg width="22" height="18" viewBox="0 0 22 18" fill="none" stroke="var(--fg)" stroke-width="1.5" aria-hidden="true"><path d="M5.6 5H16.4M9 5V10Q9 13 12 13H13.4"/><circle cx="3.4" cy="5" r="2.4" fill="var(--rm-pink)"/><circle cx="18.6" cy="5" r="2.4" fill="var(--rm-blue)"/><circle cx="15.8" cy="13" r="2.4" fill="var(--rm-purple)"/></svg><span>${esc(NAME)}</span></a><div class="here"></div><nav aria-label="The page"><button type="button" class="chs" data-drawer aria-controls="drawer" aria-expanded="false">Chapters</button><a href="#items">Items</a><a href="#decisions">Decisions${waitN ? ` <b>${waitN}</b>` : ''}</a><a href="#paper">Paper</a><a href="#rules">Rules</a><button type="button" class="find" aria-label="Search"><svg width="14" height="14" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><circle cx="7.6" cy="7.6" r="5.2"/><path d="M11.6 11.6L16 16"/></svg><span>Search</span><kbd>/</kbd></button></nav></div>`;
$('.find').addEventListener('click', () => look());

/* ---- the drawer at the left: the chapters, and how the page looks. Where the window has room it stands beside the page and
   stays as the reader left it; elsewhere it lies over the page, and closes once something is chosen ---- */
const Drawer = (() => {
  const el = $('#drawer'), scrim = $('#scrim'), root = document.documentElement, ROOM = matchMedia('(min-width:1720px)'), LOOK = 'development-plan:theme';
  const groups = [...parts.map(p => [p.title, p.places]), ['Not in the text yet', places.filter(p => !told.includes(p))]].filter(([, l]) => l.length);
  const row = p => entry(p).replace('data-key', `data-p="${esc(p.id)}" style="--tint:var(--c-${p.hue})" tabindex="-1" data-key`);
  const looks = [['', 'system', 'as the system has it'], ['light', 'light', ''], ['dark', 'dark', '']];
  el.innerHTML = `<header><button type="button" class="side" data-drawer aria-controls="drawer" aria-label="Close" title="Close">${SIDE}</button><h2 id="h-guide">The project, explained</h2></header>
<div class="roll"><nav class="ways" aria-label="Lists"><a href="#items">Items</a><a href="#decisions">Decisions${waitN ? ` <b>${waitN}</b>` : ''}</a><a href="#paper">Paper</a><a href="#rules">Rules, risks and code</a></nav>
<nav id="guide" aria-labelledby="h-guide"><p class="muted small">${told.length} chapters, from first principles to the open questions; about ${minutes >= 55 ? 'an hour' : minutes + ' minutes'} to read. <a href="#text">All in one text</a>, <button type="button" class="txt" data-titles></button></p>${groups.map(([title, l]) => `<h3>${esc(title)}</h3>${l.map(row).join('')}`).join('')}</nav></div>
<footer><fieldset class="look"><legend>Theme</legend>${looks.map(([v, name, said]) => `<label${said && ` title="${said}"`}><input type="radio" name="theme" value="${v}"><i class="sw ${name}"></i><span>${name}</span></label>`).join('')}</fieldset></footer>`;
  const roll = $('.roll', el), rows = $$('#guide .ch', el); let on = false, from = null;
  const bring = (r, middle) => { const top = r.getBoundingClientRect().top - roll.getBoundingClientRect().top, over = top < 8 || top + r.offsetHeight > roll.clientHeight - 8; if (middle || over) roll.scrollTop += top - (roll.clientHeight - r.offsetHeight) / 2; };
  const rove = r => { for (const x of rows) x.tabIndex = x === r ? 0 : -1; };
  const set = (v, { keep = true, focus = true } = {}) => {
    const beside = ROOM.matches, was = on; on = v;
    el.classList.toggle('open', v); el.inert = !v; document.body.classList.toggle('beside', v && beside); scrim.classList.toggle('open', v && !beside);
    $('#main').inert = $('#bar').inert = v && !beside;
    for (const b of $$('#bar [data-drawer]')) b.setAttribute('aria-expanded', v);
    if (v === was) return;
    if (v) { from = document.activeElement; const r = $('.ch[aria-current]', el) || rows[0]; bring(r, r.hasAttribute('aria-current')); if (focus) r.focus({ preventScroll: true }); }
    else if (focus) (from && from.isConnected && from !== document.body ? from : $('#bar .side')).focus({ preventScroll: true });
    if (keep && beside) store(':drawer', v);
  };
  const at = p => { for (const r of rows) r.toggleAttribute('aria-current', !!p && r.dataset.key === p.id); const r = $('.ch[aria-current]', el); rove(r || rows[0]); if (r && on) bring(r); };
  const titles = v => { el.classList.toggle('titles', v); $('[data-titles]', el).textContent = v ? 'with a line on each' : 'titles only'; for (const r of rows) r.toggleAttribute('data-quiet', !v); };      // without the lines, pointing at a title gives them
  const theme = v => { if (v) root.dataset.theme = v; else delete root.dataset.theme; for (const r of $$('[name=theme]', el)) r.checked = r.value === v; dispatchEvent(new Event('theme')); };
  const settle = () => { el.style.transition = 'none'; if (ROOM.matches) set(store(':drawer') !== false, { keep: false, focus: false }); else set(false, { keep: false, focus: false }); el.getBoundingClientRect(); el.style.transition = ''; };      // it stands there, and does not slide in
  titles(store(':titles') === true); theme(root.dataset.theme || ''); settle(); ROOM.addEventListener('change', () => { set(false, { keep: false, focus: false }); settle(); });
  scrim.addEventListener('click', () => set(false));
  el.addEventListener('change', e => { if (e.target.name !== 'theme') return; const v = e.target.value; try { if (v) localStorage.setItem(LOOK, v); else localStorage.removeItem(LOOK); } catch (x) {} theme(v); });
  addEventListener('storage', e => { if (e.key === LOOK) theme(e.newValue || ''); });
  el.addEventListener('keydown', e => {
    if (e.key === 'Escape' && !ROOM.matches) { e.preventDefault(); set(false); return; }
    const k = rows.indexOf(e.target), to = { ArrowDown: k + 1, ArrowUp: k - 1, Home: 0, End: rows.length - 1 }[e.key]; if (k < 0 || to === undefined) return;
    e.preventDefault(); const r = rows[Math.max(0, Math.min(rows.length - 1, to))]; rove(r); r.focus({ preventScroll: true }); bring(r);
  });
  // paper is white, whatever the screen is
  let look = null; addEventListener('beforeprint', () => { look = root.dataset.theme || ''; root.dataset.theme = 'light'; root.dataset.print = ''; dispatchEvent(new Event('theme')); }); addEventListener('afterprint', () => { delete root.dataset.print; if (look !== null) theme(look); look = null; });
  return { at, open: () => set(true), toggle: () => set(!on), chosen: () => { if (on && !ROOM.matches) set(false, { focus: false }); }, titles: () => { const v = !el.classList.contains('titles'); titles(v); store(':titles', v); const r = $('.ch[aria-current]', el); if (r) bring(r, true); } };
})();

/* ---- one address for each thing ---- */
const views = $$('.view'); let now = front, key = 0, seq = 0;
const NAMES = { '': 'front', top: 'front', front: 'front', now: 'front', roadmap: 'front', turned: 'front', lists: 'front', next: 'items', history: 'items', ask: 'decisions', spec: 'paper', readme: 'paper', traps: 'rules-view', rules: 'rules-view', risks: 'guide-order', modules: 'rules-view', reuse: 'rules-view', loop: 'rules-view' };
const setFilter = h => { const m = /^items-(?:(far|with)-)?(.+)$/.exec(h); if (!m) return; Object.assign(FILTER, NONE); if (m[1] === 'far') FILTER.far = m[2]; else if (m[1] === 'with') FILTER.q = m[2]; else if (phase.has(m[2])) FILTER.phase = m[2]; else if (STATES.includes(m[2]) || m[2] === 'cut') FILTER.state = m[2]; else if (places.some(p => p.id === m[2])) FILTER.place = m[2]; listItems(); };
const resolve = h => {
  if (h === 'main') return { view: now, el: $('h1', now), here: true };
  if (h === 'guide') return { view: now, drawer: true };
  if (/^items-/.test(h)) return { view: $('#items'), el: h === 'items-all' ? $('#items') : $('#next'), filter: true };
  if (NAMES[h] !== undefined) return { view: document.getElementById(NAMES[h]), el: ['', 'top', 'rules', 'spec', 'ask'].includes(h) || NAMES[h] === h ? null : document.getElementById(h) };
  const el = document.getElementById(h) || (/^guide-/.test(h) ? null : document.getElementById('guide-' + h));
  if (!el || !el.closest('.view')) return null;
  return { view: el.closest('.view'), el: el.classList.contains('view') ? null : el };
};
const lost = h => { const ids = [...itemAny.keys(), ...decision.keys(), ...external.keys(), ...note.keys(), ...risk.keys(), ...reqs.map(r => 'req-' + r.id), ...places.map(p => 'guide-' + p.id)], l = near(h, ids, 4); let b = $('.lost'); if (!b) { b = document.createElement('div'); b.className = 'lost'; main.prepend(b); } b.innerHTML = `<div class="page"><b>Nothing here has the address #${esc(h)}.</b>${l.length ? `<span>Close to it: ${l.map(id => `<a href="#${esc(id)}">${esc(id)}</a>`).join(', ')}</span>` : ''}<button type="button" class="txt" data-look="${esc(h.replace(/^(req|sec|guide|phase|area)-/, '').replace(/[-.]/g, ' '))}">Search for it</button></div>`; };
const seat = v => { const p = places.find(x => 'guide-' + x.id === v.id), slot = $('.head .map', v); if (slot && p) Mini.show(p, slot); else if (slot) Mini.show(null, slot); return p; };
const show = v => {
  if (v !== now) { now.hidden = 'until-found'; now.setAttribute('hidden', 'until-found'); v.removeAttribute('hidden'); now = v; }
  { const whole = v.id === 'text'; if (whole !== main.classList.contains('paper')) { main.classList.toggle('paper', whole); for (const s of $$('.sheet')) if (s !== v) whole ? s.removeAttribute('hidden') : s.setAttribute('hidden', 'until-found'); } }
  const p = seat(v), title = v.dataset.title; document.title = title ? `${title} · ${NAME}` : NAME;
  const here = $('.here'), q = $('#bar'); here.innerHTML = p ? `${p.mark(9)}<span class="t">${esc(p.title)}</span><span class="pn">${[[-1, 'M9 3L4 8L9 13', 'Before'], [1, 'M5 3L10 8L5 13', 'Next']].map(([d, path, w]) => { const q = places[p.k + d]; return q ? `<a href="#guide-${esc(q.id)}" data-p="${esc(q.id)}" aria-label="${w}: ${esc(q.title)}" title="${w}, by the arrow keys too"><svg width="14" height="16" viewBox="0 0 14 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="${path}"/></svg></a>` : ''; }).join('')}</span>` : `<span class="t">${esc(title || '')}</span>`;
  for (const a of $$('#bar nav a')) a.toggleAttribute('aria-current', a.getAttribute('href') === '#' + v.id.replace('-view', ''));
  q.classList.toggle('list', !p); Drawer.at(p); bared();
};
const bared = () => $('#bar').classList.toggle('past', now !== front && scrollY > ($('.head h1', now) || now).getBoundingClientRect().bottom + scrollY - 48);
addEventListener('scroll', () => bared(), { passive: true });
let hit = null, shown = '', ready = false;
const go = (h, y) => {
  const r = resolve(h), b = $('.lost'); if (b) b.remove();
  if (!r) { Drawer.chosen(); shown = h; if (now !== front) show(front); lost(h); scrollTo(0, 0); return; }
  if (r.drawer) { shown = h; if (!ready) show(now); Drawer.open(); return; }
  Drawer.chosen();
  if (r.filter) setFilter(h);
  const other = r.view !== now, from = other && spot(now), run = () => {
    shown = h; show(r.view); if (hit) hit.classList.remove('hit'); hit = null;
    if (r.el) { for (let d = r.el.closest('details'); d; d = d.parentElement && d.parentElement.closest('details')) d.open = true; if (r.el.matches('.it,.rw,.q,.req,li')) { hit = r.el; hit.classList.add('hit'); } }
    if (y !== undefined) scrollTo(0, y); else if (r.el) r.el.scrollIntoView({ block: 'start', behavior: other || still ? 'auto' : 'smooth' }); else scrollTo(0, 0);
    if (other) { const t = r.el && r.el.matches('details') ? $('summary', r.el) : $('h1', r.view); if (t) t.focus({ preventScroll: true }); }
  };
  if (!ready || !other || still || !document.startViewTransition || document.hidden) { run(); return; }
  const a = from && from(r.view), t = document.startViewTransition(() => { if (a) a.remove(); run(); const b = a && spot(now)(r.view, true); if (b) t0 = b; });
  let t0 = null; t.finished.finally(() => { if (t0) t0.remove(); for (const e of $$('[style*="view-transition-name"]')) e.style.viewTransitionName = ''; });
};
/* The circle that stands for a sheet, in the figure and on the sheet, lent a name for the length of the change. In the
   figure a stand-in does it, since a part of a drawing cannot be named. */
const spot = v => (other, second) => {
  const on = v === front ? other : v, p = places.find(x => 'guide-' + x.id === (v === front && !second ? other.id : v === front ? came : v.id)); if (!p || !p.node) return null;
  if (v !== front) { came = v.id; const m = $('.head .mk svg', v); if (!m || m.getBoundingClientRect().bottom < 48) return null; const s = document.createElement('i'); m.style.viewTransitionName = 'place'; s.remove = () => { m.style.viewTransitionName = ''; }; return s; }
  const c = $(`.rm-n[data-n="${p.node.key}"] circle`, front), b = c && c.getBoundingClientRect(); if (!b || !b.width || b.top < 48 || b.bottom > innerHeight) return null;
  const s = document.createElement('div'); s.style.cssText = `position:fixed;left:${b.left - 1}px;top:${b.top - 1}px;width:${b.width + 2}px;height:${b.height + 2}px;view-transition-name:place;pointer-events:none`; s.innerHTML = p.mark(23).replace(/width="\d+" height="\d+"/, 'width="100%" height="100%"'); document.body.append(s); return s;
};
let came = '';
const spots = (() => { try { return JSON.parse(sessionStorage.getItem('spots')) || {}; } catch (e) { return {}; } })();
const mark = () => { key = (history.state && history.state.k) || `${Date.now()}-${++seq}`; if (!history.state || !history.state.k) history.replaceState({ k: key }, ''); };
history.scrollRestoration = 'manual';
addEventListener('scroll', () => { if (hash() === shown) spots[key] = Math.round(scrollY); }, { passive: true });      // the browser scrolls to an address of its own accord, before this page hears of it
addEventListener('pagehide', () => { try { sessionStorage.setItem('spots', JSON.stringify(spots)); } catch (e) {} });
const hash = () => { try { return decodeURIComponent(location.hash.slice(1)); } catch (e) { return location.hash.slice(1); } };
const visit = async h => { if (document.fullscreenElement) try { await document.exitFullscreen(); } catch (e) {} if (h === hash()) { go(h); return; } try { history.pushState(null, '', '#' + encodeURI(h)); } catch (e) { location.hash = h; return; } mark(); go(h); };      // a step inside the page; an address typed or gone back to comes by the event below
addEventListener('hashchange', () => { const back = history.state && history.state.k; mark(); go(hash(), back ? spots[key] : undefined); });
// the browser's own search in the page finds words in views that are closed: they open, and the address follows
for (const v of views) v.addEventListener('beforematch', () => { if (v === now) return; show(v); const r = resolve(hash()); if (r && r.view === v) return; shown = v === front ? 'top' : v.id.replace('-view', ''); try { history.pushState(null, '', '#' + shown); } catch (e) {} mark(); });
{ const back = history.state && history.state.k; mark(); listItems(); go(hash(), back ? spots[key] : undefined); ready = true; }
addEventListener('typeset', () => { const d = $('#distance'); if (d) d.dataset.w = ''; wide(); if (hash() && !moved) go(hash()); });
let moved = false; for (const e of ['wheel', 'keydown', 'pointerdown', 'touchstart']) addEventListener(e, () => { moved = true; }, { passive: true, once: true });

/* ---- what a reader can do ---- */
const wide = () => { const d = $('#distance'); if (d && d.clientWidth && d.dataset.w !== String(d.clientWidth)) { d.dataset.w = d.clientWidth; d.innerHTML = distance(d.clientWidth); const c = $('#curve'); c.innerHTML = curveOf(Math.min(860, c.clientWidth)); } };
new ResizeObserver(wide).observe($('#distance'));
const copy = async t => { try { await navigator.clipboard.writeText(t); return true; } catch (e) { const a = document.createElement('textarea'); a.value = t; a.style.cssText = 'position:fixed;opacity:0'; document.body.append(a); a.select(); let ok = false; try { ok = document.execCommand('copy'); } catch (x) {} a.remove(); return ok; } };
const flash = (b, ok) => { const t = b.textContent; b.style.minWidth = b.offsetWidth + 'px'; b.textContent = ok ? 'Copied' : 'Copy failed'; setTimeout(() => { b.textContent = t; b.style.minWidth = ''; }, 1400); };
const answered = store(':answers') || {};
for (const id in answered) { const d = decision.get(id), x = external.get(id); if (!(d ? /open|assumed/.test(dstate(d)) : x && x.state !== 'done')) delete answered[id]; }      // what has been recorded since needs no answer
const tray = () => { for (const b of $$('[data-unpick]')) { const a = answered[b.dataset.unpick]; b.hidden = !(a && (a.pick != null || a.own)); } const n = Object.values(answered).filter(a => a.pick != null || a.own).length; $('#tray').hidden = !n; $('#tray-n').textContent = plural(n, 'answer'); store(':answers', answered); };
for (const el of $$('[data-pick]')) if ((answered[el.dataset.pick] || {}).pick === +el.value) el.checked = true;
for (const el of $$('[data-own]')) el.value = (answered[el.dataset.own] || {}).own || '';
tray();
const answerText = () => { const out = []; for (const [id, a] of Object.entries(answered)) { const d = decision.get(id), x = external.get(id); if (d && (a.pick != null || a.own)) out.push(`${id} ${d.title}\n  ${[a.pick != null && d.options[a.pick] ? `option ${a.pick}, ${d.options[a.pick][0]}` : '', a.own ? `in my words: ${a.own}` : ''].filter(Boolean).join('; ')}`); else if (x && a.own) out.push(`${id} ${x.title}\n  it is there: ${a.own}`); } return `Answers for "${NAME}":\n\n${out.join('\n')}\n\nRecord each: ${TOOL} claim ID decided --pick N --said "…" --by WHO, and claim ID done --said "…" for what is there now.`; };
document.addEventListener('input', e => { const t = e.target, p = t.dataset.pick, o = t.dataset.own; if (p) answered[p] = { ...answered[p], pick: +t.value }; else if (o) answered[o] = { ...answered[o], own: t.value.trim() || undefined }; else { if (t.id === 'iq') { FILTER.q = t.value; if (!FILTER.own) FILTER.state = t.value.trim() ? '' : 'ready'; listItems(); } return; } tray(); });
document.addEventListener('click', async e => {
  const t = s => e.target.closest(s), c = t('[data-copy]');
  if (t('[data-drawer]')) { Drawer.toggle(); return; }
  if (t('[data-titles]')) { Drawer.titles(); return; }
  if (c) { flash(c, await copy(c.dataset.copy)); return; }
  if (t('#tray-copy')) { flash($('#tray-copy'), await copy(answerText())); return; }
  if (t('#tray-clear')) { for (const k in answered) delete answered[k]; for (const x of $$('[data-pick]')) x.checked = false; for (const x of $$('[data-own]')) x.value = ''; tray(); return; }
  const un = t('[data-unpick]'); if (un) { const q = un.closest('.q'); delete answered[un.dataset.unpick]; for (const x of $$('[data-pick]', q)) x.checked = false; $('[data-own]', q).value = ''; tray(); return; }
  const g = t('.tg[data-k]'); if (g) { const { k, v } = g.dataset; FILTER[k] = FILTER[k] === v ? '' : v; FILTER.far = ''; FILTER.own = true; listItems(); return; }
  if (t('[data-clear]')) { Object.assign(FILTER, NONE, { q: FILTER.q }); listItems(); return; }
  const dr = t('[data-drop]'); if (dr) { FILTER[dr.dataset.drop] = ''; FILTER.own = true; listItems(); return; }
  const wd = t('#rows [data-word]'); if (wd) { FILTER.q = wd.dataset.word; listItems(); return; }
  const lk = t('[data-look]'); if (lk) { look(lk.dataset.look); return; }
  const hd = t('#helds .tg'); if (hd) { const on = hd.getAttribute('aria-pressed') !== 'true', s = hd.dataset.held; for (const b of $$('#helds .tg')) b.setAttribute('aria-pressed', on && b === hd); let n = 0; for (const r of $$('#paper .rw[data-held]')) { r.hidden = on && r.dataset.held !== s; n += !r.hidden; } for (const g of $$('#paper .grp')) g.hidden = on && !$('.rw:not([hidden])', g); for (const d of $$('#paper .top')) { d.hidden = on && !$('.rw:not([hidden])', d); d.open = on; } $('#hres').textContent = on ? plural(n, 'statement') : ''; return; }
  const row = t('.it>summary'); if (row) { const d = row.parentElement, h = d.open ? now.id : d.id; shown = h; try { history.replaceState(history.state, '', '#' + encodeURI(h)); } catch (x) {} return; }      // it is about to open, or to close
  if (t('[data-whole]')) { $('#now').classList.add('open'); return; }
  if (t('[data-seen]')) { remember(); $('#since').hidden = true; F.rest(); return; }
  const a = t('a[href^="#"]'); if (a && !e.defaultPrevented && !e.button && !e.ctrlKey && !e.metaKey && !e.shiftKey && !e.altKey) { e.preventDefault(); const h = decodeURIComponent(a.getAttribute('href').slice(1)); if (h === 'guide') { Drawer.open(); return; } visit(h); }
});
document.addEventListener('keydown', e => {
  if (e.ctrlKey || e.metaKey || e.altKey || pal.open) return;
  const typing = e.target.closest('input:not([type=radio]),textarea,select,[contenteditable]');
  if (e.key === '/' && !typing) { e.preventDefault(); look(); return; }
  if ((e.key === 'ArrowRight' || e.key === 'ArrowLeft') && !e.target.closest('input,textarea,select,.rm,.tb,.it[open]') && !e.shiftKey) { const p = places.find(x => 'guide-' + x.id === now.id), q = p && places[p.k + (e.key === 'ArrowRight' ? 1 : -1)]; if (q) visit('guide-' + q.id); }
});
// what waits for an item is drawn when the item is opened: closed, they would be ten thousand squares
document.addEventListener('toggle', e => { const s = e.target.open && $('[data-holds]:empty', e.target); if (s) s.outerHTML = squares(holds(s.dataset.holds).map(x => byId.get(x)).sort(byPlan)); }, true);
// pointing at an item of the picture of distances lights what it needs and what waits for it
$('#distance').addEventListener('pointerover', e => { const a = e.target.closest('[data-i]'), svg = $('svg', e.currentTarget); if (!svg) return; svg.classList.toggle('dim', !!a); if (!a) return; const l = new Set([a.dataset.i, ...above(a.dataset.i), ...below(a.dataset.i)]); for (const s of $$('.s', svg)) s.classList.toggle('lit', l.has(s.dataset.i)); });
$('#distance').addEventListener('pointerleave', e => { const svg = $('svg', e.currentTarget); if (svg) svg.classList.remove('dim'); });
// what is kept lit in the figure says so under it
F.fig.addEventListener('pinned', e => { const s = $('.rm-said', F.fig), p = e.detail; F.fig.classList.toggle('kept', !!p); s.dataset.was ||= s.innerHTML; if (!p) { s.innerHTML = s.dataset.was; return; } if (p[0] === 'p') { const x = phase.get(p[1]); s.innerHTML = `<b>${esc(x.id)} ${esc(x.title)}.</b> ${say(stop(x.goal || ''))} ${x.done ? `Done when ${say(stop(x.done))} ` : ''}<a href="#items-${esc(x.id)}">Its items</a>`; } else if (p[0] === 's') s.innerHTML = `<b>${plural(of(live, p[1]).length, 'item')} ${SAID[p[1]]}.</b> <a href="#items-${esc(p[1])}">List them</a>`; });

/* ---- what moved since this reader last looked ---- */
const states = Object.fromEntries(all.map(i => [i.id, i.state || 'open'])), remember = () => store(':seen', { on: new Date().toISOString(), states });
{ const s = store(':seen'); if (!s || !s.states) remember(); else { const mv = all.filter(i => i.id in s.states && s.states[i.id] !== (i.state || 'open') && (i.state === 'built')), add = all.filter(i => !(i.id in s.states)), el = $('#since'); if (mv.length || add.length) { el.hidden = false; el.innerHTML = `<i></i><span>${[mv.length && `<b>${mv.length} built</b>`, add.length && `${add.length} added`].filter(Boolean).join(', ')} since ${said(s.on)}, <button type="button" class="txt" data-seen>mark as seen</button></span>`; const l = new Set([...mv, ...add].map(i => i.id)); el.addEventListener('pointerenter', () => F.light({ items: l })); el.addEventListener('pointerleave', () => F.rest()); } } }
addEventListener('claude:export', e => { e.detail.setRows('#items', all.map(i => ({ ID: i.id, Title: i.title, Area: (areas.get(areaOf(i)) || {}).title || areaOf(i), Phase: i.phase || '', State: i.state === 'cut' ? 'cut' : state(i), Outcome: i.outcome || '', Answers: (i.answers || []).join(', '), Needs: (i.needs || []).join(', '), 'Held by': (proof.get(i.id) || []).map(x => `${x.test} (${x.file})`).join('; ') }))); });
/* ---- for build.py: the page's rule against GHL's runs, what the text points at in vain, addresses and links that lead nowhere,
   and in every view, with all of it unfolded: does it begin at the top, and does it stay within the window ---- */
if (new URLSearchParams(location.search).get('figure')) {
  const ids = [...itemAny.keys(), ...decision.keys(), ...external.keys(), ...note.keys(), ...risk.keys(), ...taken.keys(), ...reqs.map(r => 'req-' + r.id), ...[...secOf.keys()].map(s => 'sec-' + s), ...phases.map(p => 'phase-' + p.id), ...[...areas.keys()].map(a => 'area-' + a), ...modules.map(m => 'module-' + m.id), ...places.map(p => 'guide-' + p.id), 'guide', ...Object.keys(NAMES)];
  const links = $$('a[href^="#"]').map(a => decodeURIComponent(a.getAttribute('href').slice(1))), out = document.createElement('textarea');
  out.id = 'page-check';
  const amiss = [];
  for (const v of views) {
    show(v); for (const d of $$('details', v)) d.open = true;
    const low = Math.round(v.getBoundingClientRect().top + scrollY - $('#bar').offsetHeight), W = document.documentElement.clientWidth, H = innerHeight;
    if (low) amiss.push(`${v.id} begins ${low} pixels under the bar`);
    for (const e of $$('*', v)) { const r = e.getBoundingClientRect(); if (r.right > W + 1 && r.width && !e.closest('.sr') && !e.closest('svg svg, .rm-scroll, .tb, .wide, .eq, pre')) { amiss.push(`${v.id}: ${e.tagName.toLowerCase()}.${String(e.className.baseVal ?? e.className).split(' ')[0]} “${e.textContent.trim().slice(0, 40)}” reaches to ${Math.round(r.right)}`); break; } }
  }
  show(front);
  Drawer.open(); { const roll = $('#drawer .roll'), W = $('#drawer').getBoundingClientRect().right; if (roll.scrollWidth > roll.clientWidth) amiss.push(`the drawer is ${roll.scrollWidth} wide inside and ${roll.clientWidth} outside`); for (const e of $$('#drawer *')) if (e.getBoundingClientRect().width && e.getBoundingClientRect().right > W + 1 && !e.closest('.sqs')) { amiss.push(`the drawer: “${e.textContent.trim().slice(0, 40)}” reaches out of it`); break; } }
  out.textContent = JSON.stringify({ gates: G.rule.gates, chapters: places.filter(p => p.lines.length).length, pictures: $$('.demo canvas').length, addresses: ids.length, links: links.length, views: views.length, width: innerWidth, amiss, wrong, dead: [...new Set([...ids, ...links])].filter(h => !resolve(h)), asGhl: Object.fromEntries([...G.circuits.values()].map(c => [c.id, G.asGhl(G.rule, c)])), generations: [...G.circuits.values()].reduce((n, c) => n + c.ghl.n, 0) });
  document.body.append(out);
}
window.page = { places, wrong, find, far, distance, go, visit, works, resolve, INDEX };
})();
