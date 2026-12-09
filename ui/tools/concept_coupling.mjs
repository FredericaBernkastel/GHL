// With no link drawn between cells: what of a cell shows in its neighbours' networks, and how much do neighbouring
// networks owe each other in a real pattern? Numbers only, nothing drawn.
//
//     node ui/tools/concept_coupling.mjs OUT       OUT as for concept_zoom.mjs: where data.json is
//
// Behind the concept frames of concept_zoom.mjs.
//
//   1  the netlist as one circuit: how many gates read each of the five bits a cell keeps, and from which side
//   2  the gates that depend on one cell alone, in that cell and in each of the four beside it, and how many of the 32
//      states those gates tell apart
//   3  in the pattern of data.json: how many gates of a network a neighbour that is not vacuum changes, and across how
//      many walls it changes that cell's next state
import { D, NET, N, NIN } from "./concept_zoom.mjs";

const names = NET.names, gates = NET.gates, nIn = NIN, out = NET.out, idx = Object.fromEntries(names.map((n, i) => [n, i]));
const NG = gates.length, GROUP = "cnesw";
const inputOf = (g, k) => idx[GROUP[g] + k];
function run(v) {
  for (let j = 0; j < NG; j++) { const [op, a, b] = gates[j]; v[nIn + j] = op === 0 ? ~v[a] : op === 1 ? v[a] & v[b] : op === 2 ? v[a] | v[b] : v[a] ^ v[b]; }
  return v;
}

// ---- the netlist as one circuit: who reads the five bits a cell remembers ------------------------------------------------
const fan = [0, 0, 0, 0, 0].map(() => [0, 0, 0, 0, 0]);          // [group][bit]: gates that read it directly
const readers = [new Set(), new Set(), new Set(), new Set(), new Set()];
gates.forEach(([op, a, b], j) => { for (const s of op === 0 ? [a] : a === b ? [a] : [a, b]) if (s < nIn) { const g = GROUP.indexOf(names[s][0]); fan[g][+names[s].slice(1)]++; readers[g].add(j); } });
console.log("\nwires out of a remembered bit, by who reads it (bit 0..4):");
GROUP.split("").forEach((c, g) => console.log(`  as ${c}: ${fan[g].join(" ")}   = ${fan[g].reduce((a, b) => a + b)} wires into ${readers[g].size} gates`));
console.log("  so a bit of a cell is read by", [0, 1, 2, 3, 4].map((k) => fan.reduce((a, f) => a + f[k], 0)).join(" "), "gates: its own cell's and its four neighbours'");
const outIsRead = out.map((o) => gates.some(([, a, b]) => a === o || b === o));
console.log("  an output gate is also read inside its own network:", outIsRead.join(" "));

// ---- what depends on one cell alone -------------------------------------------------------------------------------------
const sup = new Uint8Array(N);
for (let i = 0; i < nIn; i++) sup[i] = 1 << GROUP.indexOf(names[i][0]);
gates.forEach(([, a, b], j) => { sup[nIn + j] = sup[a] | sup[b]; });
const alone = [0, 1, 2, 3, 4].map((g) => { const a = []; for (let j = 0; j < NG; j++) if (sup[nIn + j] === 1 << g) a.push(nIn + j); return a; });
const through = [0, 1, 2, 3, 4].map((g) => { let n = 0; for (let j = 0; j < NG; j++) if ((sup[nIn + j] >> g) & 1) n++; return n; });
console.log(`\ngates that depend on one cell alone: own ${alone[0].length}; on the neighbour to the n ${alone[1].length}, e ${alone[2].length}, s ${alone[3].length}, w ${alone[4].length}`);
console.log(`gates that can depend on a cell at all: own ${through[0]}; n ${through[1]}, e ${through[2]}, s ${through[3]}, w ${through[4]} of ${NG}`);
// a cell in state s, seen in the gates that depend on it alone: its own, and those of each neighbour that read it.
// The neighbour to the north reads it as its s input, and so on.
const seenFrom = [0, 3, 4, 1, 2];                                 // face 0 own; face n: north neighbour's s-alone gates; e: east's w; s: south's n; w: west's e
const pattern = (g, s) => { const v = new Int32Array(N); for (let k = 0; k < 5; k++) v[inputOf(g, k)] = (s >> k) & 1 ? -1 : 0; run(v); return alone[g].map((i) => v[i] & 1); };
const faces = [];                                                 // [state][face] -> bits
for (let s = 0; s < 32; s++) faces.push(seenFrom.map((g) => pattern(g, s)));
const distinct = (pick) => new Set(faces.map((f) => pick.map((q) => f[q].join("")).join("|"))).size;
console.log(`states told apart by those gates: own ${distinct([0])}; face n ${distinct([1])}, e ${distinct([2])}, s ${distinct([3])}, w ${distinct([4])}; the four faces ${distinct([1, 2, 3, 4])}; all ${distinct([0, 1, 2, 3, 4])} of 32`);
console.log("\nstate: gates unlike the vacuum's in  own | face n e s w   (of " + seenFrom.map((g) => alone[g].length).join(" ") + ")");
const rows = [];
for (let s = 0; s < 32; s++) rows.push(`${String(s).padStart(2)}: ${faces[s].map((f, q) => String(f.reduce((a, b, i) => a + (b !== faces[0][q][i]), 0)).padStart(2)).join(" ")}`);
for (let r = 0; r < 8; r++) console.log("  " + [0, 1, 2, 3].map((c) => rows[r + c * 8]).join("     "));

