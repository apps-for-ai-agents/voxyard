import fs from "node:fs";
import zlib from "node:zlib";

const [wasmPath, worldPath, outPath, landArg, pauseArg] = process.argv.slice(2);
const pauses = new Set((pauseArg || "").split(",").filter(Boolean).map(Number));
if (!wasmPath || !worldPath || !outPath) {
  console.error("usage: node export-world.mjs voxyard.wasm world.vxy out.bin.gz [land-radius] [pause-before-steps]");
  process.exit(2);
}
const LAND = Number(landArg || 0);
const STRIDE = 24;
const NORMALS = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

const { instance } = await WebAssembly.instantiate(fs.readFileSync(wasmPath), {});
const w = instance.exports;
const text = fs.readFileSync(worldPath);
const ptr = w.vx_alloc(text.length);
new Uint8Array(w.memory.buffer, ptr, text.length).set(text);
const steps = w.vx_load(ptr, text.length, 1);
w.vx_free(ptr, text.length);
if (steps < 0) throw new Error("voxyard could not load " + worldPath);
w.vx_land(LAND);
w.vx_mesh(0);

const box = (f) => [0, 1, 2, 3, 4, 5].map((k) => f(k));
const region = box(w.vx_region);
const focus = box(w.vx_focus);
const lbox = box(w.vx_land_box);

const world = JSON.parse(text.toString("utf8"));
const final = new Map();
world.steps.forEach((st, i) => {
  st.set.forEach((c, j) => final.set(c[0] + "," + c[1] + "," + c[2], { i, j, y: c[1], air: c[3] === "air" }));
});

const quads = [];
for (const kind of [0, 2, 1, 3]) {
  const n = w.vx_count(kind);
  if (!n) continue;
  const buf = new DataView(w.memory.buffer.slice(w.vx_buf(kind), w.vx_buf(kind) + n * STRIDE));
  for (let q = 0; q < n / 6; q++) {
    const vs = [0, 1, 2, 5].map((k) => {
      const o = (q * 6 + k) * STRIDE;
      return {
        p: [buf.getFloat32(o, true), buf.getFloat32(o + 4, true), buf.getFloat32(o + 8, true)],
        uv: [buf.getUint16(o + 12, true), buf.getUint16(o + 14, true)],
        col: [buf.getUint8(o + 16), buf.getUint8(o + 17), buf.getUint8(o + 18), buf.getUint8(o + 19)],
        aux: [buf.getUint8(o + 20), buf.getUint8(o + 21), buf.getUint8(o + 22), buf.getUint8(o + 23)],
      };
    });
    const f = vs[0].aux[0] & 7;
    const N = NORMALS[f];
    const ctr = [0, 1, 2].map((k) => (Math.min(...vs.map((v) => v.p[k])) + Math.max(...vs.map((v) => v.p[k]))) / 2);
    const cell = [0, 1, 2].map((k) => Math.floor(ctr[k] - N[k] * 0.01));
    quads.push({ vs, cell, trans: kind === 1 || kind === 3 });
  }
}

const shown = new Map();
for (const q of quads) {
  const key = q.cell.join(",");
  const c = final.get(key);
  if (c && !c.air) shown.set(key, c);
}
const perStep = new Map();
for (const [key, c] of shown) {
  if (!perStep.has(c.i)) perStep.set(c.i, []);
  perStep.get(c.i).push({ key, ...c });
}
const order = [...perStep.keys()].sort((a, b) => a - b);
const weight = (n) => Math.pow(n, 0.55);
const weightSum = order.reduce((s, i) => s + weight(perStep.get(i).length), 0);
const gapW = weightSum * 0.035;
const total = weightSum + gapW * order.filter((i) => pauses.has(i)).length;
const appear = new Map();
const stepSpan = [];
let acc = 0;
for (const i of order) {
  if (pauses.has(i)) acc += gapW / total;
  const cells = perStep.get(i).sort((a, b) => a.y - b.y || a.j - b.j);
  const span = weight(cells.length) / total;
  cells.forEach((c, k) => appear.set(c.key, acc + (span * k) / cells.length));
  stepSpan.push([i, +acc.toFixed(5), +(acc + span).toFixed(5)]);
  acc += span;
}

