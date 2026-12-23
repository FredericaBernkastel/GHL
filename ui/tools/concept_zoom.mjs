// Concept art: zooming past the icons, into the rule's network. Run by ui/tools/concept_zoom.py, which says what
// this is and where its data comes from.
//
//     node ui/tools/concept_zoom.mjs OUT [frame ...]        OUT: where data.json is, and where the frames are written
//
// A cell is not drawn as a thing of its own. The automaton is one circuit: the rule's network once for every cell, and
// what the netlist calls the network's inputs are wires from the five bits a cell keeps, read by gates of that cell
// and of the four cells that share a wall with it. That circuit is laid out as the one graph it is, by a
// force-directed layout run on the whole lattice at once, and nothing else is drawn: no tile, no wall, no pin, no
// road, no icon. (The network is one lane of what the engine runs on 32 cells at once; the loom is that reading.)
//
//   the bits     five rings a cell: where it keeps its state. Output k of the cell's network is wired into ring k
//   the wires    from a ring to every gate that reads the bit, in its own cell and the four beside it; and from gate
//                to gate. A wire at one takes the colour of the cell it starts in
//
// Checked before anything is drawn: every cell's network, fed from the five cells as drawn, gives the state the engine
// gave that cell a generation later; every wire drawn from a kept bit has that bit of the cell it starts in; every
// wire into a kept bit has the bit the engine keeps there next; and no wire joins cells that do not share a wall.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, "..", "..");
const OUT = process.argv[2];
const ONLY = process.argv.slice(3);
const D = JSON.parse(fs.readFileSync(path.join(OUT, "data.json"), "utf8"));
const W = 2560, H = 1440;
const OPS = { NOT: 0, AND: 1, OR: 2, XOR: 3 };
const C = { bg: "#03080D", bg2: "#081419", bg3: "#0F2330", line: "#1B3550", ink: "#DCEBF2", ink2: "#8FA9C9", ink3: "#6A84A6", holo: "#6C8DE0", holo2: "#82BEE9",
  hot: "#DA8B64", accent: "#45E6D6", dim: "#22405f", vacuum: "#4f7fb5" };
const f1 = (v) => (Math.round(v * 10) / 10).toString();
const assert = (ok, msg) => { if (!ok) throw new Error(msg); };

// ---- the network -------------------------------------------------------------------------------------------------
function readNet(file) {
  const names = [], gates = [], outputs = {}, idx = {};
  let nIn = 0;
  for (const line of fs.readFileSync(file, "utf8").split(/\r?\n/)) {
    const t = line.split("#")[0].trim().split(/\s+/).filter(Boolean);
    if (!t.length) continue;
    if (t[0] === "INPUT") { for (const n of t.slice(1)) { idx[n] = names.length; names.push(n); } nIn = names.length; }
    else if (t[0] === "OUTPUT") outputs[t[1]] = idx[t[2]];
    else { const a = t.slice(3).map((x) => idx[x]); idx[t[0]] = names.length; names.push(t[0]); gates.push([OPS[t[2]], a[0], a.length > 1 ? a[1] : a[0]]); }
  }
  const out = Object.keys(outputs).map((_, k) => outputs["o" + k]);
  const level = new Int32Array(names.length);
  gates.forEach(([, a, b], j) => { level[nIn + j] = 1 + Math.max(level[a], level[b]); });
  const edges = [];                                         // [source signal, gate]
  gates.forEach(([op, a, b], j) => { edges.push([a, nIn + j]); if (op !== 0) edges.push([b, nIn + j]); });
  return { names, gates, out, nIn, level, depth: Math.max(...level), edges };
}
const NET = readNet(path.join(ROOT, D.netlist));
assert(NET.gates.length === D.gates && NET.depth === D.depth && NET.nIn === 25 && NET.out.length === 5, "the netlist is the one the data was packed with");
const N = NET.names.length, NIN = NET.nIn;
const SIDES = "nesw", DIR = [[0, -1], [1, 0], [0, 1], [-1, 0]];

function evaluate(ins) {
  const v = new Uint8Array(N);
  v.set(ins);
  NET.gates.forEach(([op, a, b], j) => { v[NIN + j] = op === 0 ? 1 - v[a] : op === 1 ? v[a] & v[b] : op === 2 ? v[a] | v[b] : v[a] ^ v[b]; });
  return v;
}

// ---- the cells -----------------------------------------------------------------------------------------------------
const [WX, WY, WW, WH] = D.window;
const inWindow = (x, y) => x >= WX && x < WX + WW && y >= WY && y < WY + WH;
const cell = (g, x, y) => { assert(inWindow(x, y), `cell ${x}, ${y} is outside the data`); return D.cells[g][y - WY][x - WX]; };
const lanes = new Map();
/** The network's signals for the cell at x, y from the states of generation index g (0: before, 1: now). */
function lane(g, x, y) {
  const key = g + "," + x + "," + y;
  if (lanes.has(key)) return lanes.get(key);
  const st = { c: cell(g, x, y), n: cell(g, x, y - 1), e: cell(g, x + 1, y), s: cell(g, x, y + 1), w: cell(g, x - 1, y) };
  const v = evaluate(NET.names.slice(0, NIN).map((nm) => (st[nm[0]] >> +nm.slice(1)) & 1));
  const next = NET.out.reduce((p, o, k) => p | (v[o] << k), 0);
  assert(next === cell(g + 1, x, y), `the network gives ${next} for ${x}, ${y} after generation ${D.at - 1 + g}, the engine ${cell(g + 1, x, y)}`);
  lanes.set(key, v);
  return v;
}
const rgb = (c) => `rgb(${c[0]},${c[1]},${c[2]})`;
const mix = (c, d, t) => c.map((v, i) => Math.round(v + (d[i] - v) * t));
const VAC = [79, 127, 181];
const colourOf = (state) => (state ? D.palette[state] : VAC);

// ---- one graph ---------------------------------------------------------------------------------------------------------
/** The automaton as the one circuit it is. A cell keeps five bits, and node N + k of a cell is where it keeps bit k:
 * output k of the cell's network is written there, and from there the bit is read by gates of the cell itself and of
 * the four cells beside it, and by nothing else. So what the netlist calls an input is a wire from a kept bit: of
 * the gate's own cell (c), or of the cell a step to the north, east, south or west of it. A wire is { from, to, dx,
 * dy, sig, group }: it starts at node `from` of the cell dx, dy away and carries signal `sig` of the cell of `to`;
 * group is which of c n e s w the bit is read as, -1 for a wire between two gates, -2 for an output into its bit. */
