// The one graph, running: the page's own code, and the model of how a shape follows its signals.
// ui/tools/concept_anim.mjs packs the data, runs `model` in node for its checks, and writes this file into anim.html.
//
// The model, part by part:
//
//   signals   every cell's network evaluated from the cell's own state and its four neighbours', a generation at a
//             time, and its five outputs compared with the state the engine gave the cell a generation later
//   spread    where a cell's nodes stand at rest: the layout all cells share (concept_zoom.mjs), each node displaced a
//             little by smooth noise over the plane. The noise does not repeat from cell to cell, so no two cells are
//             drawn alike; nodes that stand close together are displaced alike, so a cell keeps its build
//   settle    the tethered model of concept_morph.mjs. Every node is tethered to its place at rest (stiffness KAPPA
//             for each wire at the node); a wire keeps its elasticity, and one at one pulls 1 + T times as hard. With
//             no pull by value the place at rest is the exact answer; otherwise the answer is one linear system
//             over all the cells drawn, solved by Gauss-Seidel
//
//   when      the step of a generation at which a node takes its value. A kept bit has its own from the generation's
//             first moment. A gate can take its own no sooner than a step after the last signal it reads, and no
//             later than a step before the first gate that reads it, the kept bits reading the outputs at the
//             generation's end: so a generation is as many steps as the network is deep, and one more. Between the
//             two the gates are spread, so that as nearly as can be as many take their value in one step as in any
//             other (`even`); `soon` is every gate at its soonest. A wire's front leaves when its source takes its
//             value and arrives as its reader takes its own
//
// The drawing: WebGL 2, a wire an instance of one strip. Where the nodes stand, what the signals are and what colour a
// cell has are textures, a few generations of each bound at a time, so that a generation costs no upload. Within a
// generation a point of a wire shows the new value once the front has passed it, and what changed glows white: a
// spark at the front, an ember that takes a generation to go out. Where a node stands is the model's answer at a
// generation's two ends; between them it eases from one to the other as the front passes it.
//
// Light: on a display in HDR a flash is white at NITS. The picture stays what WebGL draws, which a browser shows no
// brighter than paper white; over it lies a second canvas, of half floats and with extended tone mapping (WebGPU, as
// ui/mock/vis lights its canvases), and the flashes are drawn into it again, the same shapes at the same places. What
// it holds is extended sRGB: paper white is 1, and a level `times` paper white is that many times in linear light.
// A page cannot read how bright the display's paper white is: it is what Windows had when the page was made
// (concept_zoom.py reads it), 200 nits, the kit's, where that was not to be read, or what `white` says in the address. Off a display in HDR, or with `sdr` in the address, there is no second canvas and nothing else changes.
// `probe` in the address reads back what that canvas was given and where, and what it cost (data-light-probe and
// data-light-cost of the page's root); `hdr` lights it on a display the browser does not call one, for a check without one.
"use strict";
var ANIM = (function () {
  const bytes = (s) => (typeof atob === "function" ? Uint8Array.from(atob(s), (c) => c.charCodeAt(0)) : new Uint8Array(Buffer.from(s, "base64")));

  // ---- the noise a cell's place is displaced by ---------------------------------------------------------------------------
  const hash = (ix, iy, k) => { let h = Math.imul(ix | 0, 0x27d4eb2d) ^ Math.imul(iy | 0, 0x165667b1) ^ Math.imul(k | 0, 0x9e3779b1); h ^= h >>> 15; h = Math.imul(h, 0x85ebca6b); h ^= h >>> 13; h = Math.imul(h, 0xc2b2ae35); h ^= h >>> 16; return (h >>> 0) / 4294967296; };
  /** Value noise, one number in -1..1, smooth in x and y. */
  function noise(x, y, k) {
    const ix = Math.floor(x), iy = Math.floor(y), fx = x - ix, fy = y - iy;
    const ux = fx * fx * fx * (fx * (fx * 6 - 15) + 10), uy = fy * fy * fy * (fy * (fy * 6 - 15) + 10);
    const a = hash(ix, iy, k), b = hash(ix + 1, iy, k), c = hash(ix, iy + 1, k), d = hash(ix + 1, iy + 1, k);
    return (a + (b - a) * ux + (c + (d - c) * ux - a - (b - a) * ux) * uy) * 2 - 1;
  }
  // [how far, in cells; over what length, in cells]: clumps of gates first, then gates among their neighbours, then each alone
  const SPREAD = { waves: [[0.05, 0.31], [0.022, 0.12]], each: 0.007 };

  // ---- the model ------------------------------------------------------------------------------------------------------
  function model(D) {
    const N = D.n, NIN = D.nIn, M = N + 5, G = D.gens, NG = N - NIN;
    const [wx, wy, ww, wh] = D.win, [px, py, pw, ph] = D.patch;
    // the cells whose signals are known: the patch and a ring round it, whose nodes stay at rest
    const ex = px - 1, ey = py - 1, ew = pw + 2, eh = ph + 2, EC = ew * eh;
    const cells = bytes(D.cells);
    const state = (g, x, y) => cells[(g * wh + (y - wy)) * ww + (x - wx)];
    const ext = (x, y) => (y - ey) * ew + (x - ex);

    // signals: a cell's N signals, then the five bits it keeps
    const val = [];
    let checked = 0, wrong = 0;
    for (let g = 0; g < G; g++) {
      const V = new Uint8Array(EC * M);
      for (let y = ey; y < ey + eh; y++) for (let x = ex; x < ex + ew; x++) {
        const o = ext(x, y) * M, st = [state(g, x, y), state(g, x, y - 1), state(g, x + 1, y), state(g, x, y + 1), state(g, x - 1, y)];
        for (let i = 0; i < NIN; i++) V[o + i] = (st[D.ins[2 * i]] >> D.ins[2 * i + 1]) & 1;
        for (let j = 0; j < NG; j++) { const op = D.gates[3 * j], a = V[o + D.gates[3 * j + 1]], b = V[o + D.gates[3 * j + 2]]; V[o + NIN + j] = op === 0 ? 1 - a : op === 1 ? a & b : op === 2 ? a | b : a ^ b; }
        let next = 0;
        for (let k = 0; k < 5; k++) { V[o + N + k] = (st[0] >> k) & 1; next |= V[o + D.out[k]] << k; }
        checked++;
        if (next !== state(g + 1, x, y)) wrong++;
      }
      val.push(V);
    }

    // for each node, the wires at it: the node at the other end, the cell that one is in, and whose signal the wire carries
    const W = D.wires.length / 7, deg = new Float64Array(M), at = new Int32Array(M + 1);
    for (let w = 0; w < W; w++) { const f = D.wires[7 * w], t = D.wires[7 * w + 1]; deg[f]++; deg[t]++; at[f + 1]++; at[t + 1]++; }
    for (let i = 0; i < M; i++) at[i + 1] += at[i];
    const E = at[M], aOn = new Int32Array(E), aDc = new Int32Array(E), aOx = new Float64Array(E), aOy = new Float64Array(E), aSig = new Int32Array(E), aTheirs = new Uint8Array(E), fill = Int32Array.from(at.subarray(0, M));
    for (let w = 0; w < W; w++) {
      const f = D.wires[7 * w], t = D.wires[7 * w + 1], dx = D.wires[7 * w + 2], dy = D.wires[7 * w + 3], sig = D.wires[7 * w + 4];
      let e = fill[t]++; aOn[e] = f; aDc[e] = dy * ew + dx; aOx[e] = dx; aOy[e] = dy; aSig[e] = sig;                           // it ends here: it starts dx, dy away
      e = fill[f]++; aOn[e] = t; aDc[e] = -(dy * ew + dx); aOx[e] = -dx; aOy[e] = -dy; aSig[e] = sig; aTheirs[e] = 1;       // it starts here: the signal is its reader's
    }

    // when a gate can take its value: no sooner than a step after the last signal it reads, no later than a step
    // before the first gate that reads it; an output's reader is its kept bit, at the generation's end
    const reads = (j) => (D.gates[3 * j] === 0 ? [D.gates[3 * j + 1]] : [D.gates[3 * j + 1], D.gates[3 * j + 2]]);
    const soon = new Int32Array(M), late = new Int32Array(M), readers = Array.from({ length: N }, () => []);
    let depth = 0;
    for (let j = 0; j < NG; j++) { let s = 0; for (const r of reads(j)) { s = Math.max(s, soon[r]); readers[r].push(NIN + j); } soon[NIN + j] = s + 1; depth = Math.max(depth, s + 1); }
    for (let i = N - 1; i >= NIN; i--) { late[i] = depth; for (const r of readers[i]) late[i] = Math.min(late[i], late[r] - 1); }
    /** The gates spread over the generation. First in the order of their last moment, as many a step as an even
     * share asks for and those at their last moment besides; then one at a time to the step, between what the gate
     * reads and what reads it, where the fewest take their value, until no gate can go where two fewer do. */
    function evenly() {
      const when = new Int32Array(M), left = new Int32Array(N), cnt = new Int32Array(depth + 2), ready = [];
      for (let j = 0; j < NG; j++) { left[NIN + j] = reads(j).filter((r) => r >= NIN).length; if (!left[NIN + j]) ready.push(NIN + j); }
      for (let k = 1, done = 0; k <= depth; k++) {
        ready.sort((p, q) => late[p] - late[q] || p - q);
        const want = Math.round((NG * k) / depth), now = [];
        while (ready.length && (done + now.length < want || late[ready[0]] <= k)) now.push(ready.shift());
        for (const i of now) { when[i] = k; cnt[k]++; done++; }
        for (const i of now) for (const r of readers[i]) if (--left[r] === 0) ready.push(r);
      }
      for (let pass = 1, moved = 1; moved; pass++) {
        moved = 0;
        for (let q = 0; q < NG; q++) {
          const j = pass % 2 ? NG - 1 - q : q, i = NIN + j, at = when[i];
          let lo = 1, hi = depth, best = at;
          for (const r of reads(j)) if (r >= NIN) lo = Math.max(lo, when[r] + 1);
          for (const r of readers[i]) hi = Math.min(hi, when[r] - 1);
          for (let k = lo; k <= hi; k++) if (k !== at && cnt[k] + 1 < cnt[at] && (best === at || cnt[k] < cnt[best] || (cnt[k] === cnt[best] && Math.abs(k - at) > Math.abs(best - at)))) best = k;
          if (best !== at) { cnt[at]--; cnt[best]++; when[i] = best; moved++; }
        }
      }
      return when;
    }
    const even = evenly();

    /** Where every node stands at rest, by cell: the shared layout, displaced `s` times the noise. */
    function spread(s) {
      const bx = new Float64Array(EC * M), by = new Float64Array(EC * M);
      for (let y = ey; y < ey + eh; y++) for (let x = ex; x < ex + ew; x++) {
        const o = ext(x, y) * M;
        for (let i = NIN; i < M; i++) {
          let dx = 0, dy = 0;
          if (s) {
            const X = x + D.bx[i], Y = y + D.by[i];
            SPREAD.waves.forEach(([far, len], k) => { dx += far * noise(X / len, Y / len, 2 * k + 1); dy += far * noise(X / len, Y / len, 2 * k + 2); });
            dx += SPREAD.each * (hash(x * 4099 + i, y, 91) * 2 - 1); dy += SPREAD.each * (hash(x * 4099 + i, y, 92) * 2 - 1);
          }
          bx[o + i] = D.bx[i] + s * dx; by[o + i] = D.by[i] + s * dy;
        }
      }
      return { x: bx, y: by };
    }

    /** The nodes of the cells of `rect` at generation index g, every other cell's staying at rest (B). Gauss-Seidel,
     * over-relaxed: the system is a spring network's, symmetric and positive, so any OMEGA under 2 comes to the
     * same answer, and this one comes to it in the fewest sweeps (concept_anim.mjs prints how many). */
    const OMEGA = 1.4, pulls = new WeakMap();
    function settle(g, T, KAPPA, B, rect, from, tol, most) {
      const X = Float64Array.from(from ? from.x : B.x), Y = Float64Array.from(from ? from.y : B.y), V = val[g], bx = B.x, by = B.y;
      const [rx, ry, rw, rh] = rect || D.patch, om = settle.omega || OMEGA;
      // what does not change with the generation: the tether's pull, and the pull every wire has at rest
      let C = pulls.get(B);
      if (!C || C.k !== KAPPA) {
        C = { k: KAPPA, x: new Float64Array(EC * M), y: new Float64Array(EC * M) };
        for (let y = py; y < py + ph; y++) for (let x = px; x < px + pw; x++) {
          const c = ext(x, y), o = c * M;
          for (let i = NIN; i < M; i++) {
            let sx = KAPPA * deg[i] * bx[o + i], sy = KAPPA * deg[i] * by[o + i];
            for (let e = at[i]; e < at[i + 1]; e++) { const q = (c + aDc[e]) * M + aOn[e]; sx -= bx[q] + aOx[e] - bx[o + i]; sy -= by[q] + aOy[e] - by[o + i]; }
            C.x[o + i] = sx; C.y[o + i] = sy;
          }
        }
        pulls.set(B, C);
      }
      const cx = C.x, cy = C.y;
      let sweeps = 0, worst = 1;
      for (; sweeps < (most || 500) && worst > (tol || 1e-6); sweeps++) {
        worst = 0;
        for (let y = ry; y < ry + rh; y++) for (let x = rx; x < rx + rw; x++) {
          const c = ext(x, y), o = c * M;
          for (let i = NIN; i < M; i++) {
            let sx = cx[o + i], sy = cy[o + i], sk = KAPPA * deg[i];
            for (let e = at[i]; e < at[i + 1]; e++) {
              const oc = c + aDc[e], q = oc * M + aOn[e], k = 1 + T * V[(aTheirs[e] ? oc : c) * M + aSig[e]];
              sx += k * (X[q] + aOx[e]); sy += k * (Y[q] + aOy[e]); sk += k;
            }
            const mx = (sx / sk - X[o + i]) * om, my = (sy / sk - Y[o + i]) * om, d = Math.max(Math.abs(mx), Math.abs(my));
            if (d > worst) worst = d;
            X[o + i] += mx; Y[o + i] += my;
          }
        }
      }
      return { x: X, y: Y, sweeps };
    }
    /** Where the nodes stand, as the page's textures take it: x and y from the patch's corner, a row a cell. */
    function pack(P) {
      const f = new Float32Array(EC * M * 2);
      for (let c = 0; c < EC; c++) { const cx = ex + (c % ew) - px, cy = ey + Math.floor(c / ew) - py; for (let i = NIN; i < M; i++) { f[(c * M + i) * 2] = cx + P.x[c * M + i]; f[(c * M + i) * 2 + 1] = cy + P.y[c * M + i]; } }
      return f;
    }
    return { N, NIN, M, G, W, EC, ex, ey, ew, eh, val, state, ext, deg, soon, late, even, depth, checked, wrong, spread, settle, pack };
  }

  // ---- the page -------------------------------------------------------------------------------------------------------------
  // No vertex buffer: an instance is one wire (or node) of one cell in view, known by its number alone, so that a frame
  // is a draw call a layer however many cells are in view.
  // the halo of a flash: how wide its light falls off round the node, in the node's radii, and in pixels at least
  const HALO = { radii: 0.95, least: 1.1 };
  const SHARED = `#version 300 es
precision highp float; precision highp int; precision highp sampler2D; precision highp isampler2D;
uniform sampler2D uPosA, uPosB, uPosA2, uPosB2, uValZ, uValA, uValB, uColA, uColB;      // Z, A, B: two generations ago, the last one, this one
uniform isampler2D uNet, uSeen;      // row 0, a wire: the nodes it starts and ends at, cells east and south to where it starts; row 1: its signal, 1 if from a kept bit, the steps its front leaves and arrives at; row 2: a gate's kind and the two signals it reads; row 3: a node's step. The cells in view
uniform vec2 uCentre, uHalf;
uniform float uScale, uTick, uSteps, uEase, uSwap, uHeld, uDimA;
uniform vec3 uDim;
uniform int uEach, uAcross;          // instances a cell; cells in a row of those known
int stepOf(int node) { return texelFetch(uNet, ivec2(node, 3), 0).r; }
// from where the last generation left a node to where this one has it, while the front passes it
vec2 place(ivec2 at) {
  float lo = clamp(float(stepOf(at.x)) - 0.25 * uEase, 0.0, uSteps - uEase), m = smoothstep(lo, lo + uEase, uTick);
  vec2 p = mix(texelFetch(uPosA, at, 0).rg, texelFetch(uPosB, at, 0).rg, m);
  if (uSwap > 0.0) p = mix(p, mix(texelFetch(uPosA2, at, 0).rg, texelFetch(uPosB2, at, 0).rg, m), uSwap);
  return p;
}
`;
  // how bright a change still is, by the steps since it passed: a spark, and an ember that is out a generation later
  const EMBER = `float ember(float age, float steps) { float y = 1.0 - clamp(age / steps, 0.0, 1.0); return age < 0.0 ? 0.0 : 0.45 * exp(-age / 6.0) * y + 0.55 * y * y; }
`;
  const WIRE_VS = SHARED + `uniform float uBend, uVary, uGlow;
uniform vec3 uWidth;
uniform int uPass, uSegs;
out float vT; out float vAcross;
flat out vec4 vColA; flat out vec4 vColB; flat out vec3 vBits; flat out vec3 vWhen;
void main() {
  int slot = gl_InstanceID / uEach, wi = gl_InstanceID - slot * uEach, cell = texelFetch(uSeen, ivec2(slot, 0), 0).r;
  ivec4 ends = texelFetch(uNet, ivec2(wi, 0), 0), more = texelFetch(uNet, ivec2(wi, 1), 0);
  int src = cell + ends.w * uAcross + ends.z, tint = more.y == 1 ? src : cell;
  ivec2 sig = ivec2(more.x, cell);
  bool v0 = texelFetch(uValZ, sig, 0).r > 0.5, v1 = texelFetch(uValA, sig, 0).r > 0.5, v2 = texelFetch(uValB, sig, 0).r > 0.5;
  // nothing of this wire in this layer: never at one, or nothing changed on it
  if (uPass == 1 ? !(v0 || v1 || v2) : uPass >= 2 && v0 == v1 && v1 == v2) { gl_Position = vec4(2.0, 2.0, 2.0, 1.0); return; }
  float w = uPass == 0 ? uWidth.x : uPass == 1 ? max(uWidth.x, uWidth.y) : uWidth.z * 1.8, sigma = uPass == 2 ? uGlow : 0.0;
  uint h = uint(cell) * 2654435761u ^ uint(wi) * 2246822519u; h ^= h >> 15; h *= 3266489917u; h ^= h >> 13;
  vec2 a = place(ivec2(ends.x, src)), b = place(ivec2(ends.y, cell));
  vec2 d = b - a, c = (a + b) * 0.5 + vec2(-d.y, d.x) * uBend * (1.0 + uVary * (float(h & 65535u) / 32767.5 - 1.0));
  float t = float(gl_VertexID >> 1) / float(uSegs), u = 1.0 - t, side = float(gl_VertexID & 1) * 2.0 - 1.0;
  vec2 p = u * u * a + 2.0 * u * t * c + t * t * b, tg = u * (c - a) + t * (b - c);
  float len = length(tg); vec2 n = len > 1e-9 ? vec2(-tg.y, tg.x) / len : vec2(0.0, 1.0);
  float halfW = sigma > 0.0 ? 3.0 * sigma + w * 0.5 : max(w, 1.0) * 0.5 + 0.75;
  vec2 q = (p - uCentre) * uScale + n * side * halfW;
  gl_Position = vec4(q.x / uHalf.x, -q.y / uHalf.y, 0.0, 1.0);
  vec4 ca = texelFetch(uColA, ivec2(tint, 0), 0), cb = texelFetch(uColB, ivec2(tint, 0), 0);
  vColA = vec4(ca.rgb, more.y == 1 ? 0.9 : mix(0.34, 0.62, ca.a)); vColB = vec4(cb.rgb, more.y == 1 ? 0.9 : mix(0.34, 0.62, cb.a));
  vBits = vec3(v0 ? 1.0 : 0.0, v1 ? 1.0 : 0.0, v2 ? 1.0 : 0.0);
  vWhen = vec3(float(more.z), float(more.w - more.z), length(d) * uScale);          // the step the front leaves at, the steps it is on its way, the wire's length in pixels
  vT = t; vAcross = side * halfW;
}`;
  const WIRE_FS = `#version 300 es
precision highp float; precision highp int;
uniform int uPass;
uniform float uTick, uSteps, uHeld, uGlow, uDimA, uHead;
uniform vec3 uWidth, uDim;
in float vT; in float vAcross;
flat in vec4 vColA; flat in vec4 vColB; flat in vec3 vBits; flat in vec3 vWhen;
out vec4 o;
${EMBER}float core(float w, float d) { return clamp(max(w, 1.0) * 0.5 + 0.5 - d, 0.0, 1.0) * min(w, 1.0); }
void main() {
  float d = abs(vAcross);
  if (uPass == 0) { o = vec4(uDim, 1.0) * (uDimA * core(uWidth.x, d)); return; }
  bool v0 = vBits.x > 0.5, v1 = vBits.y > 0.5, v2 = vBits.z > 0.5;
  float at = vWhen.x + vT * vWhen.y;             // the step at which the front passes this point of the wire
  bool past = uTick >= at, one = past ? v2 : v1;
  // the last change here: this generation's once the front has passed, else the one before's
  float heat = past ? (v1 != v2 ? max(uHeld, ember(uTick - at, uSteps)) : 0.0) : (v0 != v1 ? ember(uTick + uSteps - at, uSteps) : 0.0);
  if (uPass == 1) {
    if (one) { vec4 c = past ? vColB : vColA; o = vec4(c.rgb, 1.0) * (c.a * core(uWidth.y, d)); }
    else o = vec4(0.22 * heat * core(uWidth.x, d));
    return;
  }
  // the front itself, while it is on the wire: a spark with a short tail
  float head = 0.0, on = uTick - vWhen.x;
  if (v1 != v2 && on >= 0.0 && on <= vWhen.y) { float back = (uTick - at) / vWhen.y * vWhen.z; head = exp(-back * back / (2.0 * uHead * uHead * (back < 0.0 ? 0.1 : 1.0))) * (1.0 - uHeld) * (v2 ? 1.0 : 0.6); }
  float hot = max(one ? heat : 0.0, head);
  if (hot < 0.004) discard;
  float w = uWidth.z * (1.0 + 0.8 * head);
  // the halo: the light of half the hot core's width, spread uGlow to either side
  float cover = uPass == 2 ? exp(-d * d / (2.0 * uGlow * uGlow)) * min(1.0, w / (uGlow * 5.0132)) * 0.85 : core(w, d);
  o = vec4(mix(vColB.rgb, vec3(1.0), 0.72), 1.0) * (hot * cover);
}`;
  const NODE_VS = SHARED + EMBER + `uniform float uR, uSpark;
uniform vec3 uBg, uInk;
uniform int uFirst;                  // the first node of the kind drawn: a gate, or a kept bit
out vec2 vP; flat out int vKind; flat out vec4 vFill; flat out vec4 vLine; flat out float vR; flat out float vSW; flat out vec2 vFlash;
bool changed(int signal, int cell) { return (texelFetch(uValA, ivec2(signal, cell), 0).r > 0.5) != (texelFetch(uValB, ivec2(signal, cell), 0).r > 0.5); }
void main() {
  int slot = gl_InstanceID / uEach, ni = gl_InstanceID - slot * uEach, cell = texelFetch(uSeen, ivec2(slot, 0), 0).r;
  ivec4 gate = uEach == 5 ? ivec4(4, 0, 0, 0) : texelFetch(uNet, ivec2(ni, 2), 0);
  int kind = gate.x;                 // 0 not, 1 and, 2 or, 3 xor, 4 a kept bit
  ivec2 at = ivec2(uFirst + ni, cell);
  bool v0 = texelFetch(uValZ, at, 0).r > 0.5, v1 = texelFetch(uValA, at, 0).r > 0.5, v2 = texelFetch(uValB, at, 0).r > 0.5;
  float age = uTick - float(stepOf(at.x));
  bool past = age >= 0.0, one = past ? v2 : v1;
  vec4 cb = texelFetch(uColB, ivec2(cell, 0), 0), c = past ? cb : texelFetch(uColA, ivec2(cell, 0), 0);
  float heat = past ? (v1 != v2 ? max(uHeld, ember(age, uSteps)) : 0.0) : (v0 != v1 ? ember(age + uSteps, uSteps) : 0.0);
  // a change reaches a node as the node takes its value: it flashes whether or not its own value changes, and swells if it does
  bool got = kind == 4 ? v1 != v2 : changed(gate.y, cell) || changed(gate.z, cell);
  float lit = past ? exp(-age / 2.5) * (1.0 - uHeld) : 0.0, flash = got ? lit : 0.0, pop = v1 != v2 ? lit : 0.0, fresh = one ? heat : 0.0;
  float r = uR * (1.0 + 0.6 * pop), sw = 0.0; vec4 fill, line = vec4(0.0);
  if (kind < 4) {
    if (one) fill = mix(vec4(c.rgb, mix(0.5, 0.95, c.a)), vec4(mix(c.rgb, vec3(1.0), 0.72), 1.0), fresh);
    else { fill = vec4(uDim, uDimA); r *= 0.8; }
    fill = mix(fill, vec4(1.0), flash);
  } else {
    r *= 1.7;
    if (one) { fill = mix(vec4(c.rgb, 1.0), vec4(1.0), max(fresh, flash)); line = mix(vec4(uBg, 1.0), vec4(cb.rgb, 1.0), fresh); sw = max(0.5, uR * mix(0.22, 0.3, fresh)); }
    else { fill = vec4(uBg, 1.0); line = vec4(mix(uInk, vec3(1.0), flash), 1.0); sw = max(0.7, uR * 0.3); }
  }
  float sigma = max(uSpark, r * ${HALO.radii}), reach = max(r * 1.3 + sw + 1.5, flash > 0.004 ? 3.0 * sigma : 0.0);
  vec2 corner = vec2(float(gl_VertexID & 1) * 2.0 - 1.0, float(gl_VertexID >> 1) * 2.0 - 1.0);
  vec2 q = (place(at) - uCentre) * uScale + corner * reach;
  gl_Position = vec4(q.x / uHalf.x, -q.y / uHalf.y, 0.0, 1.0);
  vP = corner * reach; vKind = kind; vFill = fill; vLine = line; vR = r; vSW = sw; vFlash = vec2(flash, sigma);
}`;
  const NODE_FS = `#version 300 es
precision highp float;
in vec2 vP; flat in int vKind; flat in vec4 vFill; flat in vec4 vLine; flat in float vR; flat in float vSW; flat in vec2 vFlash;
out vec4 o;
void main() {
  float d;
  if (vKind == 1 || vKind == 4) d = length(vP) - vR;
  else if (vKind == 2) { vec2 q = abs(vP) - vec2(vR * 0.86); d = max(q.x, q.y); }
  else if (vKind == 3) d = (abs(vP.x) + abs(vP.y) - vR * 1.2) * 0.7071;
  else d = length(vP) - vR * 0.55;
  float f = clamp(0.5 - d, 0.0, 1.0) * vFill.a, s = vSW > 0.0 ? clamp(vSW * 0.5 + 0.5 - abs(d), 0.0, 1.0) * vLine.a : 0.0;
  o = vec4(vFill.rgb * f, f) * (1.0 - s) + vec4(vLine.rgb * s, s);
  // the flash: light round the node, under it
  o += vec4(0.9 * vFlash.x * exp(-dot(vP, vP) / (2.0 * vFlash.y * vFlash.y))) * (1.0 - o.a);
}`;

  // what a frame of concept_zoom.mjs was drawn with at 186, 420 and 1,000 pixels a cell; between them, by the zoom's logarithm
  const LOOK = [{ S: 186, dim: 0.5, lit: 0.7, hot: 1.0, gate: 0.9, glow: 0.7, dimA: 0, gateA: 0.55 }, { S: 420, dim: 0.6, lit: 1.0, hot: 1.5, gate: 2.1, glow: 1.3, dimA: 0.55, gateA: 0.9 },
    { S: 1000, dim: 0.8, lit: 1.4, hot: 2.0, gate: 4.2, glow: 1.8, dimA: 0.7, gateA: 1 }];
  function look(S) {
    if (S <= LOOK[0].S) return { ...LOOK[0], gate: Math.max(0.5, (LOOK[0].gate * S) / LOOK[0].S) };
    if (S >= LOOK[2].S) return { ...LOOK[2], gate: (LOOK[2].gate * S) / LOOK[2].S };
    const i = S < LOOK[1].S ? 0 : 1, a = LOOK[i], b = LOOK[i + 1], t = Math.log(S / a.S) / Math.log(b.S / a.S), out = {};
    for (const k in a) out[k] = a[k] + (b[k] - a[k]) * t;
    return out;
  }
  const hex = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
  const PULLS = [[0, "off"], [1, "2×"], [3, "4×"], [8, "9×"]], SPREADS = [[0, "off"], [1, "a little"], [2, "more"]], SPEEDS = [2, 5, 10, 20, 40, 80, 160];      // steps a second
  // what the page shows at first, each as a place in its list: a wire at one pulls twice as hard, scatter "more", 10 steps a second, the gates spread evenly
  const FIRST = { pull: 1, spread: 2, speed: 2, when: 0 };
  const KAPPA = 0.3, NEAR = 2e-5;     // the tether; how near the answer, in cells
  const NITS = 1000, FADE = 2.5, SPAN = 14;      // a flash: its light at its first moment; the steps it falls to 1/e in; the steps after which it is not drawn
  const LIGHT_WGSL = `struct U { mid: vec2f, level: f32, pad: f32 };
@group(0) @binding(0) var<uniform> u: U;
struct V { @builtin(position) p: vec4f, @location(0) q: vec2f, @location(1) @interpolate(flat) at: vec4f, @location(2) @interpolate(flat) shape: vec4f };
// a flash: where it is from the picture's middle, in pixels, how wide its halo falls off, how much of it is left; then
// the node's radius, its kind, its line's width, and what of it the picture has white (0 all of it, 1 its line, 2 all but its line)
@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) at: vec4f, @location(1) shape: vec4f) -> V {
  let reach = max(shape.x * 1.3 + shape.z + 1.5, 3.0 * at.z);
  let q = vec2f(f32(i & 1u) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0) * reach;
  var o: V;
  o.p = vec4f((at.x + q.x) / u.mid.x, -(at.y + q.y) / u.mid.y, 0.0, 1.0); o.q = q; o.at = at; o.shape = shape;
  return o;
}
@fragment fn fs(v: V) -> @location(0) vec4f {
  let r = v.shape.x; let kind = v.shape.y; let p = v.q;
  var d = length(p) - r * 0.55;
  if (kind == 1.0 || kind == 4.0) { d = length(p) - r; }
  else if (kind == 2.0) { let k = abs(p) - vec2f(r * 0.86); d = max(k.x, k.y); }
  else if (kind == 3.0) { d = (abs(p.x) + abs(p.y) - r * 1.2) * 0.7071; }
  let f = clamp(0.5 - d, 0.0, 1.0);
  let s = select(0.0, clamp(v.shape.z * 0.5 + 0.5 - abs(d), 0.0, 1.0), v.shape.z > 0.0);
  var white = f;
  if (v.shape.w == 1.0) { white = s; } else if (v.shape.w == 2.0) { white = f * (1.0 - s); }
  // the node at the flash's light, and round it, where the node does not cover it, the halo
  let a = v.at.w * (white + exp(-dot(p, p) / (2.0 * v.at.z * v.at.z)) * (1.0 - (f * (1.0 - s) + s)));
  return vec4f(vec3f(u.level) * a, a);
}`;

  /** The shapes of all generations for one pull and one spread, one message a generation: run in a worker, so that
   * the page goes on drawing while they are made. */
  function serve(scope) {
    let Mo = null;
    const rests = new Map();
    scope.onmessage = (e) => {
      const m = e.data;
      if (m.data) { Mo = model(m.data); return; }
      if (!rests.has(m.spread)) rests.set(m.spread, Mo.spread(m.spread));
      const B = rests.get(m.spread);
      let last = null;
      for (let g = 0; g < Mo.G; g++) {
        const f = Mo.pack(m.pull ? (last = Mo.settle(g, m.pull, KAPPA, B, null, last, NEAR)) : B);
        scope.postMessage({ key: m.key, g, f, all: !m.pull }, [f.buffer]);
        if (!m.pull) break;
      }
    };
  }

  function start(D) {
    const $ = (id) => document.getElementById(id), canvas = $("web"), opt = Object.fromEntries(location.hash.slice(1).split("&").filter(Boolean).map((p) => { const [k, v] = p.split("="); return [k, v === undefined ? "1" : v]; }));
    const still = "still" in opt, gl = canvas.getContext("webgl2", { antialias: false, alpha: false, preserveDrawingBuffer: still });
    if (!gl) { $("fault").textContent = "This page draws with WebGL 2, which this browser does not offer."; $("fault").hidden = false; return; }
    const Mo = model(D), { M, N, NIN, G, EC, ew, ex, ey } = Mo, [px, py, pw, ph] = D.patch, NG = N - NIN, W = Mo.W;
    if (Mo.wrong) { $("fault").textContent = `${Mo.wrong} of ${Mo.checked} cells: the network and the engine differ.`; $("fault").hidden = false; }

    // -- programs
    const program = (vs, fs) => {
      const p = gl.createProgram();
      for (const [type, src] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) { const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s); if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s)); gl.attachShader(p, s); }
      gl.linkProgram(p);
      if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p));
      const u = {};
      for (let i = 0; i < gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); i++) { const n = gl.getActiveUniform(p, i).name; u[n] = gl.getUniformLocation(p, n); }
      gl.useProgram(p);
      ["uPosA", "uPosB", "uValA", "uValB", "uColA", "uColB", "uNet", "uSeen", "uValZ", "uPosA2", "uPosB2"].forEach((n, i) => u[n] && gl.uniform1i(u[n], i));
      return { p, u };
    };
    const wireP = program(WIRE_VS, WIRE_FS), nodeP = program(NODE_VS, NODE_FS);

    // -- what never changes: the wires and the gates of a cell, as the shaders look them up
    const cellsOf = [];
    for (let y = py; y < py + ph; y++) for (let x = px; x < px + pw; x++) cellsOf.push([x, y, Mo.ext(x, y)]);
    const STEPS = Mo.depth + 1, WHENS = [["evenly", Mo.even], ["as soon as they can", Mo.soon]];
    const netOf = (when) => {
      const net = new Int16Array(W * 4 * 4);
      for (let w = 0; w < W; w++) {
        const from = D.wires[7 * w], to = D.wires[7 * w + 1];
        net.set([from, to, D.wires[7 * w + 2], D.wires[7 * w + 3]], w * 4);
        net.set([D.wires[7 * w + 4], D.wires[7 * w + 5] >= 0 ? 1 : 0, when[from], to >= N ? STEPS : when[to]], (W + w) * 4);
      }
      for (let g = 0; g < NG; g++) net.set([D.gates[3 * g], D.gates[3 * g + 1], D.gates[3 * g + (D.gates[3 * g] ? 2 : 1)], 0], (2 * W + g) * 4);
      for (let i = 0; i < M; i++) net[(3 * W + i) * 4] = when[i];
      return net;
    };
    const none = gl.createVertexArray(), seenNow = new Int16Array(cellsOf.length);

    // -- a generation's signals and colours
    const texture = (unit, inner, w, h, format, type, data) => { const t = gl.createTexture(); gl.activeTexture(gl.TEXTURE0 + unit); gl.bindTexture(gl.TEXTURE_2D, t); gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1); gl.texImage2D(gl.TEXTURE_2D, 0, inner, w, h, 0, format, type, data); for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, k, gl.NEAREST); for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, gl.CLAMP_TO_EDGE); return t; };
    const netT = WHENS.map((w) => texture(6, gl.RGBA16I, W, 4, gl.RGBA_INTEGER, gl.SHORT, netOf(w[1]))), seenT = texture(7, gl.R16I, cellsOf.length, 1, gl.RED_INTEGER, gl.SHORT, seenNow), valT = [], colT = [];
    for (let g = 0; g < G; g++) {
      valT.push(texture(2, gl.R8, M, EC, gl.RED, gl.UNSIGNED_BYTE, Mo.val[g].map((v) => v * 255)));
      const col = new Uint8Array(EC * 4);
      for (let y = ey; y < ey + Mo.eh; y++) for (let x = ex; x < ex + ew; x++) { const s = Mo.state(g, x, y), c = s ? D.palette[s] : D.vacuum; col.set([c[0], c[1], c[2], s ? 255 : 0], Mo.ext(x, y) * 4); }
      colT.push(texture(4, gl.RGBA8, EC, 1, gl.RGBA, gl.UNSIGNED_BYTE, col));
    }

    // -- where the nodes stand, a texture a generation, for the pull and the spread chosen
    const set = { pull: +(opt.pull ?? FIRST.pull), spread: +(opt.spread ?? FIRST.spread), speed: +(opt.speed ?? FIRST.speed), when: +(opt.when ?? FIRST.when) };
    const rests = new Map(), rest = (s) => { if (!rests.has(s)) rests.set(s, Mo.spread(SPREADS[s][0])); return rests.get(s); };
    const posTex = (f) => texture(0, gl.RG32F, M, EC, gl.RG, gl.FLOAT, f);
    // made in a worker where the browser lets this page start one, else here, a generation a frame
    let worker = null;
    const jobs = new Map();
    try {
      worker = new Worker(URL.createObjectURL(new Blob([$("code").textContent, "\nANIM.serve(self);"], { type: "text/javascript" })));
      worker.onmessage = (e) => { const job = jobs.get(e.data.key), t = posTex(e.data.f); if (e.data.all) for (let g = 0; g < G; g++) { job.tex[g] = t; job.pos[g] = e.data.f; } else { job.tex[e.data.g] = t; job.pos[e.data.g] = e.data.f; } job.count = e.data.all ? G : job.count + 1; };
      worker.onerror = () => { worker = null; for (const job of jobs.values()) if (job.count < G) { job.tex.length = 0; job.pos.length = 0; job.count = 0; job.here = true; } };
      worker.postMessage({ data: D });
    } catch (e) { worker = null; }
    /** The shapes of all generations for a pull and a spread: `count` of them are there, and step() makes the next where no worker does. */
    function poser(pull, spread, here) {
      const T = PULLS[pull][0], s = SPREADS[spread][0], job = { key: pull + "," + spread, tex: [], pos: [], count: 0, here: here || !worker };
      let last = null;
      job.step = () => {
        if (!job.here || job.count === G) return;
        const B = rest(spread);
        if (!T) { const f = Mo.pack(B), t = posTex(f); for (let g = 0; g < G; g++) { job.tex[g] = t; job.pos[g] = f; } job.count = G; return; }
        last = Mo.settle(job.count, T, KAPPA, B, null, last, NEAR); job.pos[job.count] = Mo.pack(last); job.tex[job.count] = posTex(job.pos[job.count]); job.count++;
      };
      jobs.set(job.key, job);
      if (!job.here) worker.postMessage({ key: job.key, pull: T, spread: s });
      return job;
    }
    let poses = null, making = null, swap = null;
    const made = new Map(), want = () => set.pull + "," + set.spread;

    // -- the view: its middle, in cells, and the pixels of a cell
    const view = { x: +(opt.cx ?? D.focus[0] + 0.5), y: +(opt.cy ?? D.focus[1] + 0.5), S: +(opt.s ?? 0) }, home = { ...view };
    let dpr = 1, cw = 0, ch = 0;
    function fit() {
      dpr = Math.min(window.devicePixelRatio || 1, 2); cw = canvas.clientWidth; ch = canvas.clientHeight;
      const w = Math.round(cw * dpr), h = Math.round(ch * dpr);
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }      // setting a canvas's size empties it
      const lit = $("lit");
      if (lit.width !== w || lit.height !== h) { lit.width = w; lit.height = h; }
      if (!home.S) home.S = cw / 6.1;
      if (!view.S) view.S = home.S;
      clamp();
    }
    function clamp() {
      view.S = Math.min(1800, Math.max(view.S, cw / (pw - 2), ch / (ph - 2)));
      const hw = cw / view.S / 2, hh = ch / view.S / 2;
      view.x = Math.min(px + pw - 1 - hw, Math.max(px + 1 + hw, view.x)); view.y = Math.min(py + ph - 1 - hh, Math.max(py + 1 + hh, view.y));
    }
    new ResizeObserver(() => { fit(); chrome(); dirty = true; if (still && poses) draw(); }).observe(canvas);

    // -- time: in generations, each of STEPS steps. At rest a generation is drawn as it ends, with all that changed
    // in it white; anywhere else, as the front stands.
    const END = 1 - 1e-6, before = (g) => (D.loop || g ? (g + G - 1) % G : 0);
    let tau = +(opt.t ?? 0), playing = !still && !("paused" in opt), stopAt = null, dirty = true, lastNow = null;
    let ended = !playing && tau === Math.floor(tau);      // at rest at a generation's end
    if (ended) tau += END;
    let held = ended ? 1 : 0;
    const smooth = (a, b, x) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
    const said = {}, say = (id, text) => { if (said[id] !== text) { said[id] = text; $(id).textContent = text; } };

    function draw() {
      const g = ((Math.floor(tau) % G) + G) % G, phase = tau - Math.floor(tau), tick = phase * STEPS, A = before(g), Z = before(A), L = look(view.S), k = dpr;
      // a node takes at least 10 steps over its way, and a third of a second
      const to = swap ? swap.to : poses, ease = Math.min(STEPS, Math.max(10, 0.3 * SPEEDS[set.speed]));
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.clearColor(1 / 255, 5 / 255, 10 / 255, 1); gl.clear(gl.COLOR_BUFFER_BIT);
      gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      const bind = (unit, t) => { gl.activeTexture(gl.TEXTURE0 + unit); gl.bindTexture(gl.TEXTURE_2D, t); };
      bind(0, poses.tex[A]); bind(1, poses.tex[g]); bind(9, to.tex[A]); bind(10, to.tex[g]); bind(8, valT[Z]); bind(2, valT[A]); bind(3, valT[g]); bind(4, colT[A]); bind(5, colT[g]);
      const S = view.S * k, hw = cw / view.S / 2, hh = ch / view.S / 2;
      let seen = 0;
      for (const [x, y, c] of cellsOf) if (x + 2 > view.x - hw && x - 1 < view.x + hw && y + 2 > view.y - hh && y - 1 < view.y + hh) seenNow[seen++] = c;
      bind(6, netT[set.when]); bind(7, seenT); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, seen, 1, gl.RED_INTEGER, gl.SHORT, seenNow, 0);
      gl.bindVertexArray(none);
      const common = (P, each) => {
        gl.useProgram(P.p); gl.uniform2f(P.u.uCentre, view.x - px, view.y - py); gl.uniform2f(P.u.uHalf, canvas.width / 2, canvas.height / 2); gl.uniform1f(P.u.uScale, S);
        gl.uniform1f(P.u.uTick, tick); gl.uniform1f(P.u.uSteps, STEPS); gl.uniform1f(P.u.uEase, ease); gl.uniform1f(P.u.uSwap, swap ? smooth(0, 1, swap.s) : 0); gl.uniform1f(P.u.uHeld, held);
        gl.uniform3fv(P.u.uDim, hex(D.colours.dim)); gl.uniform1i(P.u.uAcross, ew); gl.uniform1i(P.u.uEach, each);
      };
      const segs = S < 260 ? 6 : S < 700 ? 10 : 16;
      const wires = (pass) => { gl.uniform1i(wireP.u.uPass, pass); gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 2 * segs + 2, seen * W); };
      const nodes = (first, each) => { gl.uniform1i(nodeP.u.uFirst, first); gl.uniform1i(nodeP.u.uEach, each); gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, seen * each); };
      common(wireP, W);
      gl.uniform1i(wireP.u.uSegs, segs); gl.uniform3f(wireP.u.uWidth, L.dim * k, L.lit * k, L.hot * k); gl.uniform1f(wireP.u.uDimA, L.dimA); gl.uniform1f(wireP.u.uGlow, L.glow * k);
      gl.uniform1f(wireP.u.uBend, D.bend); gl.uniform1f(wireP.u.uVary, 0.35 * SPREADS[set.spread][0]); gl.uniform1f(wireP.u.uHead, Math.min(36, Math.max(5, 0.035 * view.S)) * k);
      if (L.dimA > 0.01) wires(0);
      wires(1);
      common(nodeP, NG);
      gl.uniform1f(nodeP.u.uR, L.gate * k); gl.uniform1f(nodeP.u.uSpark, HALO.least * k); gl.uniform1f(nodeP.u.uDimA, L.gateA); gl.uniform3fv(nodeP.u.uBg, hex(D.colours.bg)); gl.uniform3fv(nodeP.u.uInk, hex(D.colours.ink2));
      nodes(NIN, NG);
      gl.useProgram(wireP.p); wires(2); wires(3); gl.useProgram(nodeP.p);
      nodes(N, 5);
      say("gen", (D.at + g).toLocaleString("en-US"));
      say("tick", `step ${Math.min(STEPS, Math.floor(tick) + 1)} of ${STEPS}`);
      const part = (phase * 100).toFixed(1) + "%";
      if (said.bar !== part) { said.bar = part; $("bar").firstChild.style.width = part; }
      say("zoom", `one cell = ${Math.round(view.S).toLocaleString("en-US")} pixels`);
      lightDraw({ g, A, tick, ease, seen });
    }

    // -- light: the flashes again, on a canvas the display shows past paper white
    const light = { asked: !still && !("sdr" in opt), white: +(opt.white ?? D.white ?? 200), on: false, gpu: null, why: "", seen: null, busy: false }, hdr = matchMedia("(dynamic-range: high)");
    const inHdr = () => hdr.matches || "hdr" in opt;      // `hdr` in the address: a display the browser does not report as one
    const level = NITS / light.white, encoded = 1.055 * Math.pow(level, 1 / 2.4) - 0.055;       // times paper white, and as extended sRGB holds it
    // the gates of each step, for each way of spreading them
    const lists = WHENS.map(([, when]) => { const by = Array.from({ length: STEPS + 1 }, () => []); for (let i = NIN; i < N; i++) by[when[i]].push(i); return by; });
    function lightSay() {
      light.on = !!light.gpu && light.asked && inHdr();
      const how = light.on ? `This display is in HDR: a flash is white at ${NITS.toLocaleString("en-US")} nits, ${level.toFixed(level % 1 ? 1 : 0)} times paper white, taken as ${light.white} nits${"white" in opt ? ", as the address says" : D.white ? ", which Windows had when this page was made" : ""}.`
        : `On a display in HDR a flash is white at ${NITS.toLocaleString("en-US")} nits; here it is paper white: ${!light.asked ? "asked for in the address" : !inHdr() ? "this display is not in HDR" : light.why || "the second canvas is not ready yet"}.`;
      say("lightsay", how);
      document.documentElement.dataset.light = light.on ? `on: ${level.toFixed(3)} times paper white, ${encoded.toFixed(4)} in extended sRGB` : "off: " + how;
      chrome(); dirty = true;
    }
    async function lightInit() {
      light.seen = inHdr();
      if (light.gpu || light.busy || !light.asked || !light.seen) return lightSay();
      light.busy = true;
      try {
        if (!navigator.gpu) throw new Error("this browser has no WebGPU");
        const ad = await navigator.gpu.requestAdapter();
        if (!ad) throw new Error("WebGPU finds no adapter");
        const dev = await ad.requestDevice(), ctx = $("lit").getContext("webgpu"), mod = dev.createShaderModule({ code: LIGHT_WGSL });
        ctx.configure({ device: dev, format: "rgba16float", colorSpace: "srgb", toneMapping: { mode: "extended" }, alphaMode: "premultiplied" });
        if ((ctx.getConfiguration().toneMapping || {}).mode !== "extended") throw new Error("this browser's canvas has no extended tone mapping");
        const over = { srcFactor: "one", dstFactor: "one-minus-src-alpha" };
        const pipe = dev.createRenderPipeline({ layout: "auto", primitive: { topology: "triangle-strip" },
          vertex: { module: mod, entryPoint: "vs", buffers: [{ arrayStride: 32, stepMode: "instance", attributes: [{ shaderLocation: 0, offset: 0, format: "float32x4" }, { shaderLocation: 1, offset: 16, format: "float32x4" }] }] },
          fragment: { module: mod, entryPoint: "fs", targets: [{ format: "rgba16float", blend: { color: over, alpha: over } }] } });
        const data = new Float32Array(8 * 65536), ub = dev.createBuffer({ size: 16, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
        const vb = dev.createBuffer({ size: data.byteLength, usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST });
        const bind = dev.createBindGroup({ layout: pipe.getBindGroupLayout(0), entries: [{ binding: 0, resource: { buffer: ub } }] });
        dev.addEventListener("uncapturederror", (e) => console.error("light:", e.error.message));
        light.gpu = { dev, ctx, pipe, data, ub, vb, bind, drawn: false, count: 0 };
      } catch (e) { light.why = e.message; }
      light.busy = false;
      lightSay();
    }
    /** The flashes of the frame just drawn, as the node shader has them: a node flashes as it takes its value, if a
     * signal it reads changed, and stands where the shader put it. */
    function lightDraw(f) {
      const gp = light.gpu, t0 = performance.now();
      if (!gp) return;
      let n = 0;
      if (light.on && held < 1) {
        const when = WHENS[set.when][1], steps = lists[set.when], S = view.S * dpr, r0 = look(view.S).gate * dpr, VA = Mo.val[f.A], VB = Mo.val[f.g];
        const pa = poses.pos[f.A], pb = poses.pos[f.g], qa = swap && swap.to.pos[f.A], qb = swap && swap.to.pos[f.g], sw = swap ? smooth(0, 1, swap.s) : 0, cx = view.x - px, cy = view.y - py;
        const ember = (age) => { const y = 1 - Math.min(1, Math.max(0, age / STEPS)); return 0.45 * Math.exp(-age / 6) * y + 0.55 * y * y; };
        const put = (i, c, ring) => {
          const o = c * M, lit = Math.exp(-(f.tick - when[i]) / FADE) * (1 - held), j = 3 * (i - NIN), changed = VA[o + i] !== VB[o + i];
          if (lit < 0.004 || n === 65536) return;
          if (ring ? !changed : VA[o + D.gates[j + 1]] === VB[o + D.gates[j + 1]] && (!D.gates[j] || VA[o + D.gates[j + 2]] === VB[o + D.gates[j + 2]])) return;
          const lo = Math.min(Math.max(when[i] - 0.25 * f.ease, 0), STEPS - f.ease), m = smooth(lo, lo + f.ease, f.tick), e = (o + i) * 2;
          let x = pa[e] + (pb[e] - pa[e]) * m, y = pa[e + 1] + (pb[e + 1] - pa[e + 1]) * m;
          if (swap) { x += (qa[e] + (qb[e] - qa[e]) * m - x) * sw; y += (qa[e + 1] + (qb[e + 1] - qa[e + 1]) * m - y) * sw; }
          const one = VB[o + i] > 0, r = r0 * (1 + 0.6 * (changed ? lit : 0)) * (ring ? 1.7 : one ? 1 : 0.8), d = gp.data, q = 8 * n++;
          d[q] = (x - cx) * S; d[q + 1] = (y - cy) * S; d[q + 2] = Math.max(HALO.least * dpr, HALO.radii * r); d[q + 3] = lit;
          // a kept bit is a ring with a line: at one all of it but the line goes white, at zero the line alone
          d[q + 4] = r; d[q + 5] = ring ? 4 : D.gates[j]; d[q + 6] = !ring ? 0 : one ? Math.max(0.5, r0 * (0.22 + 0.08 * Math.max(held, ember(f.tick - when[i])))) : Math.max(0.7, r0 * 0.3); d[q + 7] = !ring ? 0 : one ? 2 : 1;
        };
        for (let s = 0; s < f.seen; s++) {
          const c = seenNow[s];
          for (let k = Math.max(1, Math.ceil(f.tick - SPAN)); k <= Math.min(Mo.depth, Math.floor(f.tick)); k++) for (const i of steps[k]) put(i, c, false);
          if (f.tick <= SPAN) for (let b = 0; b < 5; b++) put(N + b, c, true);
        }
      }
      gp.count = n;
      if (!n && !gp.drawn) return;
      gp.dev.queue.writeBuffer(gp.ub, 0, new Float32Array([canvas.width / 2, canvas.height / 2, encoded, 0]));
      if (n) gp.dev.queue.writeBuffer(gp.vb, 0, gp.data, 0, 8 * n);
      const enc = gp.dev.createCommandEncoder();
      lightPass(enc, gp.ctx.getCurrentTexture().createView());
      gp.dev.queue.submit([enc.finish()]);
      gp.drawn = n > 0;
      if ("probe" in opt && n && !gp.probed) { gp.probed = true; lightProbe(); }
      // `probe`: what the flashes cost the page a frame, here (the GPU's own part is not in it)
      if ("probe" in opt) { const c = gp.cost || (gp.cost = { ms: 0, most: 0, n: 0, flashes: 0 }), ms = performance.now() - t0; c.ms += ms; c.most = Math.max(c.most, ms); c.n++; c.flashes = Math.max(c.flashes, n); if (c.n % 30 === 0) document.documentElement.dataset.lightCost = `${(c.ms / c.n).toFixed(3)} ms a frame over ${c.n} frames, ${c.most.toFixed(2)} at most; ${c.flashes} flashes at most`; }
    }
    function lightPass(enc, view) {
      const gp = light.gpu, pass = enc.beginRenderPass({ colorAttachments: [{ view, loadOp: "clear", storeOp: "store", clearValue: [0, 0, 0, 0] }] });
      if (gp.count) { pass.setPipeline(gp.pipe); pass.setBindGroup(0, gp.bind); pass.setVertexBuffer(0, gp.vb); pass.draw(4, gp.count); }
      pass.end();
    }
    /** `probe` in the address: the flashes of one frame drawn again into a texture of the canvas's kind and read back,
     * so that what the display is given can be told without a display: the brightest value, as extended sRGB holds
     * it, and what that is in linear light. */
    async function lightProbe() {
      const gp = light.gpu, w = canvas.width, h = canvas.height, row = Math.ceil((w * 8) / 256) * 256, half = (v) => { const e = (v >> 10) & 31, m = v & 1023; return (v >> 15 ? -1 : 1) * (e === 0 ? m * 2 ** -24 : e === 31 ? Infinity : (1 + m / 1024) * 2 ** (e - 15)); };
      // do the flashes of this canvas lie on the picture's own? Under the middle of one that is fresh the picture is near white, and beside it not
      const one = new Uint8Array(4), at = (x, y) => { gl.readPixels(Math.round(w / 2 + x), Math.round(h / 2 - y), 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, one); return (one[0] + one[1] + one[2]) / 3; };
      let fresh = 0, on = 0, mid = 0, beside = 0;
      for (let i = 0; i < gp.count; i++) { const [x, y, sg, lit] = gp.data.subarray(8 * i, 8 * i + 4); if (lit < 0.6 || Math.abs(x) > w / 2 - 4 * sg - 2 || Math.abs(y) > h / 2 - 4 * sg - 2) continue; const a = at(x, y), b = at(x + 4 * sg, y); fresh++; mid += a; beside += b; if (a > 140) on++; }
      const lies = fresh ? `; of ${fresh} fresh flashes ${on} lie on a flash of the picture (the picture under their middles is ${(mid / fresh).toFixed(0)} of 255 on average, and ${(beside / fresh).toFixed(0)} four widths beside)` : "";
      const tex = gp.dev.createTexture({ size: [w, h], format: "rgba16float", usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC }), buf = gp.dev.createBuffer({ size: row * h, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
      const enc = gp.dev.createCommandEncoder();
      lightPass(enc, tex.createView());
      enc.copyTextureToBuffer({ texture: tex }, { buffer: buf, bytesPerRow: row }, [w, h]);
      gp.dev.queue.submit([enc.finish()]);
      await buf.mapAsync(GPUMapMode.READ);
      const px16 = new Uint16Array(buf.getMappedRange());
      // the pixel with the most light: its colour, which the canvas holds times its cover, and how much of the pixel it covers
      let most = 0, cover = 0, lit = 0;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) { const o = (y * row) / 2 + x * 4, v = half(px16[o]); if (v > most) { most = v; cover = half(px16[o + 3]); } if (v > 1) lit++; }
      const colour = cover ? most / cover : 0, times = Math.pow((colour + 0.055) / 1.055, 2.4);
      document.documentElement.dataset.lightProbe = `${gp.count} flashes; the brightest pixel is ${colour.toFixed(4)} in extended sRGB, ${times.toFixed(3)} times paper white, ${Math.round(times * light.white)} nits at a paper white of ${light.white}, over ${(cover * 100).toFixed(1)} % of the pixel; ${lit} pixels are given more than paper white${lies}`;
      buf.unmap(); tex.destroy(); buf.destroy();
    }

    function frame(now) {
      const dt = lastNow === null ? 0 : Math.min(0.1, (now - lastNow) / 1000); lastNow = now;
      // the shapes asked for, made a generation a frame; then the nodes glide to them
      if (!making && !swap && poses.key !== want()) {
        if (made.has(want())) swap = { to: made.get(want()), s: 0 };
        else { making = poser(set.pull, set.spread); $("busy").hidden = false; }
      }
      if (making) {
        making.step();
        $("busy").textContent = `settling the shapes: generation ${Math.min(G, making.count + 1)} of ${G}`;
        if (making.count === G) { made.set(making.key, making); document.documentElement.dataset.shapes = `${making.here ? "made here" : "made in a worker"}, there ${Math.round(performance.now())} ms after the page`; swap = { to: making, s: 0 }; making = null; $("busy").hidden = true; }
      }
      if (swap) { swap.s += dt / 0.45; dirty = true; if (swap.s >= 1) { poses = swap.to; swap = null; } }
      if (playing || stopAt !== null) {                        // a generation asked for by its key runs to its end at no less than 60 steps a second
        tau += (dt * (playing ? SPEEDS[set.speed] : Math.max(60, SPEEDS[set.speed]))) / STEPS; dirty = true;
        if (stopAt !== null && tau >= stopAt) { tau = stopAt; stopAt = null; ended = true; }
      }
      if (held !== (ended ? 1 : 0)) { held = ended ? Math.min(1, held + dt / 0.3) : 0; dirty = true; }
      if (inHdr() !== light.seen) lightInit();                 // the display went into HDR, or out of it
      if (dirty) { draw(); dirty = false; }
      requestAnimationFrame(frame);
    }

    // -- what is written over it, and the hands on it
    const group = (id, names, key) => {
      const el = $(id);
      names.forEach((n, i) => { const b = document.createElement("button"); b.textContent = n; b.onclick = () => { set[key] = i; b.blur(); mark(); dirty = true; }; el.appendChild(b); });
      return () => [...el.children].forEach((b, i) => b.classList.toggle("on", i === set[key]));
    };
    const marks = [group("speed", SPEEDS.map(String), "speed"), group("pull", PULLS.map((p) => p[1]), "pull"), group("spread", SPREADS.map((s) => s[1]), "spread"), group("when", WHENS.map((w) => w[0]), "when")];
    const most = (when) => { const c = new Array(STEPS).fill(0); for (let i = NIN; i < N; i++) c[when[i]]++; return [Math.min(...c.slice(1)), Math.max(...c)]; }, share = most(Mo.even);
    function mark() {
      marks.forEach((m) => m());
      $("play").textContent = playing ? "pause" : "play";
      $("pullsay").textContent = PULLS[set.pull][0] ? `A wire at one pulls ${PULLS[set.pull][1].replace("×", "")} times as hard as one at zero, so a gate moves as the front passes it.` : "No wire pulls harder than another: the gates stand still and only the signals move.";
      $("spreadsay").hidden = !SPREADS[set.spread][0];
      $("stepsay").textContent = `The network is ${Mo.depth} gates deep, so a generation is ${STEPS} steps; at its end the rings take the outputs. ` + (set.when ? "A gate takes its value a step after the last gate it reads has its own, as soon as it can."
        : `A gate takes its value a step or more after every gate it reads and before every gate that reads it; within that the gates are spread, ${share[0]} to ${share[1]} to a step.`);
      chrome();
    }
    // a plate's outline, cut at two corners, drawn to the plate's own size
    function chrome() {
      for (const el of document.querySelectorAll(".plate")) {
        const w = el.offsetWidth, h = el.offsetHeight, c = 12;
        el.querySelector("svg").innerHTML = `<path d="M.5 .5H${w - c}L${w - 0.5} ${c}V${h - 0.5}H${c}L.5 ${h - c}Z" fill="${D.colours.bg2}" fill-opacity=".86" stroke="${D.colours.line}"/><path d="M.5 10.5V.5H10.5" fill="none" stroke="${D.colours.holo2}" stroke-opacity=".9"/>`;
      }
    }
    document.fonts.ready.then(chrome);
    const wrap = (t) => (D.loop ? ((t % G) + G) % G : Math.min(G - 1e-6, Math.max(0, t)));
    const toggle = () => { playing = !playing; stopAt = null; if (playing) ended = false; mark(); };
    // a generation: forward by letting it run to its end, back at once
    const step = (d) => {
      const f = Math.floor(tau), done = ended || tau - f >= END;
      playing = false;
      if (d > 0) { if (done) tau = wrap(f + 1); stopAt = Math.floor(tau) + END; ended = false; }
      else { tau = wrap(f - 1) + END; stopAt = null; ended = true; held = 1; }
      mark(); dirty = true;
    };
    // a step: to the whole step before or after, the nodes of that step having just taken their values
    const nudge = (d) => { playing = false; stopAt = null; ended = false; tau = wrap((Math.round(tau * STEPS) + d + 1e-4) / STEPS); mark(); dirty = true; };
    $("play").onclick = () => { toggle(); $("play").blur(); };
    $("check").textContent = `${Mo.checked.toLocaleString("en-US")} networks, a cell and a generation each, give the state the engine gave next` + (Mo.wrong ? `, but for ${Mo.wrong}` : "") + ".";
    addEventListener("keydown", (e) => {
      if (e.key === " ") { toggle(); e.preventDefault(); }
      else if (e.key === "ArrowRight") step(1);
      else if (e.key === "ArrowLeft") step(-1);
      else if (e.key === "." || e.key === ">") nudge(1);
      else if (e.key === "," || e.key === "<") nudge(-1);
      else if (e.key === "Home" || e.key === "0") { Object.assign(view, home); clamp(); dirty = true; }
      else if (e.key === "h" || e.key === "H") document.body.classList.toggle("bare");
    });
    canvas.addEventListener("wheel", (e) => {
      e.preventDefault();
      const r = canvas.getBoundingClientRect(), mx = e.clientX - r.left - cw / 2, my = e.clientY - r.top - ch / 2, wx0 = view.x + mx / view.S, wy0 = view.y + my / view.S;
      view.S *= Math.exp(-e.deltaY * 0.0015); clamp();
      view.x = wx0 - mx / view.S; view.y = wy0 - my / view.S; clamp(); dirty = true;
    }, { passive: false });
    let grab = null;
    canvas.addEventListener("pointerdown", (e) => { grab = [e.clientX, e.clientY, view.x, view.y]; canvas.setPointerCapture(e.pointerId); canvas.classList.add("grab"); });
    canvas.addEventListener("pointermove", (e) => { if (!grab) return; view.x = grab[2] - (e.clientX - grab[0]) / view.S; view.y = grab[3] - (e.clientY - grab[1]) / view.S; clamp(); dirty = true; });
    for (const n of ["pointerup", "pointercancel"]) canvas.addEventListener(n, () => { grab = null; canvas.classList.remove("grab"); });
    canvas.addEventListener("dblclick", () => { Object.assign(view, home); clamp(); dirty = true; });

    document.body.classList.toggle("bare", "bare" in opt);
    fit(); mark();
    // the first picture does not wait: the nodes stand at rest, and glide to where their signals pull them once that is known
    if (!still) { poses = poser(0, set.spread, true); poses.step(); made.set(poses.key, poses); }
    if (still) {                                               // one frame, for a picture: the shapes made at once
      poses = poser(set.pull, set.spread, true); while (poses.count < G) poses.step();
      draw(); document.title = "ready";
    } else { requestAnimationFrame(frame); lightInit(); }
  }
  return { model, start, serve, SPREAD, KAPPA, NEAR, PULLS, SPREADS, FIRST };
})();