let lo = [Infinity, Infinity, Infinity];
for (const q of quads) for (const v of q.vs) for (let k = 0; k < 3; k++) lo[k] = Math.min(lo[k], Math.floor(v.p[k]));
const nq = quads.length;
const nOpaque = quads.filter((q) => !q.trans).length;
const SCALE = 128;
const P = new Int32Array(nq * 12);
const U = new Int32Array(nq * 8);
let uvErr = 0;
let posErr = 0;
quads.forEach((q, i) => {
  q.vs.forEach((v, k) => {
    for (let a = 0; a < 3; a++) {
      const s = Math.round((v.p[a] - lo[a]) * SCALE);
      posErr = Math.max(posErr, Math.abs(s - (v.p[a] - lo[a]) * SCALE) / SCALE);
      P[i * 12 + k * 3 + a] = s;
    }
    for (let a = 0; a < 2; a++) {
      const px = (v.uv[a] / 65535) * 512;
      const r = Math.round(px);
      uvErr = Math.max(uvErr, Math.abs(px - r));
      U[i * 8 + k * 2 + a] = r;
    }
  });
});
if (posErr > 0.01) throw new Error("position error " + posErr);
const base = new Uint16Array(nq * 3);
const corner = new Uint16Array(nq * 9);
const uv0 = new Uint16Array(nq * 2);
const uvd = new Uint8Array(nq * 6);
const tone = new Uint8Array(nq);
const alpha = new Uint8Array(nq);
const flags = new Uint8Array(nq);
const ao = new Uint8Array(nq);
const sky = new Uint8Array(nq * 4);
const blk = new Uint8Array(nq * 4);
const tq = new Uint16Array(nq);
let prev = [0, 0, 0];
let prevT = 0;
quads.forEach((q, i) => {
  for (let a = 0; a < 3; a++) {
    const c0 = P[i * 12 + a];
    base[i * 3 + a] = (c0 - prev[a]) & 0xffff;
    prev[a] = c0;
    for (let k = 1; k < 4; k++) corner[i * 9 + (k - 1) * 3 + a] = (P[i * 12 + k * 3 + a] - c0) & 0xffff;
  }
  for (let a = 0; a < 2; a++) {
    uv0[i * 2 + a] = U[i * 8 + a];
    for (let k = 1; k < 4; k++) {
      const d = U[i * 8 + k * 2 + a] - U[i * 8 + a];
      if (d < -128 || d > 127) throw new Error("uv span too large");
      uvd[i * 6 + (k - 1) * 2 + a] = d & 0xff;
    }
  }
  q.vs.forEach((v, k) => {
    ao[i] |= Math.round(v.aux[1] / 85) << (k * 2);
    sky[i * 4 + k] = (Math.round(v.aux[2] / 4.25) - (k ? Math.round(q.vs[0].aux[2] / 4.25) : 0)) & 0xff;
    blk[i * 4 + k] = (Math.round(v.aux[3] / 4.25) - (k ? Math.round(q.vs[0].aux[3] / 4.25) : 0)) & 0xff;
  });
  const c = q.vs[0].col;
  if (c[0] !== c[1] || c[1] !== c[2] || q.vs.some((v) => v.col.join() !== c.join())) throw new Error("quad colour is not uniform grey");
  tone[i] = c[0];
  alpha[i] = c[3];
  flags[i] = q.vs[0].aux[0];
  const t = appear.get(q.cell.join(","));
  const tv = t === undefined ? 0 : 1 + Math.round(t * 65534);
  tq[i] = (tv - prevT) & 0xffff;
  prevT = tv;
});
const split16 = (a) => {
  const o = new Uint8Array(a.length * 2);
  for (let i = 0; i < a.length; i++) {
    o[i] = a[i] & 0xff;
    o[a.length + i] = a[i] >> 8;
  }
  return o;
};
const planes = (a, n) => {
  const m = a.length / n;
  const o = new a.constructor(a.length);
  for (let i = 0; i < m; i++) for (let k = 0; k < n; k++) o[k * m + i] = a[i * n + k];
  return o;
};