const GROUPS = "cnesw", STEP = [[0, 0], [0, -1], [1, 0], [0, 1], [-1, 0]];
const GRAPH = (() => {
  const wires = [], across = [0, 0, 0, 0, 0];
  for (const [a, g] of NET.edges) {
    if (a >= NIN) { wires.push({ from: a, to: g, dx: 0, dy: 0, sig: a, group: -1 }); continue; }
    const q = GROUPS.indexOf(NET.names[a][0]), k = +NET.names[a].slice(1);
    assert(q >= 0 && k < 5 && Math.abs(STEP[q][0]) + Math.abs(STEP[q][1]) <= 1, "an input is a bit of the cell or of one that shares a wall with it");
    wires.push({ from: N + k, to: g, dx: STEP[q][0], dy: STEP[q][1], sig: a, group: q, bit: k });
    across[q]++;
  }
  NET.out.forEach((o, k) => { assert(o >= NIN, `output ${k} is a gate`); wires.push({ from: o, to: N + k, dx: 0, dy: 0, sig: o, group: -2, bit: k }); });
  return { wires, nodes: N + 5, across };
})();

// ---- layout: force-directed, on the whole lattice at once ---------------------------------------------------------------
/** Every cell has the same network, so the circuit is a crystal, and one cell of it is laid out among copies of
 * itself: a wire from a neighbour's kept bit pulls towards where that bit stands a cell away, and a node is pushed
 * off by the nearest copy of every other node, whichever cell that copy is in. Nothing is placed by hand: no wall,
 * no pin, no middle. Where a cell's gates stand, and that they reach towards four neighbours and no others, comes out of the
 * wires alone. Two nodes push each other apart by their degrees over their distance, as in ForceAtlas2; a wire
 * pulls its ends together by its length. The cell as a whole is held over its own square by moving all its nodes
 * alike, which changes no shape. Of several starts the one with the fewest crossings is kept. */
const FORCE = { iters: 900, speed: 0.1, hot: 0.05, cold: 0.0002, repulsion: 5e-5, hold: 0.05, seeds: 8, least: 0.017, relax: 60, bend: 0.16 };
function rng(seed) { let s = seed >>> 0 || 1; return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; }; }

function simulate(P, seed) {
  const M = GRAPH.nodes, R = rng(seed), x = new Float64Array(M), y = new Float64Array(M), mass = new Float64Array(M), kr = P.repulsion;
  for (let i = NIN; i < M; i++) mass[i] = 1;
  for (const w of GRAPH.wires) { mass[w.from]++; mass[w.to]++; }
  const mid = 0.5;
  for (let i = NIN; i < M; i++) { const a = R() * Math.PI * 2, r = 0.05 + R() * 0.2; x[i] = mid + r * Math.cos(a); y[i] = mid + r * Math.sin(a); }
  const fx = new Float64Array(M), fy = new Float64Array(M);
  for (let it = 0; it < P.iters; it++) {
    fx.fill(0); fy.fill(0);
    for (let i = NIN; i < M; i++) for (let j = i + 1; j < M; j++) {
      let dx = x[i] - x[j], dy = y[i] - y[j];
      dx -= Math.round(dx); dy -= Math.round(dy);                                   // the nearest copy
      const f = (kr * mass[i] * mass[j]) / (dx * dx + dy * dy + 1e-7);
      fx[i] += dx * f; fy[i] += dy * f; fx[j] -= dx * f; fy[j] -= dy * f;
    }
    for (const w of GRAPH.wires) {
      const dx = x[w.from] + w.dx - x[w.to], dy = y[w.from] + w.dy - y[w.to];
      fx[w.to] += dx; fy[w.to] += dy; fx[w.from] -= dx; fy[w.from] -= dy;
    }
    let cx = 0, cy = 0;
    for (let i = NIN; i < M; i++) { cx += x[i]; cy += y[i]; }
    cx = (mid - cx / (M - NIN)) * P.hold; cy = (mid - cy / (M - NIN)) * P.hold;
    const cap = P.hot * Math.pow(P.cold / P.hot, it / (P.iters - 1));
    for (let i = NIN; i < M; i++) {
      let dx = fx[i] * P.speed, dy = fy[i] * P.speed;
      const d = Math.hypot(dx, dy);
      if (d > cap) { dx *= cap / d; dy *= cap / d; }
      x[i] += dx + cx; y[i] += dy + cy;
    }
  }
  // no two nodes on top of each other
  for (let it = 0; it < P.relax; it++) {
    for (let i = NIN; i < M; i++) for (let j = i + 1; j < M; j++) {
      let dx = x[i] - x[j], dy = y[i] - y[j];
      dx -= Math.round(dx); dy -= Math.round(dy);
      const d = Math.hypot(dx, dy) + 1e-9;
      if (d < P.least) { const r = (P.least - d) / 2, rx = (dx / d) * r, ry = (dy / d) * r; x[i] += rx; y[i] += ry; x[j] -= rx; y[j] -= ry; }
    }
  }
  // wires that cross, as straight lines, among those that end in one cell
  let cross = 0;
  const side = (ax, ay, bx, by, px, py) => (bx - ax) * (py - ay) - (by - ay) * (px - ax), W = GRAPH.wires;
  const seg = W.map((w) => [x[w.from] + w.dx, y[w.from] + w.dy, x[w.to], y[w.to]]);
  for (let e = 0; e < W.length; e++) for (let f = e + 1; f < W.length; f++) {
    if (W[e].to === W[f].to || (W[e].from === W[f].from && W[e].dx === W[f].dx && W[e].dy === W[f].dy) || (W[e].to === W[f].from && !W[f].dx && !W[f].dy) || (W[f].to === W[e].from && !W[e].dx && !W[e].dy)) continue;
    const [ax, ay, bx, by] = seg[e], [cx, cy, ex, ey] = seg[f];
    if (side(ax, ay, bx, by, cx, cy) * side(ax, ay, bx, by, ex, ey) < 0 && side(cx, cy, ex, ey, ax, ay) * side(cx, cy, ex, ey, bx, by) < 0) cross++;
  }
  // how many of the cell's nodes stand over another cell's square, and how long its wires to other cells are
  let out = 0, far = 0, nFar = 0;
  for (let i = NIN; i < M; i++) if (x[i] < 0 || x[i] >= 1 || y[i] < 0 || y[i] >= 1) out++;
  W.forEach((w, e) => { if (w.dx || w.dy) { far += Math.hypot(seg[e][0] - seg[e][2], seg[e][1] - seg[e][3]); nFar++; } });
  return { x, y, cross, out, wires: W.length, far: far / nFar, nFar };
}