// ---- a real pattern: what each network owes its neighbours ------------------------------------------------------------------
const [WX, WY, WW, WH] = D.window, cell = (g, x, y) => D.cells[g][y - WY][x - WX];
const DX = [0, 0, 1, 0, -1], DY = [0, -1, 0, 1, 0];
let cells = 0, live = 0, walls = 0, bonded = 0, wallsVac = 0;
const owed = [], owedOwn = [], lit = [], inBonds = [0, 0, 0, 0, 0], tuples = new Set(), tuplesLive = new Set(), away = [];
const ground = (() => { const v = new Int32Array(N); return run(v); })();
const v = new Int32Array(N);
for (let y = WY + 1; y < WY + WH - 1; y++) for (let x = WX + 1; x < WX + WW - 1; x++) {
  const st = [0, 1, 2, 3, 4].map((g) => cell(1, x + DX[g], y + DY[g]));
  // context 0: as it is; context 1 + g: with cell g of the five made vacuum
  for (let g = 0; g < 5; g++) for (let k = 0; k < 5; k++) { const b = (st[g] >> k) & 1; v[inputOf(g, k)] = b ? 0x3f & ~(1 << (1 + g)) : 0; }
  run(v);
  let next = 0; out.forEach((o, k) => { next |= (v[o] & 1) << k; });
  if (next !== cell(2, x, y)) throw new Error(`network and engine differ at ${x}, ${y}`);
  cells++;
  tuples.add(st.join(","));
  if (st.some((s) => s)) { live++; tuplesLive.add(st.join(",")); } else continue;
  let n1 = 0, nAway = 0; for (let i = nIn; i < N; i++) { n1 += v[i] & 1; nAway += (v[i] ^ ground[i]) & 1; }
  lit.push(n1); away.push(nAway);
  let nb = 0;
  for (let g = 0; g < 5; g++) {
    if (!st[g]) { if (g) wallsVac++; continue; }
    let changed = 0, outChanged = 0;
    for (let i = nIn; i < N; i++) changed += ((v[i] >> (1 + g)) ^ v[i]) & 1;
    for (const o of out) outChanged |= ((v[o] >> (1 + g)) ^ v[o]) & 1;
    if (g === 0) owedOwn.push(changed);
    else { walls++; owed.push(changed); if (outChanged) { bonded++; nb++; } }
  }
  inBonds[nb]++;
}
const med = (a) => { const b = [...a].sort((p, q) => p - q); return b.length ? b[b.length >> 1] : 0; }, mean = (a) => (a.length ? a.reduce((p, q) => p + q, 0) / a.length : 0);
console.log(`\n${D.pattern} at ${D.at}: ${cells} cells looked at, ${live} with a cell at work in their five; ${tuples.size} different fives (${tuplesLive.size} not all vacuum)`);
console.log(`gates at one in such a cell: median ${med(lit)}; gates unlike the vacuum's: median ${med(away)}, mean ${mean(away).toFixed(1)}`);
console.log(`a neighbour that is not vacuum (${walls} walls): changes ${med(owed)} gates of the network next door (median; mean ${mean(owed).toFixed(1)}, most ${Math.max(...owed)}); changes its next state across ${bonded} walls (${((100 * bonded) / walls).toFixed(1)} %)`);
console.log(`the cell itself, when not vacuum: changes ${med(owedOwn)} of its own gates (median; mean ${mean(owedOwn).toFixed(1)})`);
console.log(`cells by how many neighbours decide their next state: ${inBonds.map((n, k) => `${k}: ${n}`).join("  ")}`);