const aw = w.vx_atlas_w();
const ah = w.vx_atlas_h();
const tile = w.vx_atlas_tile();
const pad = w.vx_atlas_pad();
const cellPx = tile + 2 * pad;
const cols = Math.floor(aw / cellPx);
const rows = Math.floor(ah / cellPx);
const src = new Uint8Array(w.memory.buffer.slice(w.vx_atlas(), w.vx_atlas() + aw * ah * 4));
const tiles = new Uint8Array(cols * rows * tile * tile * 4);
for (let r = 0; r < rows; r++)
  for (let c = 0; c < cols; c++)
    for (let y = 0; y < tile; y++)
      for (let x = 0; x < tile; x++) {
        const si = ((r * cellPx + pad + y) * aw + c * cellPx + pad + x) * 4;
        const di = (((r * cols + c) * tile + y) * tile + x) * 4;
        tiles.set(src.subarray(si, si + 4), di);
      }

const gn = w.vx_glow_n();
const gsrc = new Float32Array(w.memory.buffer.slice(w.vx_glow(), w.vx_glow() + gn * 16));
const glow = [];
for (let i = 0; i < gn; i++) {
  const g = [gsrc[i * 4], gsrc[i * 4 + 1], gsrc[i * 4 + 2]];
  const t = appear.get(g.map(Math.floor).join(","));
  glow.push([+(g[0] - lo[0]).toFixed(3), +(g[1] - lo[1]).toFixed(3), +(g[2] - lo[2]).toFixed(3), gsrc[i * 4 + 3], t === undefined ? 0 : +t.toFixed(5)]);
}

const meta = {
  world: worldPath.split("/").slice(-2).join("/"),
  steps,
  origin: lo,
  scale: SCALE,
  region,
  focus,
  land: lbox,
  quads: nq,
  opaque: nOpaque,
  atlas: { cols, rows, tile },
  glow,
  spans: stepSpan,
  actions: world.steps.map((s) => s.action),
};
const metaBytes = Buffer.from(JSON.stringify(meta), "utf8");
const parts = [split16(planes(base, 3)), split16(planes(corner, 9)), split16(planes(uv0, 2)), planes(uvd, 6), tone, alpha, flags, ao, planes(sky, 4), planes(blk, 4), split16(tq), tiles];
const head = new Uint32Array([0x31545856, nq, nOpaque, metaBytes.length, tiles.length]);
const chunks = [Buffer.from(head.buffer), metaBytes, Buffer.alloc((4 - (metaBytes.length % 4)) % 4)];
for (const p of parts) {
  chunks.push(Buffer.from(p.buffer, p.byteOffset, p.byteLength));
  const padN = (4 - (p.byteLength % 4)) % 4;
  if (padN) chunks.push(Buffer.alloc(padN));
}
const raw = Buffer.concat(chunks);
const gz = zlib.gzipSync(raw, { level: 9 });
fs.writeFileSync(outPath, gz);
console.log(JSON.stringify({ steps, quads: nq, opaque: nOpaque, shownCells: shown.size, glow: gn, raw: raw.length, gz: gz.length, uvErr: +uvErr.toFixed(4), posErr: +posErr.toFixed(5), lo }));
if (process.env.VX_SIZES) console.log("meta", metaBytes.length, zlib.gzipSync(metaBytes).length);
if (process.env.VX_SIZES) parts.forEach((p, i) => console.log(i, p.byteLength, zlib.gzipSync(Buffer.from(p.buffer, p.byteOffset, p.byteLength), { level: 9 }).length));