let PLACED = null;
/** Where the nodes of a cell stand: found once, the same in every cell and at every zoom. */
function placed() {
  if (PLACED) return PLACED;
  let best = null;
  for (let seed = 1; seed <= FORCE.seeds; seed++) { const t = simulate(FORCE, seed); t.seed = seed; if (!best || t.cross < best.cross) best = t; }
  console.log(`one graph: ${GRAPH.nodes - NIN} nodes a cell, ${best.wires} wires, of them ${GRAPH.across.slice(1).join(" + ")} from the bits of the cells to the n, e, s, w (${best.far.toFixed(2)} of a cell long on average); start ${best.seed} of ${FORCE.seeds}, ${best.cross} crossings, ${best.out} nodes over another cell's square`);
  return (PLACED = best);
}

/** The circuit on the page, for one cell: its nodes, and its wires (a little bent, all the same way), each from
 * where it starts, which for a neighbour's kept bit is in that neighbour's cell. */
function layout() {
  const t = placed(), pos = Array.from({ length: GRAPH.nodes }, (_, i) => [t.x[i], t.y[i]]);
  const wires = GRAPH.wires.map((w) => {
    const a = [pos[w.from][0] + w.dx, pos[w.from][1] + w.dy], b = pos[w.to];
    return { ...w, a, b, c: [(a[0] + b[0]) / 2 - (b[1] - a[1]) * FORCE.bend, (a[1] + b[1]) / 2 + (b[0] - a[0]) * FORCE.bend] };
  });
  return { pos, wires };
}

// ---- drawing ---------------------------------------------------------------------------------------------------------
const esc = (t) => String(t).replace(/&/g, "&amp;").replace(/</g, "&lt;");
function text(x, y, t, o = {}) {
  const font = o.mono ? "'Share Tech Mono','Cascadia Mono',Consolas,monospace" : "Rajdhani,'Bahnschrift','Segoe UI',sans-serif";
  return `<text x="${f1(x)}" y="${f1(y)}" font-family="${font}" font-size="${o.size || 14}" font-weight="${o.weight || 500}" fill="${o.fill || C.ink}"${o.anchor ? ` text-anchor="${o.anchor}"` : ""}${o.ls ? ` letter-spacing="${o.ls}"` : ""}${o.opacity ? ` opacity="${o.opacity}"` : ""}>${esc(t)}</text>`;
}
const plate = (x, y, w, h, cut = 12) => `<path d="M${x} ${y}H${x + w - cut}L${x + w} ${y + cut}V${y + h}H${x + cut}L${x} ${y + h - cut}Z" fill="${C.bg2}" fill-opacity="0.86" stroke="${C.line}"/><path d="M${x} ${y + 10}V${y}H${x + 10}" fill="none" stroke="${C.holo2}" stroke-opacity="0.9"/>`;
const caps = (x, y, t, o = {}) => text(x, y, t.toUpperCase(), { size: 12, weight: 600, fill: C.ink3, ls: 2, ...o });
function icon(state, x, y, px) {
  if (!state) return "";
  const src = px % 31 && px % 15 === 0 ? "15" : px > 15 ? "31" : px > 7 ? "15" : "7", n = +src;
  return `<svg x="${f1(x)}" y="${f1(y)}" width="${px}" height="${px}" viewBox="${(state - 1) * n} 0 ${n} ${n}" preserveAspectRatio="none"><image href="${D.icons[src]}" width="${n * D.icon_states}" height="${n}" style="image-rendering:pixelated"/></svg>`;
}
function gateShape(op, x, y, r) {
  if (op === 1) return `<circle cx="${f1(x)}" cy="${f1(y)}" r="${f1(r)}"/>`;
  if (op === 2) return `<rect x="${f1(x - r * 0.86)}" y="${f1(y - r * 0.86)}" width="${f1(r * 1.72)}" height="${f1(r * 1.72)}"/>`;
  if (op === 3) return `<path d="M${f1(x)} ${f1(y - r * 1.2)}L${f1(x + r * 1.2)} ${f1(y)}L${f1(x)} ${f1(y + r * 1.2)}L${f1(x - r * 1.2)} ${f1(y)}Z"/>`;
  return `<circle cx="${f1(x)}" cy="${f1(y)}" r="${f1(r * 0.55)}"/>`;
}

/** One frame: the cells around `centre` at `cellPx` pixels a cell, drawn as the one graph they are. A wire at one
 * takes the colour of the cell it starts in: its own for a wire between two of its gates, the neighbour's for a wire
 * from a bit the neighbour keeps. */
