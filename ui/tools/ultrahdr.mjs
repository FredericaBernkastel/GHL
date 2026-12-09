/* A picture in two renditions in one file: a baseline JPEG that every viewer shows as it is, and a gain map beside it
   that a viewer on a display with headroom applies (Ultra HDR, ISO 21496-1: Chrome, Edge, Safari, Android). What a
   PNG on the PQ curve cannot give, an SDR viewer showing the SDR picture, this gives: the SDR picture is the file's
   own, and the light above paper white is the map's.

   The container's layout is the one hdr_swatch.py of the ui-spec-artifact skill writes for its flat swatches (after
   libultrahdr's, as worked out in https://github.com/Safdar-Ali-India/brighter-than-white, MIT); the JPEG writer
   here takes any picture. Standard library only. */
// ---- a baseline JPEG: 8 bits, every component at full resolution (4:4:4), the standard tables (ITU T.81, Annex K) ---
const ZZ = [0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28,
  35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63];
const Q_LUMA = [16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62,
  18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99];
const Q_CHROMA = [17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99, 47, 66, 99, 99, 99, 99, 99, 99,
  ...Array(32).fill(99)];
const DC_BITS = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0], DC_VALS = [...Array(12).keys()];
const AC_BITS = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7D];
const AC_VALS = [0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32,
  0x81, 0x91, 0xA1, 0x08, 0x23, 0x42, 0xB1, 0xC1, 0x15, 0x52, 0xD1, 0xF0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0A];
for (const [h, lo] of [[1, 6], [2, 5], [3, 4], [4, 3], [5, 3], [6, 3], [7, 3], [8, 3], [9, 2], [10, 2], [11, 2], [12, 2], [13, 2], [14, 1], [15, 1]])
  for (let l = lo; l <= 10; l++) AC_VALS.push(h * 16 + l);
if (AC_VALS.length !== 162 || new Set(AC_VALS).size !== 162) throw new Error("the AC table is not the standard one");

function huffman(bits, vals) {                 // symbol -> [code, length]
  const out = new Map(); let code = 0, k = 0;
  bits.forEach((n, i) => { for (let j = 0; j < n; j++) out.set(vals[k++], [code++, i + 1]); code <<= 1; });
  return out;
}
const DC = huffman(DC_BITS, DC_VALS), AC = huffman(AC_BITS, AC_VALS);
const scaled = (table, quality) => {
  const s = quality < 50 ? 5000 / quality : 200 - 2 * quality;
  return table.map((v) => Math.max(1, Math.min(255, Math.floor((v * s + 50) / 100))));
};
// the DCT's basis: COS[u][x] = C(u)/2 cos((2x+1)u pi/16), C(0) = 1/sqrt 2, so that F = COS f COS^T
const COS = Array.from({ length: 8 }, (_, u) => Array.from({ length: 8 }, (_, x) => (u ? 0.5 : 0.5 * Math.SQRT1_2) * Math.cos((2 * x + 1) * u * Math.PI / 16)));
const seg = (marker, body) => { const h = Buffer.alloc(4); h[0] = 0xFF; h[1] = marker; h.writeUInt16BE(body.length + 2, 2); return Buffer.concat([h, body]); };

