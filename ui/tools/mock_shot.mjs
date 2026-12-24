/* The main window's drawing (ui/spec.html, #mock-main) as a picture of the whole window: 2560 x 1440, one unit a
   pixel, in HDR, twice:
     OUT.png  16 bits a channel, BT.2020 primaries on the PQ curve (cICP 9/16/0/1), paper white at the kit's own level
              (--c-nits-paper), its content light levels in cLLI. Exact, for a viewer that maps PQ to its display;
              one that does not tone-map PQ for SDR shows it dark (Firefox takes 10,000 nits for SDR white).
     OUT.jpg  the SDR picture with a gain map (Ultra HDR, ISO 21496-1, ui/tools/ultrahdr.mjs): every viewer shows the
              SDR picture as it is, and one that reads gain maps on a display with headroom lights it (Chrome, Edge,
              Safari), at paper white times the lit colour's level, in full where the display has the kit's peak.

       node ui/tools/mock_shot.mjs [OUT.png] [--jpeg OUT.jpg] [--sdr SDR.png] [--plain SDR.png] [--quality 95] [--probe] [--chrome PATH]
       node ui/tools/mock_shot.mjs --parts ui/tests/drawn.json

   OUT defaults to research/out/ui/main-window-hdr.png, the JPEG to the same name in .jpg. --sdr also writes what a
   display without the light shows, as a PNG; --plain writes that alone, in some seconds.

   --parts writes where every part of the chrome is in the drawing: each line of words, each icon, lamp and mark, its box in
   pixels and how bright each column and each row of it is. ui/tests/drawn.rs finds each again in the program's own picture and
   holds it to its pixels. To be written again when the drawing changes (the test says so).

   A browser gives no HDR picture of a page, so this takes four SDR ones in Chrome without a head, the page served by
   a server of its own, the drawing over the whole viewport (its link target) and lit as on an HDR display. The lit
   colours are pictures (*\/light/*.jpg, one colour with a gain map; light.json beside them says the colour and how
   many times paper white it stands at), and the server swaps them: as they are, all black, all white, and each in a
   colour of its own. Black and white give how much of a pixel a lit colour covers, the colours which one it is. A
   pixel a lit colour covers is then what lies behind it (the black picture) plus that colour at its level, as much
   as it covers; every other pixel is the plain picture's.
   What moves in the drawing is stopped at the same moment in every picture, the start of its cycle. */
import { spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import url from "node:url";
import zlib from "node:zlib";
import { jpeg, ultraHdr } from "./ultrahdr.mjs";

const HERE = path.dirname(url.fileURLToPath(import.meta.url));
const REPO = path.resolve(HERE, "..", "..");
const W = 2560, H = 1440;

// ---- arguments --------------------------------------------------------------------------------------------
const argv = process.argv.slice(2);
const opt = (name) => { const i = argv.indexOf(name); if (i < 0) return null; const v = argv[i + 1]; argv.splice(i, 2); return v; };
const flag = (name) => { const i = argv.indexOf(name); if (i < 0) return false; argv.splice(i, 1); return true; };
const PROBE = flag("--probe");
const SDR_OUT = opt("--sdr"), PLAIN = opt("--plain"), PARTS = opt("--parts");
const CHROME = opt("--chrome") || [
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
].find((p) => fs.existsSync(p));
const JPG_ARG = opt("--jpeg"), QUALITY = Number(opt("--quality") || 95);
const OUT = path.resolve(argv[0] || path.join(REPO, "research", "out", "ui", "main-window-hdr.png"));
const JPG_OUT = path.resolve(JPG_ARG || OUT.replace(/\.png$/i, "") + ".jpg");
if (!CHROME) throw new Error("no Chrome or Edge found: give --chrome PATH");

// ---- the lit colours: every picture of one, with its colour, its multiple of paper white and a code of its own ---
const SPEC = fs.readFileSync(path.join(REPO, "ui", "spec.html"), "utf8");
const PAPER = Number(/--c-nits-paper:\s*([\d.]+)/.exec(SPEC)[1]), PEAK = Number(/--c-nits-peak:\s*([\d.]+)/.exec(SPEC)[1]);
const LIGHT_DIRS = ["ui/kit/light", "ui/mock/light"];
const LIGHTS = [];
for (const d of LIGHT_DIRS) {
  const j = JSON.parse(fs.readFileSync(path.join(REPO, d, "light.json"), "utf8"));
  for (const [name, v] of Object.entries(j)) LIGHTS.push({ key: `${d}/${name}.jpg`, name, colour: v.colour, times: v.times });
}
const LEVELS = [0, 85, 170, 255];
const CODES = [];
for (const r of LEVELS) for (const g of LEVELS) for (const b of LEVELS) if (r || g || b) CODES.push([r, g, b]);
if (LIGHTS.length > CODES.length) throw new Error(`${LIGHTS.length} lit colours, ${CODES.length} codes`);
LIGHTS.forEach((l, i) => { l.code = CODES[i]; });
const BY_KEY = new Map(LIGHTS.map((l) => [l.key, l]));

// ---- PNG: read Chrome's (8 bits, RGB or RGBA), write a solid one and the HDR one ---------------------------------
function chunk(type, data) {
  const head = Buffer.alloc(8); head.writeUInt32BE(data.length, 0); head.write(type, 4, "latin1");
  const crc = Buffer.alloc(4); crc.writeUInt32BE(zlib.crc32(Buffer.concat([Buffer.from(type, "latin1"), data])) >>> 0, 0);
  return Buffer.concat([head, data, crc]);
}
const SIG = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
function ihdr(w, h, depth, ctype) {
  const b = Buffer.alloc(13); b.writeUInt32BE(w, 0); b.writeUInt32BE(h, 4); b[8] = depth; b[9] = ctype; return chunk("IHDR", b);
}
function solidPng([r, g, b]) {
  const n = 8, row = Buffer.alloc(1 + n * 3);
  for (let x = 0; x < n; x++) { row[1 + 3 * x] = r; row[2 + 3 * x] = g; row[3 + 3 * x] = b; }
  return Buffer.concat([SIG, ihdr(n, n, 8, 2), chunk("IDAT", zlib.deflateSync(Buffer.concat(Array(n).fill(row)))), chunk("IEND", Buffer.alloc(0))]);
}
function readPng(buf) {
  if (!buf.subarray(0, 8).equals(SIG)) throw new Error("not a PNG");
  let p = 8, w, h, depth, ctype, idat = [];
  while (p < buf.length) {
    const len = buf.readUInt32BE(p), type = buf.toString("latin1", p + 4, p + 8), data = buf.subarray(p + 8, p + 8 + len);
    if (type === "IHDR") { w = data.readUInt32BE(0); h = data.readUInt32BE(4); depth = data[8]; ctype = data[9]; if (data[12]) throw new Error("interlaced"); }
    else if (type === "IDAT") idat.push(data);
    p += 12 + len;
  }
  if (depth !== 8 || (ctype !== 2 && ctype !== 6)) throw new Error(`PNG of depth ${depth}, colour type ${ctype}`);
  const bpp = ctype === 6 ? 4 : 3, stride = w * bpp, raw = zlib.inflateSync(Buffer.concat(idat));
  const out = new Uint8Array(w * h * 3), cur = new Uint8Array(stride), prev = new Uint8Array(stride);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (stride + 1)], src = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
    for (let i = 0; i < stride; i++) {
      const a = i >= bpp ? cur[i - bpp] : 0, b = prev[i], c = i >= bpp ? prev[i - bpp] : 0;
      let v = src[i];
      if (f === 1) v += a; else if (f === 2) v += b; else if (f === 3) v += (a + b) >> 1;
      else if (f === 4) { const q = a + b - c, pa = Math.abs(q - a), pb = Math.abs(q - b), pc = Math.abs(q - c); v += pa <= pb && pa <= pc ? a : pb <= pc ? b : c; }
      cur[i] = v;
    }
    for (let x = 0; x < w; x++) for (let k = 0; k < 3; k++) out[(y * w + x) * 3 + k] = cur[x * bpp + k];
    prev.set(cur);
  }
  return { w, h, px: out };
}
function writePng16(file, w, h, rgb16, extra) {
  const stride = w * 6, raw = Buffer.alloc(h * (stride + 1));
  for (let y = 0; y < h; y++) {
    const o = y * (stride + 1); raw[o] = 2;      // Up: the rows above are mostly the same
    for (let i = 0; i < w * 3; i++) {
      const v = rgb16[y * w * 3 + i], u = y ? rgb16[(y - 1) * w * 3 + i] : 0;
      raw[o + 1 + 2 * i] = ((v >> 8) - (u >> 8)) & 255; raw[o + 2 + 2 * i] = ((v & 255) - (u & 255)) & 255;
    }
  }
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, Buffer.concat([SIG, ihdr(w, h, 16, 2), ...extra, chunk("IDAT", zlib.deflateSync(raw, { level: 9 })), chunk("IEND", Buffer.alloc(0))]));
}
function writePng8(file, w, h, rgb) {
  const stride = w * 3, raw = Buffer.alloc(h * (stride + 1));
  for (let y = 0; y < h; y++) { raw[y * (stride + 1)] = 0; Buffer.from(rgb.buffer, rgb.byteOffset + y * stride, stride).copy(raw, y * (stride + 1) + 1); }
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, Buffer.concat([SIG, ihdr(w, h, 8, 2), chunk("IDAT", zlib.deflateSync(raw, { level: 9 })), chunk("IEND", Buffer.alloc(0))]));
}