function frame(o) {
  const S = o.cellPx, L = layout();
  const vx0 = o.centre[0] - W / 2 / S, vy0 = o.centre[1] - H / 2 / S;
  // a cell's gates can stand over the squares beside its own: one more ring of cells is drawn than is in view
  const X0 = Math.floor(vx0) - 1, X1 = Math.ceil(vx0 + W / S) + 1, Y0 = Math.floor(vy0) - 1, Y1 = Math.ceil(vy0 + H / S) + 1;
  const px = (x) => (x - vx0) * S, py = (y) => (y - vy0) * S;
  const sw = o.widths, out = [], stats = { cells: 0, read: 0, kept: 0 };
  const u = (v) => f1(v * S), P2 = (p) => u(p[0]) + " " + u(p[1]), wireD = L.wires.map((w) => `M${P2(w.a)}Q${P2(w.c)} ${P2(w.b)}`);
  const bitR = o.gate * 1.7, bitAt = (k) => `<circle cx="${u(L.pos[N + k][0])}" cy="${u(L.pos[N + k][1])}" r="${f1(bitR)}"/>`, five = [0, 1, 2, 3, 4];
  const defs = [`<filter id="glow" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="${f1(o.glow)}"/></filter>`];
  defs.push(`<radialGradient id="edge" cx="50%" cy="50%" r="75%"><stop offset="0.5" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity="0.6"/></radialGradient>`);
  // what every cell has, unlit: drawn once, used in each
  defs.push(`<g id="net">` + (o.dimWires ? `<path d="${wireD.join("")}" fill="none" stroke="${C.dim}" stroke-width="${sw.dim}" stroke-opacity="${o.dimOpacity}"/>` : "")
    + `<g fill="${C.dim}" fill-opacity="${o.dimGates}">` + NET.gates.map(([op], j) => gateShape(op, L.pos[NIN + j][0] * S, L.pos[NIN + j][1] * S, o.gate * 0.8)).join("") + "</g>"
    + `<g fill="${C.bg}" stroke="${C.ink2}" stroke-width="${f1(Math.max(0.7, o.gate * 0.3))}">${five.map(bitAt).join("")}</g></g>`);

  const nets = [], netLit = [], netHot = [], bits = [];
  for (let y = Y0; y < Y1; y++) for (let x = X0; x < X1; x++) {
    const v = lane(1, x, y), was = lane(0, x, y), st = cell(1, x, y), prev = cell(0, x, y), nx = cell(2, x, y);
    const tr = `translate(${f1(px(x))} ${f1(py(y))})`, by = new Map(), gone = [];
    stats.cells++;
    nets.push(`<use href="#net" transform="${tr}"/>`);
    L.wires.forEach((w, i) => {
      const a = v[w.sig], b = was[w.sig];
      let from = st;                                                 // the state of the cell the wire starts in
      if (w.group >= 0) {
        from = cell(1, x + w.dx, y + w.dy);
        assert(a === ((from >> w.bit) & 1), `the wire from bit ${w.bit} of ${x + w.dx}, ${y + w.dy} into ${x}, ${y} has that bit`);
        stats.read++;
      } else if (w.group === -2) {
        assert(a === ((nx >> w.bit) & 1), `the wire into bit ${w.bit} of ${x}, ${y} has the bit the engine keeps next`);
        stats.kept++;
      }
      if (!a) { if (b) gone.push(wireD[i]); return; }
      const key = from * 2 + (w.group >= 0 ? 1 : 0);
      if (!by.has(key)) by.set(key, { from, bit: w.group >= 0, steady: [], fresh: [] });
      (b ? by.get(key).steady : by.get(key).fresh).push(wireD[i]);
    });
    for (const g of by.values()) {
      const col = colourOf(g.from);
      if (g.steady.length) netLit.push(`<path transform="${tr}" d="${g.steady.join("")}" fill="none" stroke="${rgb(col)}" stroke-width="${sw.lit}" stroke-opacity="${g.bit ? 0.9 : g.from ? 0.62 : 0.34}"/>`);
      if (g.fresh.length) netHot.push(`<path transform="${tr}" d="${g.fresh.join("")}" fill="none" stroke="${rgb(mix(col, [255, 255, 255], 0.72))}" stroke-width="${sw.hot}"/>`);
    }
    if (gone.length && o.ghosts) netLit.push(`<path transform="${tr}" d="${gone.join("")}" fill="none" stroke="#fff" stroke-width="${sw.dim}" stroke-opacity="0.22" stroke-dasharray="3 3"/>`);
    const col = colourOf(st), on = rgb(col), bright = rgb(mix(col, [255, 255, 255], 0.72)), g1 = [], g2 = [], b1 = [], b2 = [];
    for (let i = NIN; i < N; i++) if (v[i]) (was[i] ? g1 : g2).push(gateShape(NET.gates[i - NIN][0], L.pos[i][0] * S, L.pos[i][1] * S, o.gate));
    if (g1.length) netLit.push(`<g transform="${tr}" fill="${on}" fill-opacity="${st ? 0.95 : 0.5}">${g1.join("")}</g>`);
    if (g2.length) netHot.push(`<g transform="${tr}" fill="${bright}">${g2.join("")}</g>`);
    // the five bits the cell keeps: what its state is
    for (let k = 0; k < 5; k++) if ((st >> k) & 1) ((prev >> k) & 1 ? b1 : b2).push(bitAt(k));
    if (b1.length) bits.push(`<g transform="${tr}" fill="${on}" stroke="${C.bg}" stroke-width="${f1(Math.max(0.5, o.gate * 0.22))}">${b1.join("")}</g>`);
    if (b2.length) bits.push(`<g transform="${tr}" fill="#fff" stroke="${on}" stroke-width="${f1(Math.max(0.5, o.gate * 0.3))}">${b2.join("")}</g>`);
  }
  out.push(`<rect width="${W}" height="${H}" fill="#01050A"/>`, nets.join(""), netLit.join(""), `<g filter="url(#glow)" opacity="0.85">${netHot.join("")}</g>`, netHot.join(""), bits.join(""), `<rect width="${W}" height="${H}" fill="url(#edge)"/>`);
  if (o.detail) out.push(o.detail({ S, L, px, py, focus: o.focus, bitR }));
  // the cursor's cell: its square
  const [fx, fy] = o.focus, b = Math.max(14, S * 0.06), x0 = px(fx), y0 = py(fy), x1 = px(fx + 1), y1 = py(fy + 1);
  out.push(`<path d="M${f1(x0)} ${f1(y0 + b)}V${f1(y0)}H${f1(x0 + b)}M${f1(x1 - b)} ${f1(y0)}H${f1(x1)}V${f1(y0 + b)}M${f1(x1)} ${f1(y1 - b)}V${f1(y1)}H${f1(x1 - b)}M${f1(x0 + b)} ${f1(y1)}H${f1(x0)}V${f1(y1 - b)}" fill="none" stroke="${C.hot}" stroke-width="2"/>`);
  out.push(hud(o, { S, px, py, X0: X0 + 1, X1: X1 - 1, Y0: Y0 + 1, Y1: Y1 - 1 }));
  const size = write(o, defs, out);
  console.log(`${o.name}: ${stats.cells} cells, each network equal to the engine's next generation; ${stats.read} wires from kept bits equal to those bits, ${stats.kept} into them equal to the next state; ${(size / 1e6).toFixed(1)} MB`);
}