/** A baseline JPEG of `data`: w*h*channels bytes, channels 3 (sRGB, written as YCbCr) or 1 (grey). */
export function jpeg(w, h, data, channels, quality = 95) {
  const n = channels, qt = [scaled(Q_LUMA, quality), scaled(Q_CHROMA, quality)];
  const parts = [Buffer.from([0xFF, 0xD8]), seg(0xE0, Buffer.from("JFIF\0\x01\x01\0\0\x01\0\x01\0\0", "latin1"))];
  for (let t = 0; t < (n === 3 ? 2 : 1); t++) parts.push(seg(0xDB, Buffer.from([t, ...ZZ.map((i) => qt[t][i])])));
  const sof = Buffer.alloc(6 + 3 * n); sof[0] = 8; sof.writeUInt16BE(h, 1); sof.writeUInt16BE(w, 3); sof[5] = n;
  for (let c = 0; c < n; c++) { sof[6 + 3 * c] = c + 1; sof[7 + 3 * c] = 0x11; sof[8 + 3 * c] = c ? 1 : 0; }
  parts.push(seg(0xC0, sof), seg(0xC4, Buffer.from([0x00, ...DC_BITS, ...DC_VALS])), seg(0xC4, Buffer.from([0x10, ...AC_BITS, ...AC_VALS])));
  const sos = [n]; for (let c = 0; c < n; c++) sos.push(c + 1, 0x00); sos.push(0, 63, 0);
  parts.push(seg(0xDA, Buffer.from(sos)));

  let out = Buffer.alloc(1 << 20), len = 0, acc = 0, nb = 0;
  const byte = (b) => { if (len + 2 > out.length) { const o = Buffer.alloc(out.length * 2); out.copy(o); out = o; } out[len++] = b; if (b === 0xFF) out[len++] = 0; };
  const put = (code, l) => { acc = (acc << l) | code; nb += l; while (nb >= 8) { nb -= 8; byte((acc >>> nb) & 0xFF); } acc &= (1 << nb) - 1; };
  const size = (v) => { v = Math.abs(v); let s = 0; while (v) { s++; v >>= 1; } return s; };
  const plane = new Float64Array(64), tmp = new Float64Array(64), coef = new Int32Array(64), last = new Int32Array(n);
  const sample = (x, y, c) => {                  // the level-shifted sample, the picture's edge repeated past it
    const i = (Math.min(y, h - 1) * w + Math.min(x, w - 1)) * n;
    if (n === 1) return data[i] - 128;
    const r = data[i], g = data[i + 1], b = data[i + 2];
    return c === 0 ? 0.299 * r + 0.587 * g + 0.114 * b - 128 : c === 1 ? -0.168736 * r - 0.331264 * g + 0.5 * b : 0.5 * r - 0.418688 * g - 0.081312 * b;
  };
  for (let by = 0; by < h; by += 8) for (let bx = 0; bx < w; bx += 8) for (let c = 0; c < n; c++) {
    for (let y = 0; y < 8; y++) for (let x = 0; x < 8; x++) plane[y * 8 + x] = sample(bx + x, by + y, c);
    for (let y = 0; y < 8; y++) for (let u = 0; u < 8; u++) { let s = 0; for (let x = 0; x < 8; x++) s += COS[u][x] * plane[y * 8 + x]; tmp[y * 8 + u] = s; }
    const q = qt[c ? 1 : 0];
    for (let v = 0; v < 8; v++) for (let u = 0; u < 8; u++) { let s = 0; for (let y = 0; y < 8; y++) s += COS[v][y] * tmp[y * 8 + u]; coef[v * 8 + u] = Math.round(s / q[v * 8 + u]); }
    const diff = coef[0] - last[c]; last[c] = coef[0];
    let s = size(diff); put(...DC.get(s)); if (s) put(diff < 0 ? diff + (1 << s) - 1 : diff, s);
    let run = 0;
    for (let k = 1; k < 64; k++) {
      const v = coef[ZZ[k]];
      if (!v) { run++; continue; }
      while (run > 15) { put(...AC.get(0xF0)); run -= 16; }
      s = size(v); put(...AC.get((run << 4) | s)); put(v < 0 ? v + (1 << s) - 1 : v, s); run = 0;
    }
    if (run) put(...AC.get(0x00));
  }
  if (nb) put((1 << (8 - nb)) - 1, 8 - nb);
  return Buffer.concat([...parts, out.subarray(0, len), Buffer.from([0xFF, 0xD9])]);
}

// ---- the two as one file ----------------------------------------------------------------------------------------
const XMP = Buffer.from("http://ns.adobe.com/xap/1.0/\0", "latin1");
const ISO = Buffer.from("urn:iso:std:iso:ts:21496:-1\0", "latin1");
const primaryXmp = (length) => '<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Adobe XMP Core 5.1.2"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">' +
  '<rdf:Description xmlns:Container="http://ns.google.com/photos/1.0/container/" xmlns:Item="http://ns.google.com/photos/1.0/container/item/" ' +
  'xmlns:hdrgm="http://ns.adobe.com/hdr-gain-map/1.0/" hdrgm:Version="1.0"><Container:Directory><rdf:Seq>' +
  '<rdf:li rdf:parseType="Resource"><Container:Item Item:Semantic="Primary" Item:Mime="image/jpeg"/></rdf:li>' +
  `<rdf:li rdf:parseType="Resource"><Container:Item Item:Semantic="GainMap" Item:Mime="image/jpeg" Item:Length="${length}"/></rdf:li>` +
  '</rdf:Seq></Container:Directory></rdf:Description></rdf:RDF></x:xmpmeta>\n';
