// Can the shape of the graph follow its signals? Two models, numbers only, nothing drawn.
//
//     node ui/tools/concept_morph.mjs OUT          OUT as for concept_zoom.mjs: where data.json is
//
// Behind the concept frames of concept_zoom.mjs. The graph itself never changes: it is the same wires in every cell
// and at every generation, and only their values change. So its shape can move from one generation to the next only
// if where a node stands is made to depend on the values. Here that is done by tension: a wire at one pulls 1 + T
// times as hard as a wire at zero. Two ways of finding where the nodes then stand:
//
//   relaxed again   the cell's nodes are let go from the layout all cells share and the layout's own forces are run
//                   on, among neighbours held where they are. It does not settle: with no pull by value at all the
//                   nodes already leave by a third of a cell, and 300 steps against 600 differ by half a cell, more
//                   than any signal moves them. The shared layout is cooled, not an equilibrium. Kept as the record
//                   of that, so that it is not tried again.
//   tethered        every node is tethered to its place in the shared layout (stiffness KAPPA for each wire at the
//                   node); a wire keeps its elasticity, and one at one pulls 1 + T times as hard. With every wire
//                   at zero pull the shared layout is the exact answer; otherwise the answer is one linear system
//                   over all the cells of a patch, solved by Gauss-Seidel. It has one solution, so a pose is a
//                   function of the signals and of nothing else.
//
// Distances are in thousandths of a cell: pixels at 1,000 pixels a cell.
import { D, NET, N, NIN, GRAPH, FORCE, evaluate, cell, placed } from "./concept_zoom.mjs";

/** The network's signals for the cell at x, y from the states of generation index g (0, 1 or 2). */
function signals(g, x, y) {
  const st = { c: cell(g, x, y), n: cell(g, x, y - 1), e: cell(g, x + 1, y), s: cell(g, x, y + 1), w: cell(g, x - 1, y) };
  return evaluate(NET.names.slice(0, NIN).map((nm) => (st[nm[0]] >> +nm.slice(1)) & 1));
}
const base = placed(), M = GRAPH.nodes, deg = new Float64Array(M);
for (const w of GRAPH.wires) { deg[w.from]++; deg[w.to]++; }
const dist = (ax, ay, bx, by) => { const d = []; for (let i = NIN; i < M; i++) d.push(Math.hypot(ax[i] - bx[i], ay[i] - by[i])); return d; };
const say = (d) => { d = [...d].sort((p, q) => p - q); return `median ${(d[d.length >> 1] * 1000).toFixed(1)}, 9 in 10 under ${(d[Math.floor(d.length * 0.9)] * 1000).toFixed(1)}, most ${(d[d.length - 1] * 1000).toFixed(1)}`; };
const [fx, fy] = [71, 393];
console.log("\ndistances in thousandths of a cell (= pixels at 1,000 px a cell; x 0.42 at 420 px, x 0.19 at 186 px)");