// ---- the loom: the network as the engine runs it, a word at a time -------------------------------------------------------
/** A row of pixels is a signal: one machine word, as wide as the 32 cells it holds a bit for, and it runs through them
 * unbroken; the part of it inside a cell is lit where that cell's bit is one. A column of a cell is a gate, in the
 * order the engine runs them: a tie from the rails it reads down to its own. So a cell is a lane, and what the 32
 * lanes of a word share is drawn once: the rails. */
function loom(o) {
  const S = o.cellPx, HB = 104, GL = 64, yR = (i) => HB + 3.5 + 2 * i, xG = (j) => GL + 0.5 + 2 * j;
  assert(yR(N - 1) < S - 8 && xG(NET.gates.length - 1) < S - 100, "the rails and the gates fit a cell");
  const vx0 = o.centre[0] - W / 2 / S, vy0 = o.centre[1] - H / 2 / S;
  const X0 = Math.floor(vx0), X1 = Math.ceil(vx0 + W / S), Y0 = Math.floor(vy0), Y1 = Math.ceil(vy0 + H / S);
  const px = (x) => Math.round((x - vx0) * S), py = (y) => Math.round((y - vy0) * S);
  const xN = (k) => 22.5 + 5 * k, xS = (k) => S - 36.5 + 6 * k, xO = (k) => S - 100.5 + 12 * k, xC = (k) => 104.5 + 14 * k;
  const out = [], stats = { cells: 0, strands: 0 };
  const railD = (i) => `M0 ${yR(i)}H${S}`;
  const tie = NET.gates.map(([op, a, b], j) => `M${xG(j)} ${yR(Math.min(a, b))}V${yR(NIN + j)}`);
  const dot = (x, y, r = 1.5) => `M${x - r} ${y - r}h${2 * r}v${2 * r}h${-2 * r}z`;
  const defs = [`<filter id="glow" x="-5%" y="-5%" width="110%" height="110%"><feGaussianBlur stdDeviation="2.2"/></filter>`,
    `<g id="cell" shape-rendering="crispEdges"><path d="${Array.from({ length: N }, (_, i) => railD(i)).join("")}" stroke="#12283c" stroke-opacity="0.75"/><path d="${tie.join("")}" stroke="#1a3a58" stroke-opacity="0.5"/>`
    + `<path d="${NET.gates.map((_, j) => dot(xG(j), yR(NIN + j), 1)).join("")}" fill="${C.ink3}" fill-opacity="0.8"/></g>`];
  const rails = [], hot = [], links = [], heads = [], seams = [], grid = [];
  for (let y = Y0; y < Y1; y++) for (let x = X0; x < X1; x++) {
    const v = lane(1, x, y), was = lane(0, x, y), st = cell(1, x, y), nx = cell(2, x, y), col = colourOf(st), on = rgb(col), bright = rgb(mix(col, [255, 255, 255], 0.72));
    const tr = `translate(${px(x)} ${py(y)})`, a = [], b = [], c = [], ta = [], tb = [], da = [], db = [];
    stats.cells++;
    for (let i = 0; i < N; i++) { if (v[i] && was[i]) a.push(railD(i)); else if (v[i]) b.push(railD(i)); else if (was[i]) c.push(railD(i)); }
    NET.gates.forEach(([op, p, q], j) => {
      const g = NIN + j, fresh = v[g] !== was[g];
      if (v[g]) { (fresh ? tb : ta).push(tie[j]); (fresh ? db : da).push(dot(xG(j), yR(g), 2)); }
      for (const s of op === 0 ? [p] : [p, q]) if (v[s]) (v[s] !== was[s] ? db : da).push(dot(xG(j), yR(s)));
    });
    rails.push(`<g transform="${tr}" shape-rendering="crispEdges"><path d="${a.join("")}" stroke="${on}" stroke-opacity="${st ? 0.6 : 0.3}"/>${c.length ? `<path d="${c.join("")}" stroke="#fff" stroke-opacity="0.16" stroke-dasharray="6 6"/>` : ""}`
      + `<path d="${ta.join("")}" stroke="${on}" stroke-opacity="${st ? 0.55 : 0.3}"/><path d="${da.join("")}" fill="${rgb(mix(col, [255, 255, 255], 0.35))}" fill-opacity="${st ? 1 : 0.55}"/></g>`);
    if (b.length || tb.length) hot.push(`<g transform="${tr}" shape-rendering="crispEdges"><path d="${b.join("")}${tb.join("")}" stroke="${bright}" fill="none"/><path d="${db.join("")}" fill="#fff"/></g>`);
    // what joins the cells: every strand ends on the rail of the pin it feeds, and has that pin's value
    const strand = (d, bit, before, colour) => { stats.strands++; links.push(`<path transform="${tr}" d="${d}" fill="none" stroke="${bit ? (before ? colour : "#fff") : C.dim}" stroke-width="${bit ? 1.4 : 1}" stroke-opacity="${bit ? 0.95 : 0.9}"/>`); };
    const ends = (x1, y1, x2, y2, bit) => links.push(`<path transform="${tr}" d="${dot(x1, y1, 2)}${dot(x2, y2, 2)}" fill="${bit ? "#fff" : C.ink3}"/>`);
    for (let q = 0; q < 4; q++) {
      const from = cell(1, x + DIR[q][0], y + DIR[q][1]), before = cell(0, x + DIR[q][0], y + DIR[q][1]), fc = rgb(colourOf(from));
      for (let k = 0; k < 5; k++) {
        const bit = (from >> k) & 1, pin = NET.names.indexOf(SIDES[q] + k), was1 = (before >> k) & 1;
        assert(v[pin] === bit, `the strand into pin ${SIDES[q]}${k} of ${x}, ${y} has the pin's value`);
        // from the rail of bit k of the cell on that side (rail k of its square) to this cell's rail of the pin
        const [x1, y1, x2, y2] = q === 0 ? [xN(k), yR(k) - S, xN(k), yR(pin)] : q === 2 ? [xS(k), yR(k) + S, xS(k), yR(pin)] : q === 1 ? [S + 9 + 3 * k, yR(k), S - 9 - 3 * k, yR(pin)] : [-9 - 3 * k, yR(k), 9 + 3 * k, yR(pin)];
        strand(`M${x1} ${y1}L${x2} ${y2}`, bit, was1, fc); ends(x1, y1, x2, y2, bit);
      }
    }
    for (let k = 0; k < 5; k++) {
      const bit = (st >> k) & 1, nb = (nx >> k) & 1, o1 = NET.out[k];
      assert(v[k] === bit && NET.names[k] === "c" + k && v[o1] === nb, "the core's rails are the state, the outputs the next state");
      strand(`M${xC(k)} 84V${yR(k)}`, bit, 1, on); ends(xC(k), 84, xC(k), yR(k), bit);
      strand(`M${xO(k)} ${yR(o1)}V84`, nb, v[o1] === was[o1], rgb(colourOf(nx))); ends(xO(k), yR(o1), xO(k), 84, nb);
      heads.push(`<rect transform="${tr}" x="${xC(k) - 5}" y="74" width="10" height="10" fill="${bit ? on : C.bg3}" stroke="${C.ink3}" stroke-width="0.7"/>`,
        `<rect transform="${tr}" x="${xO(k) - 5}" y="74" width="10" height="10" fill="${nb ? (bit ? rgb(colourOf(nx)) : "#fff") : C.bg3}" stroke="${bit && !nb ? "#fff" : C.ink3}" stroke-width="0.7"/>`);
    }
    heads.push(`<g transform="${tr}"><rect x="15" y="17" width="64" height="64" fill="#000" stroke="${C.line}"/>${icon(st, 16, 18, 62)}`
      + text(100, 38, `${x}, ${y}`, { mono: true, size: 17, fill: C.ink2 }) + text(100, 62, `state ${st}`, { mono: true, size: 14, fill: C.ink3 }) + text(xC(4) + 14, 83, "now", { size: 13, fill: C.ink3, ls: 1 })
      + text(xO(0) - 14, 83, "next", { size: 13, fill: C.ink3, ls: 1, anchor: "end" }) + text(xO(4) + 5, 62, `${nx}`, { mono: true, size: 14, fill: nx === st ? C.ink3 : C.ink, anchor: "end" })
      + "cnesw".split("").map((s, q) => text(GL - 8, yR(5 * q + 2) + 4, s, { mono: true, size: 10, fill: C.ink3, anchor: "end" })).join("") + "</g>");
  }
  for (let x = X0; x <= X1; x++) {
    if (x % D.word === 0) seams.push(`<rect x="${px(x) - 5}" y="0" width="10" height="${H}" fill="${C.bg}"/><line x1="${px(x) + 0.5}" y1="0" x2="${px(x) + 0.5}" y2="${H}" stroke="${C.holo}" stroke-width="1.6"/>`);
    else grid.push(`<line x1="${px(x) + 0.5}" y1="0" x2="${px(x) + 0.5}" y2="${H}" stroke="${C.line}" stroke-opacity="0.9" stroke-dasharray="2 4"/>`);
  }
  for (let y = Y0; y <= Y1; y++) grid.push(`<rect x="0" y="${py(y) - 1}" width="${W}" height="3" fill="${C.bg}"/><line x1="0" y1="${py(y) + 0.5}" x2="${W}" y2="${py(y) + 0.5}" stroke="${C.holo}" stroke-opacity="0.55"/>`);
  out.push(`<rect width="${W}" height="${H}" fill="url(#ground)"/>`);
  for (let y = Y0; y < Y1; y++) for (let x = X0; x < X1; x++) out.push(`<use href="#cell" transform="translate(${px(x)} ${py(y)})"/>`);
  out.push(rails.join(""), `<g filter="url(#glow)" opacity="0.8">${hot.join("")}</g>`, hot.join(""), seams.join(""), grid.join(""), links.join(""), heads.join(""));
  const [fx, fy] = o.focus, b = 40, x0 = px(fx), y0 = py(fy), x1 = px(fx + 1), y1 = py(fy + 1);
  out.push(`<path d="M${x0} ${y0 + b}V${y0}H${x0 + b}M${x1 - b} ${y0}H${x1}V${y0 + b}M${x1} ${y1 - b}V${y1}H${x1 - b}M${x0 + b} ${y1}H${x0}V${y1 - b}" fill="none" stroke="${C.hot}" stroke-width="2"/>`);
  out.push(hud(o, { S, px, py, X0, X1, Y0, Y1 }));
  write(o, defs, out);
  console.log(`${o.name}: ${stats.cells} cells, each network equal to the engine's next generation; ${stats.strands} strands equal to their pins`);
}

