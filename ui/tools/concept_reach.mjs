// What of a cell's state can be read off the rule's network itself? Numbers only, nothing drawn.
//
//     node ui/tools/concept_reach.mjs OUT          OUT as for concept_zoom.mjs: where data.json is
//
// Behind the concept frames of concept_zoom.mjs: whether a state's direction and kind are in the network, so that a
// picture of the network can show them without being told the state's number.
//
//   1  which cells' bits reach each gate, by the wires alone
//   2  the vacuum's network, and how far each state's is from it with every neighbour at zero
//   3  for each state: how often a neighbour's next state depends on the cell being in it rather than in state 0
//      ("sends"), and how often the cell's own next state depends on a neighbour ("listens"), over contexts drawn
//      evenly at random, 96,000 a figure
import { NET, N, NIN } from "./concept_zoom.mjs";

const names = NET.names, gates = NET.gates, nIn = NIN, out = NET.out, idx = Object.fromEntries(names.map((n, i) => [n, i]));
const side = (i) => "cnesw".indexOf(names[i][0]);
const inputOf = (q, k) => idx["cnesw"[q] + k];

/** 32 contexts at once: v[i] is a word, a bit for each context. */
function run(v) {
  for (let j = 0; j < gates.length; j++) { const [op, a, b] = gates[j]; v[nIn + j] = op === 0 ? ~v[a] : op === 1 ? v[a] & v[b] : op === 2 ? v[a] | v[b] : v[a] ^ v[b]; }
  return v;
}
const pop = (x) => { x >>>= 0; x -= (x >>> 1) & 0x55555555; x = (x & 0x33333333) + ((x >>> 2) & 0x33333333); return (((x + (x >>> 4)) & 0x0f0f0f0f) * 0x01010101) >>> 24; };
let seed = 0x9e3779b9;
const rnd = () => { seed ^= seed << 13; seed ^= seed >>> 17; seed ^= seed << 5; return seed | 0; };

// 1. what each gate can depend on, by the wires that reach it
const sup = new Uint8Array(N);                    // which of c n e s w
for (let i = 0; i < nIn; i++) sup[i] = 1 << side(i);
gates.forEach(([, a, b], j) => { sup[nIn + j] = sup[a] | sup[b]; });
const kinds = {};
for (let j = 0; j < gates.length; j++) { const m = sup[nIn + j], key = [..."cnesw"].filter((_, q) => (m >> q) & 1).join(""); kinds[key] = (kinds[key] || 0) + 1; }
console.log("\ngates by what reaches them:", Object.entries(kinds).sort((a, b) => b[1] - a[1]).map(([k, n]) => `${k}:${n}`).join("  "));
const core = []; for (let j = 0; j < gates.length; j++) if (sup[nIn + j] === 1) core.push(nIn + j);
console.log(`gates reached by the cell's own bits only: ${core.length} of ${gates.length}`);

// 2. the ground state, and what each state adds to it with every neighbour at zero
const one = (c, nb = [0, 0, 0, 0]) => { const v = new Int32Array(N); for (let k = 0; k < 5; k++) { v[inputOf(0, k)] = (c >> k) & 1 ? -1 : 0; for (let q = 0; q < 4; q++) v[inputOf(q + 1, k)] = (nb[q] >> k) & 1 ? -1 : 0; } return run(v); };
const ground = one(0);
let g1 = 0; for (let i = nIn; i < N; i++) g1 += ground[i] & 1;
console.log(`vacuum among vacuum: ${g1} of ${gates.length} gates at one`);
const seen = new Map(), lines = [];
for (let c = 0; c < 32; c++) {
  const v = one(c); let lit = 0, away = 0, coreKey = "";
  for (let i = nIn; i < N; i++) { lit += v[i] & 1; away += (v[i] ^ ground[i]) & 1; }
  for (const i of core) coreKey += v[i] & 1;
  seen.set(coreKey, (seen.get(coreKey) || []).concat(c));
  lines.push(`${c}:${lit}/${away}`);
}
console.log("state: gates at one / gates unlike the vacuum's, neighbours at zero\n  " + lines.join("  "));
console.log(`patterns of the own-bits-only gates over the 32 states: ${seen.size} distinct`);

// 3. does a state point? How often a neighbour's next state depends on this cell being in state s and not 0,
//    over contexts drawn evenly; and how often the cell's own next state depends on what a neighbour is
const R = 3000, SIDE = ["N", "E", "S", "W"];
function sway(fixQ, fixState, varyQ, varyState) {
  // fixQ/fixState: an input group held at a state (or -1); varyQ: the group compared, at varyState (or random if -1) against 0
  let diff = 0;
  const v = new Int32Array(N), w = new Int32Array(N);
  for (let r = 0; r < R; r++) {
    for (let i = 0; i < nIn; i++) v[i] = rnd();
    if (fixQ >= 0) for (let k = 0; k < 5; k++) v[inputOf(fixQ, k)] = (fixState >> k) & 1 ? -1 : 0;
    if (varyState >= 0) for (let k = 0; k < 5; k++) v[inputOf(varyQ, k)] = (varyState >> k) & 1 ? -1 : 0;
    for (let i = 0; i < nIn; i++) w[i] = v[i];
    for (let k = 0; k < 5; k++) w[inputOf(varyQ, k)] = 0;
    run(v); run(w);
    let d = 0; for (const o of out) d |= v[o] ^ w[o];
    diff += pop(d);
  }
  return diff / (32 * R);
}
console.log("\nstate  sends to N E S W (share of contexts in which that neighbour's next state depends on it)   listens to N E S W");
for (let s = 0; s < 32; s++) {
  // this cell is the neighbour's input on the side facing back: to send north is to be the south input of the cell above
  const send = [0, 1, 2, 3].map((q) => (s ? sway(-1, 0, 1 + ((q + 2) % 4), s) : 0));
  const hear = [0, 1, 2, 3].map((q) => sway(0, s, 1 + q, -1));
  const f = (a) => a.map((x) => (x * 100).toFixed(0).padStart(3)).join(" ");
  const top = Math.max(...send), where = top > 0.02 ? send.map((x, q) => (x > top * 0.6 ? SIDE[q] : "")).join("") : "-";
  console.log(`${String(s).padStart(3)}    ${f(send)}   points ${where.padEnd(5)}   ${f(hear)}`);
}