// ---- relaxed again ---------------------------------------------------------------------------------------------------
{
  const mass = Float64Array.from(deg, (d, i) => (i >= NIN ? d + 1 : 0));
  // the wires that leave this cell's kept bits for a neighbour's gates: the same wires, seen from the other end
  const leaving = GRAPH.wires.filter((w) => w.dx || w.dy);
  /** The pose of the cell at x, y of generation index g: its nodes relaxed from the shared layout, a wire at one
   * pulling 1 + T times as hard. Every other cell's nodes stay where the shared layout has them. */
  const pose = (g, x, y, T, iters) => {
    const px = Float64Array.from(base.x), py = Float64Array.from(base.y), v = signals(g, x, y), kr = FORCE.repulsion;
    const near = { n: signals(g, x, y - 1), e: signals(g, x + 1, y), s: signals(g, x, y + 1), w: signals(g, x - 1, y) };
    const Fx = new Float64Array(M), Fy = new Float64Array(M);
    for (let it = 0; it < iters; it++) {
      Fx.fill(0); Fy.fill(0);
      for (let i = NIN; i < M; i++) for (let j = NIN; j < M; j++) {
        if (i === j) continue;
        // the nearest copy of j: this cell's own (it moves) or another cell's (it stays)
        let dx = px[i] - px[j], dy = py[i] - py[j];
        const rx = Math.round(base.x[i] - base.x[j]), ry = Math.round(base.y[i] - base.y[j]);
        if (rx || ry) { dx = px[i] - (base.x[j] + rx); dy = py[i] - (base.y[j] + ry); }
        const f = (kr * mass[i] * mass[j]) / (dx * dx + dy * dy + 1e-7);
        Fx[i] += dx * f; Fy[i] += dy * f;
      }
      for (const w of GRAPH.wires) {
        const k = 1 + T * v[w.sig];
        if (w.dx || w.dy) { Fx[w.to] += (base.x[w.from] + w.dx - px[w.to]) * k; Fy[w.to] += (base.y[w.from] + w.dy - py[w.to]) * k; continue; }
        const dx = (px[w.from] - px[w.to]) * k, dy = (py[w.from] - py[w.to]) * k;
        Fx[w.to] += dx; Fy[w.to] += dy; Fx[w.from] -= dx; Fy[w.from] -= dy;
      }
      // this cell's kept bits are also read next door: by the gate of the cell on the other side of the step
      for (const w of leaving) {
        const side = w.dx === 1 ? "w" : w.dx === -1 ? "e" : w.dy === 1 ? "n" : "s";    // the reader is the cell at -dx, -dy
        const k = 1 + T * near[side][w.sig];
        Fx[w.from] += (base.x[w.to] - w.dx - px[w.from]) * k; Fy[w.from] += (base.y[w.to] - w.dy - py[w.from]) * k;
      }
      const cap = 0.01 * Math.pow(0.02, it / (iters - 1));
      for (let i = NIN; i < M; i++) {
        let dx = Fx[i] * FORCE.speed, dy = Fy[i] * FORCE.speed;
        const d = Math.hypot(dx, dy);
        if (d > cap) { dx *= cap / d; dy *= cap / d; }
        px[i] += dx; py[i] += dy;
      }
    }
    return { x: px, y: py };
  };
  const moved = (a, b) => dist(a.x, a.y, b.x, b.y);
  console.log(`\nRELAXED AGAIN, ${fx}, ${fy} alone among held neighbours`);
  const rest = pose(1, fx, fy, 0, 300);
  console.log(`no pull by value: nodes leave the shared layout by ${say(moved(rest, base))}   <- what the method itself moves`);
  for (const T of [1, 3]) {
    const t0 = Date.now(), a = pose(0, fx, fy, T, 300), b = pose(1, fx, fy, T, 300), ms = (Date.now() - t0) / 2, b2 = pose(1, fx, fy, T, 600);
    console.log(`a wire at one pulls ${1 + T} times as hard   (${ms.toFixed(0)} ms a pose, one thread, every pair of nodes)`);
    console.log(`  state ${cell(1, fx, fy)}, against the pose with no pull: ${say(moved(b, rest))}`);
    console.log(`  from generation ${D.at - 1} (state ${cell(0, fx, fy)}) to ${D.at} (state ${cell(1, fx, fy)}): ${say(moved(a, b))}`);
    console.log(`  settled? 300 against 600 steps: ${say(moved(b, b2))}`);
  }
}