function write(o, defs, out) {
  const fonts = ["Light:300", "Regular:400", "Medium:500", "SemiBold:600", "Bold:700"].map((f) => { const [n, w] = f.split(":"); return `@font-face{font-family:"Rajdhani";font-weight:${w};src:url("${pathToFileURL(path.join(ROOT, "ui", "fonts", "rajdhani", `Rajdhani-${n}.ttf`))}")}`; }).join("")
    + `@font-face{font-family:"Share Tech Mono";src:url("${pathToFileURL(path.join(ROOT, "ui", "fonts", "share-tech-mono", "ShareTechMono-Regular.ttf"))}")}`;
  const html = `<!doctype html><meta charset="utf-8"><title>${esc(o.title)}</title><style>${fonts}html,body{margin:0;background:${C.bg};overflow:hidden}svg{display:block}</style>`
    + `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}"><defs><radialGradient id="ground" cx="50%" cy="50%" r="75%"><stop offset="0" stop-color="#041A2A"/><stop offset="1" stop-color="#000"/></radialGradient>${defs.join("")}</defs>${out.join("")}</svg>`;
  fs.writeFileSync(path.join(OUT, o.name + ".html"), html);
  return html.length;
}

// ---- what is written over the cells -------------------------------------------------------------------------------------
function hud(o, v) {
  const out = [], [fx, fy] = o.focus, st = cell(1, fx, fy), nx = cell(2, fx, fy), sig = lane(1, fx, fy), was = lane(0, fx, fy);
  let high = 0, changed = 0; for (let i = 0; i < N; i++) { high += sig[i]; changed += sig[i] !== was[i]; }
  // rulers: a tick a cell, the word's seam named
  const step = v.S >= 300 ? 1 : v.S >= 120 ? 2 : 4;
  out.push(`<rect width="${W}" height="18" fill="${C.bg}" fill-opacity="0.85"/><rect width="18" height="${H}" fill="${C.bg}" fill-opacity="0.85"/>`);
  for (let x = v.X0; x <= v.X1; x++) { out.push(`<line x1="${f1(v.px(x))}" y1="0" x2="${f1(v.px(x))}" y2="${x % step ? 6 : 12}" stroke="${C.ink3}"/>`); if (x % step === 0) out.push(text(v.px(x) + 5, 13, x, { mono: true, size: 11, fill: x % D.word ? C.ink3 : C.holo2 })); }
  for (let y = v.Y0; y <= v.Y1; y++) { out.push(`<line x1="0" y1="${f1(v.py(y))}" x2="${y % step ? 6 : 12}" y2="${f1(v.py(y))}" stroke="${C.ink3}"/>`); if (y % step === 0) out.push(`<g transform="translate(13 ${f1(v.py(y) + 5)}) rotate(90)">${text(0, 0, y, { mono: true, size: 11, fill: C.ink3 })}</g>`); }
  for (let x = v.X0; x <= v.X1; x++) if (x % D.word === 0 && v.px(x) > 40 && v.px(x) < W - 200) out.push(text(v.px(x) + 8, 36, `word ${x} to ${x + D.word - 1}`, { size: 14, weight: 600, fill: C.holo2, ls: 1 }), v.px(x) > 150 ? text(v.px(x) - 8, 36, `word ${x - D.word} to ${x - 1}`, { size: 14, weight: 600, fill: C.holo2, ls: 1, anchor: "end", opacity: 0.7 }) : "");
  // generation
  let x = 40, y = 52;
  out.push(plate(x, y, 372, 132), caps(x + 18, y + 26, "generation"), text(x + 16, y + 82, D.at.toLocaleString("en-US"), { mono: true, size: 54, fill: C.ink }),
    text(x + 18, y + 112, `${D.pattern}  ·  ${D.rule}, 32 states`, { size: 17, fill: C.ink2 }));
  // the cell under the cursor
  x = W - 40 - 430; y = 52;
  const w0 = Math.floor(fx / D.word) * D.word;
  out.push(plate(x, y, 430, 206), caps(x + 18, y + 26, "under the cursor"), text(x + 16, y + 70, `${fx}, ${fy}`, { mono: true, size: 36 }),
    `<rect x="${x + 232}" y="${y + 36}" width="48" height="48" fill="#000"/>`, icon(st, x + 233, y + 37, 46), text(x + 292, y + 70, "→", { size: 30, fill: C.ink2 }),
    `<rect x="${x + 330}" y="${y + 36}" width="48" height="48" fill="#000" stroke="${nx ? "none" : C.line}"/>`, icon(nx, x + 331, y + 37, 46),
    text(x + 256, y + 104, `state ${st}`, { mono: true, size: 14, fill: C.ink2, anchor: "middle" }), text(x + 354, y + 104, `next ${nx}`, { mono: true, size: 14, fill: C.ink2, anchor: "middle" }),
    text(x + 18, y + 134, `lane ${fx - w0} of the ${D.word} in word ${w0} to ${w0 + D.word - 1}, row ${fy}`, { size: 17, fill: C.ink2 }),
    text(x + 18, y + 160, `${high} of ${N} signals at one  ·  ${changed} changed since ${(D.at - 1).toLocaleString("en-US")}`, { size: 17, fill: C.ink2 }),
    text(x + 18, y + 186, `${NET.gates.length} gates, ${NET.depth} deep: the network of ${D.rule}`, { size: 17, fill: C.ink3 }));
  // the zoom, on a scale of doublings
  x = 40; y = H - 40 - 118;
  const stops = o.stops || [["pattern", -4], ["cells", 1.5], ["icons", 4.95], ["lanes", 7.2], ["gates", 9.6]], lo = -5, hi = 11, tw = 560, tx = x + 24, at = (l) => tx + ((l - lo) / (hi - lo)) * tw;
  out.push(plate(x, y, 610, 118), caps(x + 18, y + 26, "zoom"), text(x + 592, y + 27, `one cell = ${o.cellPx.toLocaleString("en-US")} pixels`, { mono: true, size: 15, anchor: "end", fill: C.ink }),
    `<line x1="${tx}" y1="${y + 66}" x2="${tx + tw}" y2="${y + 66}" stroke="${C.line}" stroke-width="2"/>`);
  for (let l = lo; l <= hi; l++) out.push(`<line x1="${f1(at(l))}" y1="${y + 62}" x2="${f1(at(l))}" y2="${y + 70}" stroke="${C.ink3}" stroke-opacity="0.7"/>`);
  const now = Math.log2(o.cellPx);
  stops.forEach(([name, l], i) => { const next = i + 1 < stops.length ? stops[i + 1][1] : 99, here = now >= l && now < next; out.push(`<circle cx="${f1(at(l))}" cy="${y + 66}" r="4" fill="${here ? C.hot : C.bg2}" stroke="${here ? C.hot : C.ink3}"/>`, text(at(l), y + 96, name, { size: 16, weight: here ? 700 : 500, fill: here ? C.ink : C.ink3, anchor: "middle", ls: 1 })); });
  out.push(`<path d="M${f1(at(now))} ${y + 58}l-6 -11h12z" fill="${C.hot}"/>`, `<line x1="${f1(at(now))}" y1="${y + 58}" x2="${f1(at(now))}" y2="${y + 74}" stroke="${C.hot}" stroke-width="2"/>`);
  // how to read it
  const lines = o.legend; x = W - 40 - 640; y = H - 40 - (64 + lines.length * 23);
  out.push(plate(x, y, 640, 64 + lines.length * 23), caps(x + 18, y + 26, o.kicker, { fill: C.hot }), text(x + 18, y + 52, o.title, { size: 22, weight: 600 }));
  lines.forEach((t, i) => out.push(text(x + 18, y + 80 + i * 23, t, { size: 16.5, fill: C.ink2 })));
  return out.join("");
}