// ---- the server: the repository as it is, but for the lit colours of a pass ------------------------------------------
const TYPES = { ".html": "text/html; charset=utf-8", ".css": "text/css", ".js": "text/javascript", ".mjs": "text/javascript", ".json": "application/json",
  ".svg": "image/svg+xml", ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".woff2": "font/woff2", ".woff": "font/woff", ".ttf": "font/ttf", ".otf": "font/otf" };
const served = new Map();      // pass -> the lit pictures asked for in it
const memory = new Map();      // /mem/NAME -> a file written here, for Chrome to read back
const server = http.createServer((req, res) => {
  const mem = /^\/mem\/([\w.-]+)$/.exec(req.url);
  if (mem && memory.has(mem[1])) { res.writeHead(200, { "Content-Type": "image/jpeg", "Cache-Control": "no-store" }); res.end(memory.get(mem[1])); return; }
  const m = /^\/p\/([a-z]+)\/(.*)$/.exec(decodeURIComponent(req.url.split("?")[0].split("#")[0]));
  const file = m && path.resolve(REPO, m[2]);
  if (!m || !file.startsWith(REPO + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) { res.writeHead(404); res.end(); return; }
  const key = path.relative(REPO, file).split(path.sep).join("/"), lit = BY_KEY.get(key), pass = m[1];
  if (lit) served.get(pass)?.add(key);
  const body = !lit || pass === "real" ? fs.readFileSync(file)
    : solidPng(pass === "black" ? [0, 0, 0] : pass === "white" ? [255, 255, 255] : lit.code);
  res.writeHead(200, { "Content-Type": lit && pass !== "real" ? "image/png" : TYPES[path.extname(file).toLowerCase()] || "application/octet-stream", "Cache-Control": "no-store" });
  res.end(body);
});
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
const PORT = server.address().port;

// ---- Chrome over a pipe: no port of its own, a profile thrown away after ------------------------------------------
const profile = fs.mkdtempSync(path.join(os.tmpdir(), "mock-shot-"));
const chrome = spawn(CHROME, ["--headless", "--remote-debugging-pipe", `--user-data-dir=${profile}`, "--no-first-run", "--no-default-browser-check",
  "--hide-scrollbars", "--force-color-profile=srgb", "--mute-audio", `--window-size=${W},${H}`, "about:blank"], { stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"] });
const toChrome = chrome.stdio[3], fromChrome = chrome.stdio[4];
let nextId = 1, pending = new Map(), listeners = [], inbuf = Buffer.alloc(0);
fromChrome.on("data", (d) => {
  inbuf = Buffer.concat([inbuf, d]);
  for (let z; (z = inbuf.indexOf(0)) >= 0; inbuf = inbuf.subarray(z + 1)) {
    const msg = JSON.parse(inbuf.toString("utf8", 0, z));
    if (msg.id && pending.has(msg.id)) { const { ok, no } = pending.get(msg.id); pending.delete(msg.id); msg.error ? no(new Error(`${msg.error.message} (${msg.error.code})`)) : ok(msg.result); }
    else for (const l of listeners) l(msg);
  }
});
const send = (method, params = {}, sessionId) => new Promise((ok, no) => {
  const id = nextId++; pending.set(id, { ok, no });
  toChrome.write(JSON.stringify({ id, method, params, ...(sessionId ? { sessionId } : {}) }) + "\0");
});
const once = (method, sessionId) => new Promise((ok) => {
  const l = (m) => { if (m.method === method && m.sessionId === sessionId) { listeners = listeners.filter((x) => x !== l); ok(m.params); } };
  listeners.push(l);
});

let code = 0;
try {
  const { targetId } = await send("Target.createTarget", { url: "about:blank" });
  const { sessionId: S } = await send("Target.attachToTarget", { targetId, flatten: true });
  const cmd = (m, p) => send(m, p, S);
  await cmd("Page.enable"); await cmd("Runtime.enable");
  await cmd("Emulation.setDeviceMetricsOverride", { width: W, height: H, deviceScaleFactor: 1, mobile: false });
  await cmd("Emulation.setScrollbarsHidden", { hidden: true }).catch(() => {});
  // the page's light: its dark theme, and a display that has the headroom. Chrome may not emulate the second; then the
  // page's rules for it are made to hold anyway, and its script is told so.
  let emulated = true;
  await cmd("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: "dark" }, { name: "dynamic-range", value: "high" }] })
    .catch(async () => { emulated = false; await cmd("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: "dark" }] }); });
  await cmd("Page.addScriptToEvaluateOnNewDocument", { source: `try { localStorage.setItem("spec-hdr", "full"); } catch (e) {}` });

  const evaluate = async (expression) => {
    const r = await cmd("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  const PREP = `(async () => {
    const high = matchMedia("(dynamic-range: high)").matches;
    if (!high) {                         // the rules for a display with the headroom, made to hold
      const walk = (rules) => { for (const r of rules) { if (r instanceof CSSMediaRule && /dynamic-range\\s*:\\s*high/.test(r.media.mediaText)) r.media.mediaText = "all"; else if (r.cssRules) walk(r.cssRules); } };
      for (const s of document.styleSheets) { try { walk(s.cssRules); } catch (e) {} }
    }
    // the page's own way back from the figure, at its corner while the figure is the link's target, is not the window's
    const own = document.createElement("style"); own.textContent = "#mock-main .whole-close{display:none!important}"; document.head.append(own);
    await document.fonts.ready;
    const win = document.querySelector("#mock-main .win");
    // every lit picture in the drawing, on an element or on its ::before and ::after
    const urls = new Set(), other = new Set();
    for (const el of win.querySelectorAll("*")) for (const pe of [null, "::before", "::after"]) {
      const cs = getComputedStyle(el, pe);
      if (pe && cs.content === "none") continue;
      if (cs.display === "none") continue;
      for (const m of cs.backgroundImage.matchAll(/url\\("?([^")]+)"?\\)/g)) (/\\/light\\/[^/]+\\.jpg$/.test(m[1]) ? urls : other).add(m[1].slice(0, 80));
    }
    await Promise.all([...urls].map((u) => new Promise((ok) => { const i = new Image(); i.onload = i.onerror = ok; i.src = u; })));
    // what moves stops at the start of its cycle, in every pass the same
    for (const a of document.getAnimations()) { a.pause(); a.currentTime = 0; }
    await new Promise((ok) => requestAnimationFrame(() => requestAnimationFrame(ok)));
    const r = win.getBoundingClientRect();
    return { high, rect: [r.x, r.y, r.width, r.height], urls: [...urls].map((u) => u.replace(/^.*?\\/p\\/[a-z]+\\//, "")), other: [...other],
      animations: document.getAnimations().length, scale: getComputedStyle(win).scale };
  })()`;

  // Every part of the chrome with its box, from the page's own layout: the lines of words (text nodes that follow one another on
  // one baseline are one), the icons, the lamps and the marks. What is not the window's is taken away first: the pointer and its
  // tip, and the panel of boards, which the program has not.
  const PARTS_OF = `(async () => {
    const own = document.createElement("style");
    own.textContent = '#mock-main .win :is(.tipw,.ptr,[data-item="vis.boards"]){display:none!important}';
    document.head.append(own);
    await new Promise((ok) => requestAnimationFrame(() => requestAnimationFrame(ok)));
    const win = document.querySelector("#mock-main .win"), o = win.getBoundingClientRect(), fx = win.querySelector(".fx");
    const rect = (r) => ({ x0: r.left - o.left, y0: r.top - o.top, x1: r.right - o.left, y1: r.bottom - o.top });
    const seen = (e) => { for (let p = e; p !== win; p = p.parentElement) { const c = getComputedStyle(p); if (c.display === "none" || c.visibility === "hidden" || c.opacity === "0") return false; } return !e.closest(".cl"); };
    const of = (e) => e.closest("[data-item]")?.dataset.item ?? "";
    const ASCENT = { Rajdhani: 0.93, "Share Tech Mono": 0.885, "Cascadia Mono": 1900 / 2048 };
    const plates = [...fx.querySelectorAll(".k-plate.k-float:not(.top)")].map((e) => rect(e.getBoundingClientRect()));
    const under = (x, y) => plates.some((p) => x > p.x0 && x < p.x1 && y > p.y0 && y < p.y1);
    const lines = [], parts = [];
    const walk = document.createTreeWalker(fx, NodeFilter.SHOW_TEXT);
    for (let n; (n = walk.nextNode());) {
      const e = n.parentElement, words = n.data.replace("\u200b", "");
      if (!words.trim() || !seen(e)) continue;
      const cs = getComputedStyle(e), size = parseFloat(cs.fontSize), up = Math.round(ASCENT[cs.fontFamily.split(",")[0].replace(/"/g, "")] * size);
      const text = e.closest("text"), line = { of: of(e), t: words, size };
      if (text) {
        let k = 0;
        const w = document.createTreeWalker(text, NodeFilter.SHOW_TEXT);
        for (let q; (q = w.nextNode()) !== n;) k += q.data.length;
        const m = text.getScreenCTM(), at = (p) => [m.a * p.x + m.c * p.y + m.e - o.left, m.b * p.x + m.d * p.y + m.f - o.top];
        const [a, b] = [at(text.getStartPositionOfChar(k)), at(text.getEndPositionOfChar(k + n.data.length - 1))];
        if (Math.abs(m.b) > 0.5) Object.assign(line, { turned: true, x0: a[0] - 0.76 * size, x1: a[0] + 0.1 * size, y0: b[1], y1: a[1] });
        else Object.assign(line, { x0: a[0], x1: b[0], base: a[1] });
        // (a ruler's number under a panel's plate is the plate's)
        if (text.closest(".k-stage").parentElement === fx && under(a[0], a[1])) continue;
      } else {
        const r = document.createRange(); r.selectNodeContents(n);
        // (a name cut short has a second rectangle, of what is left of it)
        const q = rect([...r.getClientRects()].at(-1));
        Object.assign(line, { x0: q.x0, x1: q.x1, base: q.y0 + up });
        if (e.matches(".k-tree>div>span") && e.scrollWidth > e.clientWidth) { const c = document.createElement("canvas").getContext("2d"); c.font = cs.font; line.x1 += c.measureText("\u2026").width; line.t = line.t.slice(0, Math.round((q.x1 - q.x0) / c.measureText("a").width)) + "\u2026"; }
      }
      const last = lines.at(-1), near = (g) => g && !g.turned && !line.turned && line.x0 - g.x1 > -1 && line.x0 - g.x1 < 6 && Math.abs(g.base - line.base) < (g.size === line.size ? 1 : 0.6 * g.size);
      if (near(last)) { last.t += line.t; last.x1 = line.x1; if (line.size > last.size) { last.size = line.size; last.base = line.base; } }
      else lines.push(line);
    }
    const out = (what, words, b) => parts.push([what, words, [b.x0, b.y0, b.x1, b.y1]]);
    for (const l of lines) out(l.of, l.t.trim(), l.turned ? l : { x0: l.x0, x1: l.x1, y0: l.base - 0.76 * l.size, y1: l.base + 0.25 * l.size });
    const small = (b, dx, dy, w, h) => ({ x0: b.x0 + dx, y0: b.y0 + dy, x1: b.x0 + dx + w, y1: b.y0 + dy + h });
    for (const [q, name] of [["svg.k-icon", "icon"], [".k-lamp", "lamp"], [".k-tool", "tool"], [".k-corner", "corner"], [".k-state>i", "swatch"], [".k-grip", "grip"], [".k-link.is-on", "chain"], [".winbtn", "buttons"], [".o-k1,.o-k2", "key"], [".k-spin", "spinner"]])
      for (const e of fx.querySelectorAll(q)) if (seen(e)) out(of(e), name + " " + (e.dataset.act ?? e.dataset.item ?? e.parentElement.textContent.trim().slice(0, 24)), rect(e.getBoundingClientRect()));
    for (const e of fx.querySelectorAll(".k-readout")) {
      const b = rect(e.getBoundingClientRect()), w = b.x1 - b.x0, h = b.y1 - b.y0;
      for (const [name, dx, dy] of [["upper left", 0, 0], ["upper right", w - 4, 0], ["lower left", 0, h - 4], ["lower right", w - 4, h - 4]]) out(of(e), name + " of a readout's box", small(b, dx, dy, 4, 4));
    }
    for (const e of fx.querySelectorAll(".k-row.k-eng")) out(of(e), "bar of " + e.textContent.slice(0, 9), small(rect(e.getBoundingClientRect()), 0, 2, 6, 24));
    for (const e of fx.querySelectorAll(".k-scroll")) { const b = rect(e.getBoundingClientRect()); out(of(e), "scroll bar's upper end", small(b, -1, -4, 5, 10)); out(of(e), "its lower end", small(b, -1, b.y1 - b.y0 - 6, 5, 10)); }
    return { parts, html: win.outerHTML.length };
  })()`;

  const shot = async (pass) => {
    served.set(pass, new Set());
    const loaded = once("Page.loadEventFired", S);
    await cmd("Page.navigate", { url: `http://127.0.0.1:${PORT}/p/${pass}/ui/spec.html#mock-main` });
    await loaded;
    const info = await evaluate(PREP);
    await new Promise((ok) => setTimeout(ok, 400));
    const [x, y, w, h] = info.rect;
    if (Math.round(w) !== W || Math.round(h) !== H) throw new Error(`the drawing is ${w} x ${h}, not ${W} x ${H}: ${JSON.stringify(info)}`);
    const { data } = await cmd("Page.captureScreenshot", { format: "png", clip: { x, y, width: W, height: H, scale: 1 }, captureBeyondViewport: false });
    const img = readPng(Buffer.from(data, "base64"));
    return { info, img };
  };

  const A = await shot("real");
  const want = new Set(A.info.urls);
  console.log(`dynamic-range high: ${A.info.high ? "emulated" : "rules made to hold"}${emulated ? "" : " (Chrome would not emulate it)"}; ` +
    `${A.info.animations} animations stopped; ${want.size} lit pictures in the drawing`);
  const unknown = [...want].filter((k) => !BY_KEY.has(k));
  if (unknown.length) throw new Error("lit pictures with no light.json entry: " + unknown.join(", "));
  if (A.info.other.length) console.log("other pictures in the drawing (left as they are):", A.info.other.join(" | "));
  if (PROBE) { console.log(JSON.stringify(A.info, null, 1)); process.exitCode = 0; }
  else if (PLAIN) writePng8(path.resolve(PLAIN), W, H, A.img.px);
  else if (PARTS) {
    const { parts } = await evaluate(PARTS_OF);
    await new Promise((ok) => setTimeout(ok, 200));
    const [x, y] = A.info.rect, px = readPng(Buffer.from((await cmd("Page.captureScreenshot", { format: "png", clip: { x, y, width: W, height: H, scale: 1 } })).data, "base64")).px;
    const light = (i, j) => 0.3 * px[3 * (j * W + i)] + 0.5 * px[3 * (j * W + i) + 1] + 0.2 * px[3 * (j * W + i) + 2];
    const hex = (v) => v.map((q) => Math.round(q).toString(16).padStart(2, "0")).join("");
    const rows = parts.map(([of, name, [x0, y0, x1, y1]]) => {
      // (two pixels round it, within the window)
      const b = [Math.max(0, Math.floor(x0) - 2), Math.max(0, Math.floor(y0) - 2), Math.min(W, Math.ceil(x1) + 2), Math.min(H, Math.ceil(y1) + 2)];
      const [w, h] = [b[2] - b[0], b[3] - b[1]], across = Array(w).fill(0), down = Array(h).fill(0);
      for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) { const l = light(b[0] + i, b[1] + j); across[i] += l / h; down[j] += l / w; }
      return JSON.stringify([of, name, b, hex(across), hex(down)]);
    });
    // (what the drawing is of: its markup in the specification, so that a test sees when it is another)
    const from = SPEC.indexOf('<div class="win k-ground"'), markup = SPEC.slice(from, SPEC.indexOf('<a class="whole-close"', from));
    let h = 0xcbf29ce484222325n;
    for (const c of Buffer.from(markup.replace(/\r/g, ""))) h = BigInt.asUintN(64, (h ^ BigInt(c)) * 0x100000001b3n);
    fs.writeFileSync(path.resolve(PARTS), `{"drawing": "${h.toString(16).padStart(16, "0")}",\n "parts": [\n  ${rows.join(",\n  ")}\n ]}\n`);
    console.log(`${PARTS}: ${rows.length} parts`);
  }
  else {
    const B = await shot("black"), C = await shot("white"), I = await shot("index");
    for (const [n, p] of [["black", B], ["white", C], ["index", I]]) {
      const diff = [...want].filter((k) => !p.info.urls.includes(k));
      if (diff.length || p.info.urls.length !== want.size) throw new Error(`pass ${n} drew other lit pictures than the plain one`);
    }
    // ---- the light of every pixel ----
    const lin = new Float64Array(256);
    for (let i = 0; i < 256; i++) { const u = i / 255; lin[i] = u <= 0.04045 ? u / 12.92 : ((u + 0.055) / 1.055) ** 2.4; }
    const hexLin = (h) => [1, 3, 5].map((i) => lin[parseInt(h.slice(i, i + 2), 16)]);
    LIGHTS.forEach((l) => { l.lin = hexLin(l.colour); });
    const N = W * H, a = A.img.px, b = B.img.px, c = C.img.px, d = I.img.px;
    const USED = LIGHTS.map((l, i) => i).filter((i) => want.has(LIGHTS[i].key));
    const nearest = (q) => { let best = -1, bd = Infinity; for (const i of USED) { const e = Math.max(...q.map((v, j) => Math.abs(v - LIGHTS[i].code[j]))); if (e < bd) { bd = e; best = i; } } return [best, bd]; };
    const alpha = new Float32Array(N), which = new Int16Array(N).fill(-1);
    let unsure = 0, outside = 0;
    for (let p = 0; p < N; p++) {
      const k = 3 * p, al = ((c[k] - b[k]) + (c[k + 1] - b[k + 1]) + (c[k + 2] - b[k + 2])) / (3 * 255);
      if (al < 1.5 / 255) continue;
      alpha[p] = al;
      if (al < 0.3) continue;                  // too little of it to tell its colour: from its neighbours, below
      const [best, bd] = nearest([(d[k] - b[k]) / al, (d[k + 1] - b[k + 1]) / al, (d[k + 2] - b[k + 2]) / al]);
      which[p] = best; if (bd > 30) unsure++;
      // the plain picture should be the black one plus the lit colour where it covers
      const base = LIGHTS[best].colour, s = [1, 3, 5].map((i) => parseInt(base.slice(i, i + 2), 16));
      if (Math.max(...[0, 1, 2].map((j) => Math.abs(a[k + j] - b[k + j] - al * s[j]))) > 24) outside++;
    }
    for (let p = 0; p < N; p++) {            // a pixel lit a little takes the colour of the most lit near it
      if (!alpha[p] || which[p] >= 0) continue;
      const x = p % W, y = (p / W) | 0; let best = -1, ba = 0;
      for (let dy = -2; dy <= 2; dy++) for (let dx = -2; dx <= 2; dx++) {
        const xx = x + dx, yy = y + dy; if (xx < 0 || yy < 0 || xx >= W || yy >= H) continue;
        const q = yy * W + xx; if (which[q] >= 0 && alpha[q] > ba) { ba = alpha[q]; best = which[q]; }
      }
      if (best < 0) {                         // none near: its own colour, as well as it can be told
        const k = 3 * p, al = alpha[p];
        best = nearest([(d[k] - b[k]) / al, (d[k + 1] - b[k + 1]) / al, (d[k + 2] - b[k + 2]) / al])[0];
      }
      which[p] = -2 - best;                   // told from near, kept apart from the ones told by themselves
    }
    // linear BT.709 in paper whites -> BT.2020 -> nits -> PQ
    const M = [[0.627404, 0.329283, 0.043313], [0.069097, 0.919540, 0.011362], [0.016391, 0.088013, 0.895595]];
    const m1 = 2610 / 16384, m2 = 2523 / 4096 * 128, c1 = 3424 / 4096, c2 = 2413 / 4096 * 32, c3 = 2392 / 4096 * 32;
    const pq = (nits) => { const y = Math.max(0, Math.min(1, nits / 10000)) ** m1; return ((c1 + c2 * y) / (1 + c3 * y)) ** m2; };
    const out = new Uint16Array(N * 3), hdr = new Float32Array(N * 3), litMask = new Uint8Array(N);
    const OFFSET = 1 / 64;     // added to both renditions before their ratio, as libultrahdr does, so black has one
    let maxCll = 0, sumMax = 0, lit = 0, peakNits = 0;
    const counts = new Map();
    for (let p = 0; p < N; p++) {
      const k = 3 * p; let r = lin[a[k]], g = lin[a[k + 1]], bl = lin[a[k + 2]];
      const w = which[p] >= 0 ? which[p] : which[p] <= -2 ? -2 - which[p] : -1;
      if (w >= 0) {
        const l = LIGHTS[w], add = alpha[p] * l.times;
        r = lin[b[k]] + add * l.lin[0]; g = lin[b[k + 1]] + add * l.lin[1]; bl = lin[b[k + 2]] + add * l.lin[2];
        lit++; counts.set(l.key, (counts.get(l.key) || 0) + 1);
      }
      hdr[k] = r; hdr[k + 1] = g; hdr[k + 2] = bl; if (w >= 0) litMask[p] = 1;
      const R = (M[0][0] * r + M[0][1] * g + M[0][2] * bl) * PAPER, G = (M[1][0] * r + M[1][1] * g + M[1][2] * bl) * PAPER, Bb = (M[2][0] * r + M[2][1] * g + M[2][2] * bl) * PAPER;
      const mx = Math.max(R, G, Bb); if (mx > maxCll) maxCll = mx; sumMax += mx;
      out[k] = Math.round(pq(R) * 65535); out[k + 1] = Math.round(pq(G) * 65535); out[k + 2] = Math.round(pq(Bb) * 65535);
      const Y = 0.2627 * R + 0.6780 * G + 0.0593 * Bb; if (Y > peakNits) peakNits = Y;
    }
    const maxFall = sumMax / N;
    const cicp = chunk("cICP", Buffer.from([9, 16, 0, 1]));    // BT.2020 primaries, PQ, RGB, full range
    const clli = Buffer.alloc(8); clli.writeUInt32BE(Math.round(maxCll * 10000), 0); clli.writeUInt32BE(Math.round(maxFall * 10000), 4);
    writePng16(OUT, W, H, out, [cicp, chunk("cLLI", clli)]);
    if (SDR_OUT) writePng8(path.resolve(SDR_OUT), W, H, a);
    // ---- the same light as the SDR picture with a gain map ----
    // Chrome reads back what is written: the base as every viewer will decode it, so that the gain is reckoned from
    // that and not from the picture before JPEG, whose small errors a gain of many times would make large.
    const decoded = async (name) => Buffer.from(await evaluate(`(async () => {
      const i = new Image(); i.src = "/mem/${name}"; await i.decode();
      const cv = new OffscreenCanvas(i.naturalWidth, i.naturalHeight), x = cv.getContext("2d"); x.drawImage(i, 0, 0);
      const d = x.getImageData(0, 0, cv.width, cv.height).data, s = [];
      for (let p = 0; p < d.length; p += 4 * 4096) { let t = ""; for (let q = p; q < Math.min(d.length, p + 4 * 4096); q += 4) t += String.fromCharCode(d[q], d[q + 1], d[q + 2]); s.push(t); }
      return btoa(s.join(""));
    })()`), "base64");
    const baseJ = jpeg(W, H, a, 3, QUALITY);
    memory.set("base.jpg", baseJ);
    const sb = await decoded("base.jpg");
    if (sb.length !== N * 3) throw new Error("Chrome read the base back at another size");
    // a gain for each primary of each lit pixel, none below one: what is not lit stays exactly the base, and a lit
    // colour at the edge of another keeps its own hue
    const gainLog = new Float32Array(N * 3);
    let gainMax = 0;
    for (let p = 0; p < N; p++) {
      if (!litMask[p]) continue;
      for (let j = 3 * p; j < 3 * p + 3; j++) {
        const lg = Math.log2((hdr[j] + OFFSET) / (lin[sb[j]] + OFFSET));
        if (lg > 0) { gainLog[j] = lg; if (lg > gainMax) gainMax = lg; }
      }
    }
    const map = new Uint8Array(N * 3); for (let j = 0; j < N * 3; j++) map[j] = Math.round(255 * gainLog[j] / gainMax);
    const gainJ = jpeg(W, H, map, 3, 100);
    const meta = { channels: 3, gainMin: 0, gainMax, headroom: Math.log2(PEAK / PAPER), offset: OFFSET };
    const both = ultraHdr(baseJ, gainJ, meta);
    fs.mkdirSync(path.dirname(JPG_OUT), { recursive: true }); fs.writeFileSync(JPG_OUT, both);
    // and the file itself read back: as an SDR display shows it, its gain map, and from the two the light again
    memory.set("both.jpg", both); memory.set("gain.jpg", gainJ);
    const sf = await decoded("both.jpg"), gm = await decoded("gain.jpg");
    if (sf.length !== N * 3 || gm.length !== N * 3) throw new Error("Chrome read back pictures of another size");
    let sdrWorst = 0, sdrSum = 0, litN = 0, near = 0;
    const errs = [];
    for (let p = 0; p < N; p++) {
      const k = 3 * p;
      for (let j = 0; j < 3; j++) { const e = Math.abs(sf[k + j] - a[k + j]); sdrSum += e; if (e > sdrWorst) sdrWorst = e; }
      if (!litMask[p]) continue;
      litN++;
      const top = Math.max(hdr[k], hdr[k + 1], hdr[k + 2]);
      const e = Math.max(...[0, 1, 2].map((j) => Math.abs(((lin[sf[k + j]] + OFFSET) * 2 ** (gainMax * gm[k + j] / 255) - OFFSET) - hdr[k + j]))) * PAPER;
      errs.push(e);
      if (e <= 0.05 * top * PAPER + 2) near++;
    }
    errs.sort((x, y) => x - y);
    const pc = (q) => errs[Math.min(errs.length - 1, Math.floor(q * errs.length))].toFixed(0);
    console.log(`${path.relative(REPO, JPG_OUT).split(path.sep).join("/")}: ${(both.length / 1e6).toFixed(2)} MB, base quality ${QUALITY}, ` +
      `gain map of three channels, 0 to ${gainMax.toFixed(2)} stops, in full at ${meta.headroom.toFixed(2)} stops of headroom (${PEAK} / ${PAPER} nits)`);
    console.log(`  as an SDR display shows it, against the SDR picture: mean error ${(sdrSum / (3 * N)).toFixed(2)}, worst ${sdrWorst} of 255`);
    console.log(`  its light, rebuilt from the file: ${near} of ${litN} lit pixels within 5 % (+2 nits) of the PNG's; ` +
      `off by ${pc(0.5)} nits at the median, ${pc(0.95)} at the 95th percentile, ${pc(0.99)} at the 99th, ${errs.at(-1).toFixed(0)} at worst`);
    console.log(`${path.relative(REPO, OUT).split(path.sep).join("/")}: ${W} x ${H}, 16-bit BT.2020 PQ, paper white ${PAPER} nits; ` +
      `MaxCLL ${maxCll.toFixed(0)} nits, MaxFALL ${maxFall.toFixed(1)} nits, brightest luminance ${peakNits.toFixed(0)} nits`);
    console.log(`lit pixels: ${lit} (${(100 * lit / N).toFixed(2)} %); colour unsure at ${unsure}, plain picture off its lit colour at ${outside}`);
    console.log([...counts].sort((x, y) => y[1] - x[1]).map(([k, n]) => `${BY_KEY.get(k).name} ×${BY_KEY.get(k).times}: ${n}`).join("; "));
  }
} catch (e) {
  console.error(e.stack || String(e)); code = 1;
} finally {
  try { await send("Browser.close"); } catch (e) {}
  setTimeout(() => chrome.kill(), 2000).unref();
  server.close();
  await new Promise((ok) => chrome.once("exit", ok));
  fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  process.exitCode = code;
}