// ---- tethered ----------------------------------------------------------------------------------------------------------
{
  // for each node: the wires it ends (it is `to`) and the wires it starts (it is `from`)
  const ends = Array.from({ length: M }, () => []), starts = Array.from({ length: M }, () => []);
  GRAPH.wires.forEach((w) => { ends[w.to].push(w); starts[w.from].push(w); });
  /** The poses of the cells within R of fx, fy at generation index g; the cells a step further out stay in the
   * shared layout. Returns positions by cell, relative to each cell's own square, and how many sweeps it took. */
  const solve = (g, R, T, KAPPA) => {
    const side = 2 * R + 3, at = (x, y) => (y - fy + R + 1) * side + (x - fx + R + 1);
    const X = [], Y = [], V = [];
    for (let y = fy - R - 1; y <= fy + R + 1; y++) for (let x = fx - R - 1; x <= fx + R + 1; x++) { X.push(Float64Array.from(base.x)); Y.push(Float64Array.from(base.y)); V.push(signals(g, x, y)); }
    let sweeps = 0;
    for (; sweeps < 500; sweeps++) {
      let worst = 0;
      for (let y = fy - R; y <= fy + R; y++) for (let x = fx - R; x <= fx + R; x++) {
        const c = at(x, y), px = X[c], py = Y[c], v = V[c];
        for (let i = NIN; i < M; i++) {
          let sx = KAPPA * deg[i] * base.x[i], sy = KAPPA * deg[i] * base.y[i], sk = KAPPA * deg[i];
          for (const w of ends[i]) {                                  // the other end is node w.from of the cell dx, dy away
            const o = at(x + w.dx, y + w.dy), k = 1 + T * v[w.sig];
            sx += k * (X[o][w.from] + w.dx) - (base.x[w.from] + w.dx - base.x[i]); sy += k * (Y[o][w.from] + w.dy) - (base.y[w.from] + w.dy - base.y[i]); sk += k;
          }
          for (const w of starts[i]) {                                // the other end is node w.to of the cell -dx, -dy away, whose signal it is
            const o = at(x - w.dx, y - w.dy), k = 1 + T * V[o][w.sig];
            sx += k * (X[o][w.to] - w.dx) - (base.x[w.to] - w.dx - base.x[i]); sy += k * (Y[o][w.to] - w.dy) - (base.y[w.to] - w.dy - base.y[i]); sk += k;
          }
          const nx = sx / sk, ny = sy / sk;
          worst = Math.max(worst, Math.abs(nx - px[i]), Math.abs(ny - py[i]));
          px[i] = nx; py[i] = ny;
        }
      }
      if (worst < 1e-7) break;
    }
    return { X, Y, at, sweeps };
  };
  const R = 4, cells = (2 * R + 1) ** 2;
  console.log(`\nTETHERED, ${2 * R + 1} x ${2 * R + 1} cells round ${fx}, ${fy} solved together`);
  {
    const z = solve(1, R, 0, 1), c = z.at(fx, fy);
    console.log(`no pull by value: nodes leave the shared layout by at most ${(Math.max(...dist(z.X[c], z.Y[c], base.x, base.y)) * 1000).toFixed(4)} (the shared layout is the answer)`);
  }
  for (const [T, KAPPA] of [[1, 1], [3, 1], [3, 0.3], [8, 0.3]]) {
    const t0 = Date.now(), p = [0, 1, 2].map((g) => solve(g, R, T, KAPPA)), ms = (Date.now() - t0) / 3, c = p[1].at(fx, fy);
    console.log(`a wire at one pulls ${1 + T} times as hard; tether ${KAPPA} of a wire's stiffness for each wire at the node   (${p[1].sweeps} sweeps, ${ms.toFixed(0)} ms for ${cells} cells, one thread)`);
    console.log(`  ${fx}, ${fy} state ${cell(1, fx, fy)}, against the shared layout: ${say(dist(p[1].X[c], p[1].Y[c], base.x, base.y))}`);
    for (const g of [0, 1]) console.log(`  ${fx}, ${fy} from generation ${D.at - 1 + g} (state ${cell(g, fx, fy)}) to ${D.at + g} (state ${cell(g + 1, fx, fy)}): ${say(dist(p[g].X[c], p[g].Y[c], p[g + 1].X[c], p[g + 1].Y[c]))}`);
    // all the cells of the patch: how far a cell's nodes move in a generation, by whether anything it reads changed
    const same = [], other = [], vac = [];
    for (let y = fy - R; y <= fy + R; y++) for (let x = fx - R; x <= fx + R; x++) {
      const o = p[0].at(x, y), d = dist(p[0].X[o], p[0].Y[o], p[1].X[o], p[1].Y[o]), five = (g) => [cell(g, x, y), cell(g, x, y - 1), cell(g, x + 1, y), cell(g, x, y + 1), cell(g, x - 1, y)].join();
      (five(0) === five(1) ? same : other).push(...d);
      if (five(1) === "0,0,0,0,0") vac.push(...dist(p[1].X[o], p[1].Y[o], base.x, base.y));
    }
    console.log(`  cells whose five states changed, ${D.at - 1} to ${D.at} (${other.length / (M - NIN)} cells): ${say(other)}`);
    console.log(`  cells whose five states did not (${same.length / (M - NIN)} cells), moved only by their neighbours' moving: ${same.length ? say(same) : "none"}`);
    if (vac.length) console.log(`  vacuum among vacuum (${vac.length / (M - NIN)} cells), against the shared layout: ${say(vac)}`);
    // is a cell's pose its own five states' doing? the same cell solved alone (neighbours held) against solved in the patch
    const alone = solve(1, 0, T, KAPPA), a = alone.at(fx, fy);
    console.log(`  ${fx}, ${fy} solved alone, its neighbours held in the shared layout, against solved with them: ${say(dist(alone.X[a], alone.Y[a], p[1].X[c], p[1].Y[c]))}`);
  }
}
