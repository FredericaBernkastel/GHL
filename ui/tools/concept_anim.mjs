// The one graph, running: packs the animated preview of the concept. Run by `python ui/tools/concept_zoom.py anim`,
// which says where the cells come from.
//
//     node ui/tools/concept_anim.mjs OUT          OUT as for concept_zoom.mjs: where data.json and anim.json are
//
// Writes OUT/anim.html: one file, opened as it is. The network, the cells and the layout all cells share are taken
// from concept_zoom.mjs; the page's own code is ui/tools/concept_anim.js, which also holds the model of how a shape
// follows its signals. That model is run here first, and the page is not written unless
//
//   - every cell's network gives the state the engine gave the cell a generation later, at every generation packed
//   - with no pull by value, every node comes to stand exactly where it stands at rest
//   - with a pull, the forces at every node, summed wire by wire, cancel: the shape drawn is the model's and no other
//   - with no scatter, the model gives the figures concept_morph.mjs measured
//   - every wire runs from a signal to a node that reads it, and its reader takes its value at a later step than its
//     source, whether the gates take theirs as soon as they can or spread evenly: the fronts drawn on the wires all
//     travel forward, and no gate is moved out of the steps it can take its value in
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { D, ROOT, C, VAC, FOCUS, NET, N, NIN, GRAPH, FORCE, placed } from "./concept_zoom.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url)), OUT = process.argv[2];
const A = JSON.parse(fs.readFileSync(path.join(OUT, "anim.json"), "utf8"));
const assert = (ok, msg) => { if (!ok) throw new Error(msg); };
const base = placed(), M = GRAPH.nodes;

const DATA = {
  white: A.white || null,      // nits of paper white on the display of the machine the page is made on, while in HDR
  at: A.at, pattern: D.pattern, rule: D.rule, gens: A.gens, loop: A.period > 0, win: A.window, patch: A.patch, focus: FOCUS, cells: A.cells,
  palette: D.palette, vacuum: VAC, colours: { bg: C.bg, bg2: C.bg2, line: C.line, dim: C.dim, ink2: C.ink2, holo2: C.holo2 },
  n: N, nIn: NIN, ins: NET.names.slice(0, NIN).flatMap((nm) => ["cnesw".indexOf(nm[0]), +nm.slice(1)]), gates: NET.gates.flat(), out: NET.out,
  wires: GRAPH.wires.flatMap((w) => [w.from, w.to, w.dx, w.dy, w.sig, w.group, w.bit ?? 0]), bx: [...base.x], by: [...base.y], bend: FORCE.bend,
};

// ---- the model, run before it is shown ------------------------------------------------------------------------------------
const src = fs.readFileSync(path.join(HERE, "concept_anim.js"), "utf8");
const ANIM = new Function(src + "\nreturn ANIM;")(), Mo = ANIM.model(DATA);
const [px, py, pw, ph] = DATA.patch, G = DATA.gens, T0 = 3, K = ANIM.KAPPA;      // T0: a wire at one pulls 4 times as hard, the pull concept_morph.mjs measured
assert(Mo.wrong === 0, `the network and the engine differ in ${Mo.wrong} of ${Mo.checked} cells`);
console.log(`anim: ${pw} x ${ph} cells drawn, ${G} generations from ${A.at}${A.period ? ", repeating" : ""}; ${Mo.checked} networks equal to the engine's next generation`);