// ---- the frames -------------------------------------------------------------------------------------------------------
const FOCUS = [71, 393];
const STOPS = [["pattern", -4], ["cells", 1.5], ["icons", 4.95], ["web", 7.2], ["gates", 9.6]];
const READ = ["A ring is a bit a cell keeps, five a cell. From it a wire runs to every gate",
  "that reads it: gates of its own cell and of the four beside it, no others.",
  "A wire at one takes the colour of the cell it starts in; white: it changed",
  "this generation; dashed: it was at one a generation ago."];
const FRAMES = [
  { name: "zoom-1-threshold", cellPx: 186, centre: [70.4, 393.5], widths: { dim: 0.5, lit: 0.7, hot: 1.0 }, gate: 0.9, glow: 1.4,
    dimWires: false, dimGates: 0.55, dimOpacity: 0, ghosts: false, kicker: "concept · one graph · 1 of 3", title: "Past the icons, one web",
    legend: ["Where the icons were: the rule's network, the same 342 gates in every cell,", "laid out as one graph by springs and repulsion.", "No tile, wall or road is drawn: a cell's gates reach to four neighbours."] },
  { name: "zoom-2-lattice", cellPx: 420, centre: [71.5, 393.5], widths: { dim: 0.6, lit: 1.0, hot: 1.5 }, gate: 2.1, glow: 2.6,
    dimWires: true, dimGates: 0.9, dimOpacity: 0.55, ghosts: true, kicker: "concept · one graph · 2 of 3", title: "One circuit: the same network in every cell",
    legend: [...READ, "Nothing is placed by hand: where gates stand comes out of the wires."] },
  { name: "zoom-3-cell", cellPx: 1000, centre: [71.5, 393.5], widths: { dim: 0.8, lit: 1.4, hot: 2.0 }, gate: 4.2, glow: 3.6,
    dimWires: true, dimGates: 1, dimOpacity: 0.7, ghosts: true, kicker: "concept · one graph · 3 of 3", title: "One cell of the web: 342 gates and the five bits it keeps",
    legend: [...READ, "● and  ·  ■ or  ·  ◆ xor  ·  small dot: not  ·  o0 to o4: the gates whose", "values the cell keeps next, each wired into its ring."], detail: named },
].map((f) => ({ stops: STOPS, ...f }));