const g6 = (v) => String(Number(v.toPrecision(6)));
const gainXmp = (m) => '<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Adobe XMP Core 5.1.2"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">' +
  `<rdf:Description rdf:about="" xmlns:hdrgm="http://ns.adobe.com/hdr-gain-map/1.0/" hdrgm:Version="1.0" hdrgm:GainMapMin="${g6(m.gainMin)}" ` +
  `hdrgm:GainMapMax="${g6(m.gainMax)}" hdrgm:Gamma="1" hdrgm:OffsetSDR="${g6(m.offset)}" hdrgm:OffsetHDR="${g6(m.offset)}" hdrgm:HDRCapacityMin="0" ` +
  `hdrgm:HDRCapacityMax="${g6(m.headroom)}" hdrgm:BaseRenditionIsHDR="False"/></rdf:RDF></x:xmpmeta>\n`;
const MPF_BODY = 86;

/** The base JPEG and the gain-map JPEG as one file. `meta`: channels (1, a grey map for all three primaries, or 3, a
    gain each), gainMin and gainMax (log2 of the gain at map values 0 and 255, the same for every channel), headroom
    (log2 of the display headroom at which the map applies in full), offset (added to both renditions before the
    ratio, so black has one). A display with headroom H applies log2 gain min(1, log2 H / headroom) of it. */
export function ultraHdr(base, gain, meta) {
  const den = 2 ** 22, rat = (v) => [Math.round(v * den), den];
  const channels = meta.channels || 1, iso = Buffer.alloc(21 + 40 * channels);
  let o = 0; const u16 = (v) => { iso.writeUInt16BE(v, o); o += 2; }, u32 = (v) => { iso.writeUInt32BE(v >>> 0, o); o += 4; }, s32 = (v) => { iso.writeInt32BE(v, o); o += 4; };
  u16(0); u16(0); iso[o++] = (channels === 3 ? 0x80 : 0) | 0x40;   // versions; a channel or three, in the base's colour space
  u32(0); u32(1); u32(rat(meta.headroom)[0]); u32(den); // the base's headroom, none; the alternate's
  for (let c = 0; c < channels; c++) {                  // each channel: the map's range, its gamma, the two offsets
    s32(rat(meta.gainMin)[0]); u32(den); s32(rat(meta.gainMax)[0]); u32(den); u32(1); u32(1);
    s32(Math.round(meta.offset * den)); u32(den); s32(Math.round(meta.offset * den)); u32(den);
  }
  if (o !== iso.length) throw new Error("ISO 21496-1 metadata of " + o + " bytes");
  const secondary = Buffer.concat([gain.subarray(0, 2), seg(0xE1, Buffer.concat([XMP, Buffer.from(gainXmp(meta), "latin1")])), seg(0xE2, Buffer.concat([ISO, iso])), gain.subarray(2)]);
  if (base[2] !== 0xFF || base[3] !== 0xE0) throw new Error("the base does not begin with its JFIF segment");
  const app0End = 4 + base.readUInt16BE(4);
  let sos = 2; while (!(base[sos] === 0xFF && base[sos + 1] === 0xDA)) sos += 2 + base.readUInt16BE(sos + 2);
  const head = Buffer.concat([base.subarray(0, app0End), seg(0xE1, Buffer.concat([XMP, Buffer.from(primaryXmp(secondary.length), "latin1")])), seg(0xE2, Buffer.concat([ISO, Buffer.alloc(4)]))]);
  const middle = base.subarray(app0End, sos), tail = base.subarray(sos);
  const primaryLength = head.length + middle.length + 4 + MPF_BODY + tail.length;
  const mark = head.length + middle.length + 8;          // where "MM" is: the index counts its offsets from it
  const mpf = Buffer.alloc(MPF_BODY); let p = 0;
  const w8 = (b) => { b.copy(mpf, p); p += b.length; }, W16 = (v) => { mpf.writeUInt16BE(v, p); p += 2; }, W32 = (v) => { mpf.writeUInt32BE(v >>> 0, p); p += 4; };
  w8(Buffer.from("MPF\0MM", "latin1")); W16(0x2A); W32(8); W16(3);
  W16(0xB000); W16(7); W32(4); w8(Buffer.from("0100", "latin1"));
  W16(0xB001); W16(4); W32(1); W32(2);
  W16(0xB002); W16(7); W32(32); W32(50);
  W32(0);
  W32(0x00030000); W32(primaryLength); W32(0); W32(0);
  W32(0); W32(secondary.length); W32(primaryLength - mark); W32(0);
  if (p !== MPF_BODY) throw new Error("MPF of " + p + " bytes");
  return Buffer.concat([head, middle, seg(0xE2, mpf), tail, secondary]);
}