// when a node takes its value: a gate between a step after the last signal it reads and a step before the first gate
// that reads it, a kept bit at the generation's end
{
  const STEPS = Mo.depth + 1, gate = (i) => NET.gates[i - NIN];
  for (const w of GRAPH.wires) {
    const g = w.to < N ? gate(w.to) : null;
    assert(g ? g[1] === w.sig || (g[0] !== 0 && g[2] === w.sig) : NET.out[w.to - N] === w.sig, `the wire from ${w.from} to ${w.to} carries a signal its reader reads`);
    assert(w.from >= N ? w.sig < NIN : w.from === w.sig, "a wire starts at the node whose signal it carries");
  }
  console.log(`  the network is ${Mo.depth} gates deep: a generation is ${STEPS} steps`);
  const count = (when) => { const c = new Array(STEPS).fill(0); for (let i = NIN; i < N; i++) c[when[i]]++; return c.slice(1); };
  // no schedule has fewer in its fullest step than the gates that must be done by a step, or cannot start before one, shared out
  let floor = 0;
  for (let k = 1; k <= Mo.depth; k++) { let by = 0, from = 0; for (let i = NIN; i < N; i++) { if (Mo.late[i] <= k) by++; if (Mo.soon[i] >= k) from++; } floor = Math.max(floor, Math.ceil(by / k), Math.ceil(from / (Mo.depth - k + 1))); }
  for (const [name, when] of [["as soon as they can", Mo.soon], ["evenly", Mo.even]]) {
    for (let i = NIN; i < N; i++) assert(when[i] >= Mo.soon[i] && when[i] <= Mo.late[i], `${name}: gate ${i} takes its value in a step it can`);
    const spans = GRAPH.wires.map((w) => (w.to < N ? when[w.to] : STEPS) - when[w.from]);
    assert(Math.min(...spans) >= 1, `${name}: a reader takes its value after its source`);
    const by = new Array(STEPS).fill(0), c = count(when);
    let all = 0;
    for (let g = 0; g < G; g++) {
      const a = Mo.val[(g + G - 1) % G], b = Mo.val[g];
      for (let y = py; y < py + ph; y++) for (let x = px; x < px + pw; x++) { const o = Mo.ext(x, y) * M; for (let i = 0; i < N; i++) if (a[o + i] !== b[o + i]) { by[when[i]]++; all++; } }
    }
    let half = 0, sum = 0; while (sum * 2 < all) sum += by[half++];
    console.log(`  gates ${name}: ${Math.min(...c)} to ${Math.max(...c)} take their value in a step; ${spans.filter((s) => s === 1).length} of ${spans.length} wires are crossed in one step, the longest in ${Math.max(...spans)}`);
    console.log(`    in a generation ${Math.round(all / G)} signals change in the cells drawn, half of them in the first ${half} steps`);
  }
  console.log(`  no way of spreading them has fewer than ${floor} gates in its fullest step`);
}

const span = (d) => { d = [...d].sort((p, q) => p - q); return `median ${(d[d.length >> 1] * 1000).toFixed(1)}, 9 in 10 under ${(d[Math.floor(d.length * 0.9)] * 1000).toFixed(1)}, most ${(d[d.length - 1] * 1000).toFixed(1)}`; };
const apart = (P, Q, cells) => { const d = []; for (const [x, y] of cells) { const o = Mo.ext(x, y) * M; for (let i = NIN; i < M; i++) d.push(Math.hypot(P.x[o + i] - Q.x[o + i], P.y[o + i] - Q.y[o + i])); } return d; };
const patch = []; for (let y = py; y < py + ph; y++) for (let x = px; x < px + pw; x++) patch.push([x, y]);

/** The force left at every node of the patch, summed wire by wire: nothing of the solver's own bookkeeping is used. */
function left(g, T, B, P) {
  const fx = new Float64Array(Mo.EC * M), fy = new Float64Array(Mo.EC * M), V = Mo.val[g];
  for (let y = Mo.ey; y < Mo.ey + Mo.eh; y++) for (let x = Mo.ex; x < Mo.ex + Mo.ew; x++) for (const w of GRAPH.wires) {
    const sx = x + w.dx, sy = y + w.dy;
    if (sx < Mo.ex || sx >= Mo.ex + Mo.ew || sy < Mo.ey || sy >= Mo.ey + Mo.eh) continue;
    const to = Mo.ext(x, y) * M + w.to, from = Mo.ext(sx, sy) * M + w.from, k = 1 + T * V[Mo.ext(x, y) * M + w.sig];
    const ax = k * (P.x[from] + w.dx - P.x[to]) - (B.x[from] + w.dx - B.x[to]), ay = k * (P.y[from] + w.dy - P.y[to]) - (B.y[from] + w.dy - B.y[to]);
    fx[to] += ax; fy[to] += ay; fx[from] -= ax; fy[from] -= ay;
  }
  let most = 0;
  for (const [x, y] of patch) { const o = Mo.ext(x, y) * M; for (let i = NIN; i < M; i++) most = Math.max(most, Math.abs(fx[o + i] + K * Mo.deg[i] * (B.x[o + i] - P.x[o + i])), Math.abs(fy[o + i] + K * Mo.deg[i] * (B.y[o + i] - P.y[o + i]))); }
  return most;
}