/** Names where there is room for them: the bits the cursor's cell keeps and their weights, the gates that give its
 * next state, and whose bits the wires from each side bring. */
function named({ S, L, px, py, focus, bitR }) {
  const out = [], [fx, fy] = focus, at = (p, dx = 0, dy = 0) => [px(fx + dx) + p[0] * S, py(fy + dy) + p[1] * S];
  const halo = (s) => `<g stroke="${C.bg}" stroke-width="4" stroke-linejoin="round" paint-order="stroke">${s}</g>`;
  const mean = (dx, dy) => { const m = [0, 0]; for (let k = 0; k < 5; k++) { const p = at(L.pos[N + k], dx, dy); m[0] += p[0] / 5; m[1] += p[1] / 5; } return m; };
  const st = cell(1, fx, fy), own = mean(0, 0);
  // the weight of each bit, on the side of its ring away from the other four
  for (let k = 0; k < 5; k++) {
    const p = at(L.pos[N + k]), d = Math.hypot(p[0] - own[0], p[1] - own[1]) || 1, r = bitR + 11;
    out.push(halo(text(p[0] + ((p[0] - own[0]) / d) * r, p[1] + ((p[1] - own[1]) / d) * r + 4.5, 1 << k, { mono: true, size: 13, weight: 700, fill: (st >> k) & 1 ? C.ink : C.ink3, anchor: "middle" })));
  }
  let top = Infinity; for (let k = 0; k < 5; k++) top = Math.min(top, at(L.pos[N + k])[1]);
  out.push(halo(text(own[0], top - bitR - 34, `the five bits ${fx}, ${fy} keeps: state ${st}`, { size: 16, weight: 600, fill: C.ink, anchor: "middle" })));
  for (let k = 0; k < 5; k++) {
    const g = at(L.pos[NET.out[k]]);
    out.push(`<circle cx="${f1(g[0])}" cy="${f1(g[1])}" r="10" fill="none" stroke="${C.accent}" stroke-width="1.3"/>`, halo(text(g[0] + 14, g[1] - 9, "o" + k, { mono: true, size: 12, fill: C.accent })));
  }
  // the four neighbours: at their rings where those are in view, else at the edge the wires come in by
  const arrow = ["", "↑", "→", "↓", "←"];
  for (let q = 1; q < 5; q++) {
    const [dx, dy] = STEP[q], nx = fx + dx, ny = fy + dy, m = mean(dx, dy), ns = cell(1, nx, ny);
    const seen = m[0] > 60 && m[0] < W - 60 && m[1] > 70 && m[1] < H - 50;
    if (seen) out.push(halo(text(m[0], m[1] - bitR - 52, `the bits of ${nx}, ${ny}: state ${ns}`, { size: 16, weight: 600, fill: C.holo2, anchor: "middle" })));
    else out.push(halo(text(Math.max(470, Math.min(W - 470, m[0])), dy < 0 ? 46 : dy > 0 ? H - 22 : Math.max(300, Math.min(H - 240, m[1])), `${arrow[q]} to the bits of ${nx}, ${ny}: state ${ns}`, { size: 16, weight: 600, fill: C.holo2, anchor: "middle" })));
  }
  return out.join("");
}

const LOOM = { name: "alt-loom", cellPx: 860, centre: [64, 391.6], focus: [63, 391], kicker: "concept C · loom", title: "The word is what the engine steps: 32 lanes on one loom",
  legend: ["A row of pixels is one signal: a machine word, a bit for each of 32 cells.", "It runs unbroken through its word; each cell lights its own piece of it.",
    "A column is a gate, in the engine's order: tied from the rails it reads to its own.", "Neighbours' bits are taken from their rails: slanted across a wall, straight down a gutter."] };

// Run as a program, this draws the frames. Imported, it draws nothing: the measurements beside this file
// (concept_reach.mjs, concept_coupling.mjs, concept_morph.mjs) and the animated preview (concept_anim.mjs) take the network,
// the cells and the layout from here, so that what they measure and what moves is what the frames show.
export { D, ROOT, C, VAC, FOCUS, NET, N, NIN, GRAPH, FORCE, evaluate, cell, placed };
if (path.resolve(process.argv[1] || "").toLowerCase() === fileURLToPath(import.meta.url).toLowerCase()) {
  for (const f of FRAMES) if (!ONLY.length || ONLY.includes(f.name)) frame({ focus: FOCUS, ...f });
  if (!ONLY.length || ONLY.includes(LOOM.name)) loom(LOOM);
}