const rest = ANIM.SPREADS.map(([s]) => Mo.spread(s));
rest.forEach((B, s) => {
  const P = Mo.settle(0, 0, K, B);
  assert(Math.max(...apart(P, B, patch)) < 1e-12, "with no pull by value the nodes stand where they stand at rest");
  const Q = Mo.settle(0, T0, K, B, null, null, 1e-10), f = left(0, T0, B, Q);
  assert(f < 1e-7, `the forces at a node cancel (${f} left)`);
  if (s) console.log(`  scatter "${ANIM.SPREADS[s][1]}": a node stands ${span(apart(B, rest[0], patch))} thousandths of a cell from its place in the shared layout`);
});
// the figures of concept_morph.mjs: 9 x 9 cells round the cursor's solved together, no scatter, the cursor's cell measured
{
  const [fx, fy] = FOCUS, nine = [fx - 4, fy - 4, 9, 9], at = (g) => Mo.settle(g, T0, K, rest[0], nine, null, 1e-7), a = at(0), b = at(1);
  const now = span(apart(a, rest[0], [FOCUS])), move = span(apart(a, b, [FOCUS]));
  console.log(`  no scatter, ${1 + T0} times the pull, as concept_morph.mjs measures it: ${fx}, ${fy} against the shared layout ${now}; from ${A.at} to ${A.at + 1} ${move}`);
  assert(now === "median 61.0, 9 in 10 under 127.6, most 290.9" && move === "median 7.0, 9 in 10 under 53.2, most 250.9", "the model is the one concept_morph.mjs measured");
}
// what will be seen: how far the nodes travel in a generation, with the page's own choices
{
  const t0 = Date.now(), T1 = ANIM.PULLS[ANIM.FIRST.pull][0], B = rest[ANIM.FIRST.spread], poses = [];
  let last = null, sweeps = 0;
  for (let g = 0; g < G; g++) { last = Mo.settle(g, T1, K, B, null, last, ANIM.NEAR); sweeps += last.sweeps; poses.push(last); }
  const ms = Date.now() - t0, travel = [], off = Math.max(...apart(poses[0], Mo.settle(0, T1, K, B, null, null, 1e-11), patch));
  assert(off < 2e-4, "the page stops its sweeps near enough to the answer");
  for (let g = 0; g < G; g++) travel.push(...apart(poses[g], poses[(g + 1) % G], patch));
  console.log(`  as shown at first (${1 + T1} times the pull, scatter "${ANIM.SPREADS[ANIM.FIRST.spread][1]}"): a node travels ${span(travel)} thousandths of a cell a generation`);
  console.log(`  ${sweeps} sweeps, ${ms} ms for ${G} generations of ${patch.length} cells; the page's shapes are within ${(off * 1000).toFixed(3)} thousandths of the answer`);
}

// ---- the page ---------------------------------------------------------------------------------------------------------------
const font = (name, file, weight) => `@font-face{font-family:"${name}";font-weight:${weight};src:url(data:font/ttf;base64,${fs.readFileSync(path.join(ROOT, "ui", "fonts", file)).toString("base64")})}`;
const css = font("Rajdhani", "rajdhani/Rajdhani-Medium.ttf", 500) + font("Rajdhani", "rajdhani/Rajdhani-SemiBold.ttf", 600) + font("Share Tech Mono", "share-tech-mono/ShareTechMono-Regular.ttf", 400) + `
:root{font-size:clamp(11px,.84vw,16px)}
html,body{margin:0;height:100%;background:${C.bg};overflow:hidden;color:${C.ink};font-family:Rajdhani,Bahnschrift,"Segoe UI",sans-serif;font-weight:500;-webkit-user-select:none;user-select:none}
#web{position:fixed;inset:0;width:100%;height:100%;display:block;cursor:grab;touch-action:none}
#web.grab{cursor:grabbing}
#lit{position:fixed;inset:0;width:100%;height:100%;display:block;pointer-events:none}
#edge{position:fixed;inset:0;pointer-events:none;background:radial-gradient(ellipse 75% 75% at 50% 50%,rgba(0,0,0,0) 50%,rgba(0,0,0,.6) 100%)}
.plate{position:fixed;isolation:isolate;padding:1rem 1.15rem 1.05rem}
.plate svg{position:absolute;inset:0;width:100%;height:100%;z-index:-1;overflow:visible}
.bare .plate,.bare #busy{display:none}
.caps{font-size:.75rem;font-weight:600;letter-spacing:.125rem;text-transform:uppercase;color:${C.ink3}}
.mono{font-family:"Share Tech Mono","Cascadia Mono",Consolas,monospace}
#p-gen{left:2.5rem;top:2.5rem;min-width:21rem}
#gen{font-size:3.4rem;line-height:1.12;margin-top:.15rem}
#bar{height:2px;background:${C.line};margin:.3rem 0 .3rem}
#bar i{display:block;height:100%;width:0;background:${C.holo2}}
#tick{font-size:.94rem;color:${C.ink};margin-bottom:.45rem}
.sub{font-size:1.06rem;color:${C.ink2}}
.sub.far{color:${C.ink3}}
#p-ctl{left:2.5rem;bottom:2.5rem}
#p-ctl .row{display:flex;align-items:baseline;gap:.9rem;margin-top:.5rem;font-size:1.06rem;color:${C.ink2}}
#p-ctl .row .caps{width:5.2rem}
#p-ctl .head{display:flex;align-items:baseline;justify-content:space-between;gap:2rem}
#zoom{font-size:.94rem;color:${C.ink}}
button{font:inherit;color:${C.ink2};background:none;border:0;border-bottom:2px solid transparent;padding:0 .15rem;margin:0;cursor:pointer;min-width:1.6rem;text-align:center}
button:hover{color:${C.ink}}
button.on{color:${C.ink};font-weight:600;border-bottom-color:${C.hot}}
#play{min-width:4.2rem;color:${C.bg};background:${C.holo2};border:0;font-weight:600;letter-spacing:.06rem;padding:.1rem .6rem;text-transform:uppercase;font-size:.9rem}
#play:hover{color:${C.bg};background:${C.ink}}
.hint{margin-top:.75rem;font-size:.94rem;color:${C.ink3}}
#p-read{right:2.5rem;bottom:2.5rem;width:39rem}
#p-read .caps{color:${C.hot}}
#p-read h1{font-size:1.375rem;font-weight:600;margin:.3rem 0 .45rem}
#p-read p{margin:.2rem 0 0;font-size:1.03rem;line-height:1.36;color:${C.ink2}}
@media (max-width:1000px){#p-read{display:none}}
#busy{position:fixed;left:50%;top:2.5rem;transform:translateX(-50%);font-size:1.06rem;color:${C.ink};background:rgba(8,20,25,.86);border:1px solid ${C.line};padding:.3rem .9rem}
#fault{position:fixed;left:50%;top:50%;transform:translate(-50%,-50%);font-size:1.3rem;color:#fff;background:#7a1f1f;padding:.8rem 1.2rem}
`;
const say = A.period ? `these cells repeat every ${A.period} generations` : `${G} generations, then from the first again`;
const html = `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>One graph, running</title><style>${css}</style>
<canvas id="web"></canvas><canvas id="lit"></canvas><div id="edge"></div>
<div class="plate" id="p-gen"><svg></svg><div class="caps">generation</div><div id="gen" class="mono">${A.at.toLocaleString("en-US")}</div><div id="bar"><i></i></div><div id="tick" class="mono"></div><div class="sub">${D.pattern}  ·  ${D.rule}, 32 states</div><div class="sub far">${say}</div></div>
<div class="plate" id="p-ctl"><svg></svg><div class="head"><span class="caps">running</span><span id="zoom" class="mono"></span></div>
<div class="row"><button id="play">pause</button><span id="speed"></span><span>steps a second</span></div>
<div class="row"><span class="caps">pull</span><span id="pull"></span><span>of a wire at one</span></div>
<div class="row"><span class="caps">scatter</span><span id="spread"></span><span>of each cell's layout</span></div>
<div class="row"><span class="caps">gates</span><span id="when"></span><span>take their values</span></div>
<div class="hint">wheel: zoom  ·  drag: move  ·  double click: back  ·  space: play, pause  ·  , .: a step  ·  ← →: a generation  ·  h: hide these</div></div>
<div class="plate" id="p-read"><svg></svg><div class="caps">concept · one graph · running</div><h1>One circuit, a gate at a time</h1>
<p>A ring is a bit a cell keeps, five a cell. From it a wire runs to every gate that reads it: gates of its own cell and of the four beside it, no others.</p>
<p id="stepsay"></p>
<p>A wire at one takes the colour of the cell it starts in. A change runs along its wire as a white spark; the gate it reaches flashes and takes its value. What changed glows white, and is out a generation later.</p>
<p id="lightsay"></p>
<p id="pullsay"></p><p id="spreadsay">Every node is displaced by noise that does not repeat, so no two cells are drawn alike.</p><p id="check"></p></div>
<div id="busy" hidden></div><div id="fault" hidden></div>
<script>const DATA=${JSON.stringify(DATA)};</script>
<script id="code">${src}</script>
<script>ANIM.start(DATA);</script></html>
`;
fs.writeFileSync(path.join(OUT, "anim.html"), html);
console.log(`anim.html: ${(html.length / 1e6).toFixed(1)} MB`);
