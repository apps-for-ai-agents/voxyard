const VS = `
attribute vec4 aP;
attribute vec2 aUv;
attribute vec4 aM;
attribute vec2 aL;
uniform mat4 uVP;
uniform mat4 uLVP;
uniform float uT;
uniform float uDrop;
uniform float uTime;
uniform float uMotion;
varying vec2 vUv;
varying vec4 vM;
varying vec3 vW;
varying vec3 vN;
varying vec4 vS;
varying vec2 vL;
varying float vA;
void main() {
  vec3 p = aP.xyz / 128.0;
  float ap = aP.w / 65535.0;
  if (ap > 0.0) {
    float k = (uT - ap) / uDrop;
    if (k < 0.0) {
      gl_Position = vec4(0.0, 0.0, -3.0, 1.0);
      vUv = vec2(0.0);
      vM = vec4(0.0);
      vW = vec3(0.0);
      vN = vec3(0.0, 1.0, 0.0);
      vS = vec4(0.0);
      vL = vec2(0.0);
      vA = 0.0;
      return;
    }
    float e = 1.0 - min(k, 1.0);
    p.y += e * e * e * 10.0;
  }
  float a = aM.z;
  float ni = mod(a, 8.0);
  float fl = floor(a / 8.0);
  float ax = floor(ni / 2.0);
  float sg = 1.0 - 2.0 * mod(ni, 2.0);
  vec3 N = vec3(ax < 0.5 ? sg : 0.0, abs(ax - 1.0) < 0.5 ? sg : 0.0, ax > 1.5 ? sg : 0.0);
  float water = mod(floor(fl / 2.0), 2.0);
  float leaf = mod(floor(fl / 4.0), 2.0);
  if (leaf > 0.5) p += vec3(sin(uTime * 1.6 + p.x * 0.9 + p.z * 0.37 + p.y * 0.5), 0.0, cos(uTime * 1.3 + p.z * 0.8 + p.y * 0.6)) * 0.03 * uMotion;
  if (water > 0.5 && N.y > 0.5) p.y += ((sin(uTime * 1.1 + p.x * 0.65 + p.z * 0.4) + sin(uTime * 0.83 - p.z * 0.9 + p.x * 0.31)) * 0.022 - 0.03) * uMotion;
  vUv = aUv / 512.0;
  vM = vec4(aM.x / 255.0 * 1.0526, aM.y / 255.0, fl, aM.w / 3.0);
  vL = aL / 60.0;
  vW = p;
  vN = N;
  vS = uLVP * vec4(p + N * 0.06, 1.0);
  vA = ap > 0.0 ? 1.0 : 0.0;
  gl_Position = uVP * vec4(p, 1.0);
}
`;

const FS = (hp, taps) => `
precision ${hp ? "highp" : "mediump"} float;
uniform sampler2D uTex;
uniform sampler2D uShadow;
uniform vec3 uSun;
uniform vec3 uSunCol;
uniform vec3 uAmbUp;
uniform vec3 uAmbDn;
uniform vec3 uTorch;
uniform vec3 uZen;
uniform vec3 uHor;
uniform vec3 uEye;
uniform float uExpo;
uniform float uPass;
uniform float uCut;
uniform float uShadowOn;
uniform vec2 uShT;
uniform float uBias;
uniform float uFloor;
uniform vec3 uRing;
uniform vec2 uFade;
varying vec2 vUv;
varying vec4 vM;
varying vec3 vW;
varying vec3 vN;
varying vec4 vS;
varying vec2 vL;
varying float vA;
vec3 skyCol(vec3 d) {
  float y = clamp(d.y, -1.0, 1.0);
  vec3 c = mix(uHor, uZen, pow(abs(y), 0.6));
  float mu = max(dot(d, uSun), 0.0);
  return c + uSunCol * (0.05 * pow(mu, 4.0) + 0.2 * pow(mu, 40.0));
}
vec3 tone(vec3 x) {
  x *= uExpo;
  vec3 a = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
  return pow(clamp(a, 0.0, 1.0), vec3(0.4545));
}
float unpackD(vec4 c) {
  return dot(c, vec4(1.0, 1.0 / 255.0, 1.0 / 65025.0, 1.0 / 16581375.0));
}
float sunVis() {
  if (uShadowOn < 0.5) return 1.0;
  vec3 a = vS.xyz * 0.5 + 0.5;
  if (a.x < 0.002 || a.x > 0.998 || a.y < 0.002 || a.y > 0.998 || a.z > 0.999) return 1.0;
  float s = 0.0;
  for (int i = 0; i < ${taps}; i++) {
    float fi = float(i);
    float an = fi * 2.39996 + 0.6;
    float r = sqrt((fi + 0.5) / ${taps}.0) * 1.5;
    vec2 o = vec2(cos(an), sin(an)) * r * uShT;
    s += step(a.z - uBias, unpackD(texture2D(uShadow, a.xy + o)));
  }
  return s / ${taps}.0;
}
void main() {
  vec4 t = texture2D(uTex, vUv);
  float a = t.a * vM.y;
  if (a < uCut) discard;
  vec3 srgb = t.rgb * vM.x;
  vec3 alb = pow(srgb, vec3(2.2));
  float edge = 1.0 - smoothstep(uFade.x * uRing.z, uFade.y * uRing.z, length(vW.xz - uRing.xy));
  edge *= smoothstep(uFloor - 6.0, uFloor + 3.0, vW.y);
  if (edge < 0.004) discard;
  if (!gl_FrontFacing) {
    if (vA < 0.5) discard;
    gl_FragColor = vec4(tone(alb * (uAmbUp * 0.5 + uSunCol * 0.08)) * edge, edge);
    return;
  }
  float fl = vM.z;
  float emit = mod(fl, 2.0);
  float water = mod(floor(fl / 2.0), 2.0);
  float leaf = mod(floor(fl / 4.0), 2.0);
  vec3 N = vN;
  float aoc = 0.22 + 0.78 * vM.w;
  float sk = clamp(vL.x, 0.0, 1.0);
  float bl = clamp(vL.y, 0.0, 1.0);
  float ndl = dot(N, uSun);
  float vis = ndl > 0.0 ? sunVis() * smoothstep(0.03, 0.3, sk) : 0.0;
  vec3 direct = uSunCol * max(ndl, 0.0) * vis;
  vec3 amb = mix(uAmbDn, uAmbUp, N.y * 0.5 + 0.5) * (0.035 + 0.965 * sk * sk) * aoc;
  vec3 tl = uTorch * bl * bl * bl * (0.45 + 0.55 * aoc);
  vec3 col = alb * (direct + amb + tl);
  col *= N.y > 0.5 ? 1.0 : (N.y < -0.5 ? 0.6 : (abs(N.x) > 0.5 ? 0.72 : 0.85));
  if (leaf > 0.5) col += alb * uSunCol * 0.2 * max(-ndl, 0.0) * smoothstep(0.4, 0.9, sk);
  if (emit > 0.5) col += alb * 3.4 * smoothstep(0.3, 0.7, dot(srgb, vec3(0.3, 0.55, 0.15)));
  float alpha = 1.0;
  vec3 V = normalize(uEye - vW);
  if (uPass > 0.5) {
    alpha = a;
    if (water > 0.5) {
      vec3 wn = N;
      if (N.y > 0.5) wn = normalize(vec3(sin(vW.x * 0.9 + vW.z * 0.3) * 0.05, 1.0, cos(vW.z * 0.8 - vW.x * 0.2) * 0.05));
      float fr = 0.03 + 0.97 * pow(1.0 - max(dot(wn, V), 0.0), 5.0);
      vec3 R = reflect(-V, wn);
      R.y = abs(R.y);
      vec3 refl = skyCol(R) + uSunCol * pow(max(dot(R, uSun), 0.0), 300.0) * 4.0 * vis;
      vec3 body = alb * vec3(0.5, 0.72, 0.8) * (direct * 0.55 + amb + tl);
      col = mix(body, refl, fr);
      alpha = mix(0.7, 0.97, fr);
    } else {
      float fr = 0.04 + 0.96 * pow(1.0 - max(dot(N, V), 0.0), 5.0);
      col = mix(col, skyCol(reflect(-V, N)) * 0.9, fr * 0.6);
      alpha = clamp(max(a, fr * 0.55), 0.0, 1.0);
    }
  }
  alpha *= edge;
  gl_FragColor = vec4(tone(col) * alpha, alpha);
}
`;

const VS_SHADOW = `
attribute vec4 aP;
attribute vec2 aUv;
uniform mat4 uLVP;
uniform float uT;
uniform float uDrop;
varying vec2 vUv;
void main() {
  vec3 p = aP.xyz / 128.0;
  float ap = aP.w / 65535.0;
  if (ap > 0.0) {
    float k = (uT - ap) / uDrop;
    if (k < 0.0) {
      gl_Position = vec4(0.0, 0.0, -3.0, 1.0);
      vUv = vec2(0.0);
      return;
    }
    float e = 1.0 - min(k, 1.0);
    p.y += e * e * e * 10.0;
  }
  vUv = aUv / 512.0;
  gl_Position = uLVP * vec4(p, 1.0);
}
`;

const FS_SHADOW = (hp) => `
precision ${hp ? "highp" : "mediump"} float;
uniform sampler2D uTex;
varying vec2 vUv;
void main() {
  if (texture2D(uTex, vUv).a < 0.5) discard;
  vec4 e = fract(gl_FragCoord.z * vec4(1.0, 255.0, 65025.0, 16581375.0));
  e -= e.yzww * vec4(1.0 / 255.0, 1.0 / 255.0, 1.0 / 255.0, 0.0);
  gl_FragColor = e;
}
`;

const VS_GLOW = `
attribute vec4 aG;
attribute vec3 aQ;
uniform mat4 uVP;
uniform vec3 uRight;
uniform vec3 uUp;
uniform float uTime;
uniform float uT;
varying vec2 vQ;
varying float vK;
void main() {
  float on = step(aG.w, uT);
  float fl = 0.92 + 0.08 * sin(uTime * 9.0 + aG.x * 3.1 + aG.z * 1.7) * sin(uTime * 5.3 + aG.y);
  vQ = aQ.xy;
  vK = fl * on;
  gl_Position = uVP * vec4(aG.xyz + (uRight * aQ.x + uUp * aQ.y) * aQ.z * fl * on, 1.0);
}
`;

const FS_GLOW = `
precision mediump float;
uniform float uK;
varying vec2 vQ;
varying float vK;
void main() {
  float r2 = dot(vQ, vQ);
  float g = exp(-r2 * 5.0) * 0.55 + exp(-r2 * 28.0) * 0.6;
  gl_FragColor = vec4(vec3(1.0, 0.62, 0.28) * g * uK * vK, 0.0);
}
`;

const VS_MARK = `
attribute vec3 aPos;
attribute vec2 aE;
uniform mat4 uVP;
varying vec2 vE;
void main() { vE = aE; gl_Position = uVP * vec4(aPos, 1.0); }
`;

const FS_MARK = `
precision mediump float;
uniform float uA;
uniform float uPulse;
uniform vec3 uC;
varying vec2 vE;
void main() {
  float e = min(min(vE.x, 1.0 - vE.x), min(vE.y, 1.0 - vE.y));
  float edge = 1.0 - smoothstep(0.03, 0.07, e);
  float a = ((0.16 + 0.1 * uPulse) + edge * 0.85) * uA;
  vec3 c = mix(uC, vec3(1.0, 0.95, 0.92), edge * 0.3 * uPulse);
  gl_FragColor = vec4(c * a, a);
}
`;

const lin = (hex, k) => [(hex >> 16) & 255, (hex >> 8) & 255, hex & 255].map((v) => Math.pow(v / 255, 2.2) * k);
const rad = (d) => (d * Math.PI) / 180;

const LOOK = {
  zen: lin(0x0d1424, 1),
  hor: lin(0x3a3442, 1),
  sun: [1.0 * 2.5, 0.8 * 2.5, 0.58 * 2.5],
  ambUp: lin(0x7088bd, 0.8),
  ambDn: lin(0x6b5a48, 0.45),
  torch: [1.0 * 3.2, 0.6 * 3.2, 0.27 * 3.2],
  expo: 1.08,
  sunEl: 31,
  sunAz: 78,
};

function lookAt(e, c, up) {
  let f = [c[0] - e[0], c[1] - e[1], c[2] - e[2]];
  const fl = Math.hypot(f[0], f[1], f[2]) || 1;
  f = f.map((v) => v / fl);
  let s = [f[1] * up[2] - f[2] * up[1], f[2] * up[0] - f[0] * up[2], f[0] * up[1] - f[1] * up[0]];
  const sl = Math.hypot(s[0], s[1], s[2]) || 1;
  s = s.map((v) => v / sl);
  const u = [s[1] * f[2] - s[2] * f[1], s[2] * f[0] - s[0] * f[2], s[0] * f[1] - s[1] * f[0]];
  return new Float32Array([s[0], u[0], -f[0], 0, s[1], u[1], -f[1], 0, s[2], u[2], -f[2], 0, -(s[0] * e[0] + s[1] * e[1] + s[2] * e[2]), -(u[0] * e[0] + u[1] * e[1] + u[2] * e[2]), f[0] * e[0] + f[1] * e[1] + f[2] * e[2], 1]);
}

function mul(a, b) {
  const o = new Float32Array(16);
  for (let c = 0; c < 4; c++)
    for (let r = 0; r < 4; r++) {
      let s = 0;
      for (let k = 0; k < 4; k++) s += a[k * 4 + r] * b[c * 4 + k];
      o[c * 4 + r] = s;
    }
  return o;
}

function persp(fov, aspect, near, far, sx, sy) {
  const f = 1 / Math.tan(rad(fov) / 2);
  const P = new Float32Array(16);
  P[0] = f / aspect;
  P[5] = f;
  P[8] = sx;
  P[9] = sy;
  P[10] = (far + near) / (near - far);
  P[11] = -1;
  P[14] = (2 * far * near) / (near - far);
  return P;
}

function ortho(box, L) {
  const c = [(box[0] + box[3]) / 2, (box[1] + box[4]) / 2, (box[2] + box[5]) / 2];
  const V = lookAt([c[0] + L[0] * 300, c[1] + L[1] * 300, c[2] + L[2] * 300], c, [0, 1, 0]);
  let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity, z0 = Infinity, z1 = -Infinity;
  for (let i = 0; i < 8; i++) {
    const p = [i & 1 ? box[3] : box[0], i & 2 ? box[4] : box[1], i & 4 ? box[5] : box[2]];
    const x = V[0] * p[0] + V[4] * p[1] + V[8] * p[2] + V[12];
    const y = V[1] * p[0] + V[5] * p[1] + V[9] * p[2] + V[13];
    const z = V[2] * p[0] + V[6] * p[1] + V[10] * p[2] + V[14];
    x0 = Math.min(x0, x);
    x1 = Math.max(x1, x);
    y0 = Math.min(y0, y);
    y1 = Math.max(y1, y);
    z0 = Math.min(z0, z);
    z1 = Math.max(z1, z);
  }
  const n = -z1 - 20;
  const f = -z0 + 2;
  const P = new Float32Array(16);
  P[0] = 2 / (x1 - x0);
  P[5] = 2 / (y1 - y0);
  P[10] = -2 / (f - n);
  P[12] = -(x1 + x0) / (x1 - x0);
  P[13] = -(y1 + y0) / (y1 - y0);
  P[14] = -(f + n) / (f - n);
  P[15] = 1;
  return { m: mul(P, V), range: f - n, span: Math.max(x1 - x0, y1 - y0) };
}

export async function fetchWorld(url) {
  const r = await fetch(url);
  if (!r.ok) throw new Error(url + " " + r.status);
  let bytes = new Uint8Array(await r.arrayBuffer());
  if (bytes[0] === 0x1f && bytes[1] === 0x8b) {
    const s = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip"));
    bytes = new Uint8Array(await new Response(s).arrayBuffer());
  }
  return decode(bytes);
}

export function decode(bytes) {
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (dv.getUint32(0, true) !== 0x31545856) throw new Error("not a voxyard export");
  const nq = dv.getUint32(4, true);
  const nOpaque = dv.getUint32(8, true);
  const metaLen = dv.getUint32(12, true);
  const tilesLen = dv.getUint32(16, true);
  const meta = JSON.parse(new TextDecoder().decode(bytes.subarray(20, 20 + metaLen)));
  let off = 20 + metaLen;
  off += (4 - (off % 4)) % 4;
  const take = (n) => {
    const s = bytes.subarray(off, off + n);
    off += n + ((4 - (n % 4)) % 4);
    return s;
  };
  const u16 = (n) => {
    const s = take(n * 2);
    const o = new Uint16Array(n);
    for (let i = 0; i < n; i++) o[i] = s[i] | (s[n + i] << 8);
    return o;
  };
  const base = u16(nq * 3);
  const corner = u16(nq * 9);
  const uv0 = u16(nq * 2);
  const uvd = take(nq * 6);
  const tone = take(nq);
  const alpha = take(nq);
  const flags = take(nq);
  const ao = take(nq);
  const sky = take(nq * 4);
  const blk = take(nq * 4);
  const tq = u16(nq);
  const tiles = take(tilesLen);
  const s16 = (v) => (v << 16) >> 16;
  const s8 = (v) => (v << 24) >> 24;
  const vb = new ArrayBuffer(nq * 4 * 20);
  const V16 = new Uint16Array(vb);
  const V8 = new Uint8Array(vb);
  const centers = new Float32Array(nq * 3);
  const prev = [0, 0, 0];
  let t = 0;
  for (let i = 0; i < nq; i++) {
    t = (t + tq[i]) & 0xffff;
    const c0 = [0, 0, 0];
    for (let a = 0; a < 3; a++) {
      c0[a] = (prev[a] + s16(base[a * nq + i])) & 0xffff;
      prev[a] = c0[a];
    }
    const s0 = sky[i];
    const b0 = blk[i];
    for (let k = 0; k < 4; k++) {
      const v = i * 4 + k;
      const w = v * 10;
      for (let a = 0; a < 3; a++) {
        const p = k === 0 ? c0[a] : c0[a] + s16(corner[((k - 1) * 3 + a) * nq + i]);
        V16[w + a] = p;
        centers[i * 3 + a] += p / 512;
      }
      V16[w + 3] = t;
      for (let a = 0; a < 2; a++) V16[w + 4 + a] = k === 0 ? uv0[a * nq + i] : uv0[a * nq + i] + s8(uvd[((k - 1) * 2 + a) * nq + i]);
      const b = v * 20;
      V8[b + 12] = tone[i];
      V8[b + 13] = alpha[i];
      V8[b + 14] = flags[i];
      V8[b + 15] = (ao[i] >> (k * 2)) & 3;
      V8[b + 16] = k === 0 ? s0 : (s0 + sky[k * nq + i]) & 0xff;
      V8[b + 17] = k === 0 ? b0 : (b0 + blk[k * nq + i]) & 0xff;
    }
  }
  return { meta, nq, nOpaque, vb, centers, tiles };
}

function atlasPixels(tiles, cols, rows, tile) {
  const cell = tile * 2;
  const pad = tile / 2;
  const W = cols * cell;
  const H = rows * cell;
  const out = new Uint8Array(W * H * 4);
  for (let r = 0; r < rows; r++)
    for (let c = 0; c < cols; c++) {
      const ti = r * cols + c;
      for (let y = 0; y < cell; y++) {
        const ty = (((y - pad) % tile) + tile) % tile;
        for (let x = 0; x < cell; x++) {
          const tx = (((x - pad) % tile) + tile) % tile;
          const si = ((ti * tile + ty) * tile + tx) * 4;
          const di = ((r * cell + y) * W + c * cell + x) * 4;
          out[di] = tiles[si];
          out[di + 1] = tiles[si + 1];
          out[di + 2] = tiles[si + 2];
          out[di + 3] = tiles[si + 3];
        }
      }
    }
  return { W, H, out };
}

export function mountTown(canvas, data, opts = {}) {
  const small = Math.min(screen.width || 9999, screen.height || 9999) < 700 || matchMedia("(pointer: coarse)").matches;
  const attrs = { antialias: !small || (window.devicePixelRatio || 1) < 2, alpha: true, premultipliedAlpha: true, depth: true, stencil: false, powerPreference: small ? "default" : "high-performance", preserveDrawingBuffer: !!opts.preserve };
  const gl = canvas.getContext("webgl2", attrs) || canvas.getContext("webgl", attrs);
  if (!gl) throw new Error("no webgl");
  const isGL2 = typeof WebGL2RenderingContext !== "undefined" && gl instanceof WebGL2RenderingContext;
  if (!isGL2 && !gl.getExtension("OES_element_index_uint")) throw new Error("no 32-bit indices");
  const hpf = gl.getShaderPrecisionFormat(gl.FRAGMENT_SHADER, gl.HIGH_FLOAT);
  const hp = !!(hpf && hpf.precision > 0);
  const aniso = gl.getExtension("EXT_texture_filter_anisotropic");
  const quality = opts.quality || (small ? "low" : "high");
  const Q = quality === "high" ? { shadow: 2048, taps: 10, dpr: 2 } : { shadow: 1024, taps: 4, dpr: 1.6 };
  if (opts.shadows === false) Q.shadow = 0;

  const { meta, nq, nOpaque, vb, centers, tiles } = data;
  const lb = meta.land;
  const o = meta.origin;
  const land = [lb[0] - o[0], lb[1] - o[1], lb[2] - o[2], lb[3] - o[0] + 1, lb[4] - o[1] + 1, lb[5] - o[2] + 1];
  const fc = meta.focus.map((v, i) => v - o[i % 3]);
  const floorY = land[1];

  function shader(type, src) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s) || "shader");
    return s;
  }
  function program(vs, fs, attribs) {
    const p = gl.createProgram();
    gl.attachShader(p, shader(gl.VERTEX_SHADER, vs));
    gl.attachShader(p, shader(gl.FRAGMENT_SHADER, fs));
    attribs.forEach((a, i) => gl.bindAttribLocation(p, i, a));
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p) || "link");
    const u = {};
    const n = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS);
    for (let i = 0; i < n; i++) {
      const info = gl.getActiveUniform(p, i);
      u[info.name] = gl.getUniformLocation(p, info.name);
    }
    return { p, u };
  }

  const prog = {
    main: program(VS, FS(hp, Q.taps), ["aP", "aUv", "aM", "aL"]),
    shadow: Q.shadow ? program(VS_SHADOW, FS_SHADOW(hp), ["aP", "aUv"]) : null,
    glow: program(VS_GLOW, FS_GLOW, ["aG", "aQ"]),
    mark: program(VS_MARK, FS_MARK, ["aPos", "aE"]),
  };

  const vbuf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, vbuf);
  gl.bufferData(gl.ARRAY_BUFFER, vb, gl.STATIC_DRAW);
  const idx = new Uint32Array(nq * 6);
  for (let i = 0; i < nq; i++) {
    const b = i * 4;
    idx.set([b, b + 1, b + 2, b, b + 2, b + 3], i * 6);
  }
  const ibuf = gl.createBuffer();
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibuf);
  gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, idx, gl.DYNAMIC_DRAW);
  const nTrans = nq - nOpaque;
  const transOrder = new Uint32Array(nTrans);
  for (let i = 0; i < nTrans; i++) transOrder[i] = nOpaque + i;
  const transIdx = new Uint32Array(nTrans * 6);
  let sortedYaw = null;

  const at = atlasPixels(tiles, meta.atlas.cols, meta.atlas.rows, meta.atlas.tile);
  const tex = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, tex);
  gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
  gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, at.W, at.H, 0, gl.RGBA, gl.UNSIGNED_BYTE, at.out);
  gl.generateMipmap(gl.TEXTURE_2D);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST_MIPMAP_LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  if (aniso) gl.texParameterf(gl.TEXTURE_2D, aniso.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(8, gl.getParameter(aniso.MAX_TEXTURE_MAX_ANISOTROPY_EXT)));

  const sunDir = (() => {
    const e = rad(LOOK.sunEl);
    const a = rad(LOOK.sunAz);
    return [Math.cos(e) * Math.sin(a), Math.sin(e), Math.cos(e) * Math.cos(a)];
  })();

  let shadow = null;
  if (Q.shadow) {
    const side = Math.min(Q.shadow, gl.getParameter(gl.MAX_TEXTURE_SIZE));
    const stex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, stex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, side, side, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    const rb = gl.createRenderbuffer();
    gl.bindRenderbuffer(gl.RENDERBUFFER, rb);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT16, side, side);
    const fbo = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, stex, 0);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, rb);
    const ok = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    if (ok) {
      const lm = ortho(land, sunDir);
      shadow = { tex: stex, fbo, side, m: lm.m, bias: (0.08 * lm.span) / side / lm.range + 0.03 / lm.range, dirtyT: -1 };
    }
  }

  const glowData = new Float32Array(meta.glow.length * 6 * 7);
  const corners = [-1, -1, 1, -1, 1, 1, -1, -1, 1, 1, -1, 1];
  meta.glow.forEach((g, i) => {
    const size = g[3] >= 15 ? 1.5 : 1.15;
    for (let k = 0; k < 6; k++) glowData.set([g[0], g[1], g[2], g[4] > 0 ? g[4] + 0.004 : 0, corners[k * 2], corners[k * 2 + 1], size], (i * 6 + k) * 7);
  });
  const gbuf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, gbuf);
  gl.bufferData(gl.ARRAY_BUFFER, glowData, gl.STATIC_DRAW);
  const mbuf = gl.createBuffer();
  let markCount = 0;
  let mark = null;

  const cam = { yaw: opts.yaw ?? 215, pitch: opts.pitch ?? 30, fov: opts.fov ?? 30, dist: 100, target: [0, 0, 0], shiftX: opts.shiftX ?? 0, shiftY: opts.shiftY ?? 0, zoom: opts.zoom ?? 1 };
  const state = { t: opts.build ?? 1.05, target: opts.build ?? 1.05, drop: 0.022, orbit: opts.orbit !== false, speed: opts.speed ?? 3.2, running: false, visible: true, raf: 0, last: 0, vel: 0, dragging: false, idleAt: 0, time: 0, frozen: null, dirty: true, born: performance.now() };
  let vp = null;
  let view = null;
  let eye = [0, 0, 0];

  const ring = [];
  const R = (land[3] - land[0]) / 2;
  const cx = (land[0] + land[3]) / 2;
  const cz = (land[2] + land[5]) / 2;
  const RF = R * (opts.frame ?? 0.6);
  const fade = opts.fade || [0.62, 0.97];
  for (let i = 0; i < 24; i++) {
    const a = (i / 24) * Math.PI * 2;
    ring.push([cx + Math.cos(a) * RF, land[1] + 6, cz + Math.sin(a) * RF]);
  }
  for (let i = 0; i < 8; i++) ring.push([i & 1 ? fc[3] : fc[0], i & 2 ? fc[4] + 2 : fc[1], i & 4 ? fc[5] : fc[2]]);
  cam.target = [cx, (land[1] + 4 + fc[4]) / 2 - 2, cz];

  function basis() {
    const y = rad(cam.yaw);
    const p = rad(cam.pitch);
    const d = [Math.cos(p) * Math.sin(y), Math.sin(p), Math.cos(p) * Math.cos(y)];
    const f = [-d[0], -d[1], -d[2]];
    const r = [Math.cos(y), 0, -Math.sin(y)];
    const u = [r[1] * f[2] - r[2] * f[1], r[2] * f[0] - r[0] * f[2], r[0] * f[1] - r[1] * f[0]];
    return { d, f, r, u };
  }

  function fit(aspect) {
    const { f, r, u } = basis();
    const ty = Math.tan(rad(cam.fov / 2));
    const tx = ty * aspect;
    const t = cam.target;
    const ok = (dist) => {
      const e = [t[0] - f[0] * dist, t[1] - f[1] * dist, t[2] - f[2] * dist];
      for (const p of ring) {
        const q = [p[0] - e[0], p[1] - e[1], p[2] - e[2]];
        const z = q[0] * f[0] + q[1] * f[1] + q[2] * f[2];
        if (z < 1) return false;
        if (Math.abs((q[0] * r[0] + q[1] * r[1] + q[2] * r[2]) / z) > tx * 0.97 || Math.abs((q[0] * u[0] + q[1] * u[1] + q[2] * u[2]) / z) > ty * 0.97) return false;
      }
      return true;
    };
    let lo = 10;
    let hi = 2000;
    for (let i = 0; i < 30; i++) {
      const m = (lo + hi) / 2;
      if (ok(m)) hi = m;
      else lo = m;
    }
    return hi;
  }

  let fitYaw = null;
  let fitAspect = 0;
  let baseDist = 100;
  function matrices() {
    const W = canvas.width;
    const H = canvas.height;
    const aspect = W / H;
    if (fitYaw === null || Math.abs(aspect - fitAspect) > 1e-3) {
      const keep = cam.yaw;
      let worst = 0;
      for (let y = 0; y < 360; y += 30) {
        cam.yaw = y;
        worst = Math.max(worst, fit(aspect));
      }
      cam.yaw = keep;
      baseDist = worst;
      fitAspect = aspect;
      fitYaw = keep;
    }
    cam.dist = baseDist / cam.zoom;
    const { d } = basis();
    const t = cam.target;
    eye = [t[0] + d[0] * cam.dist, t[1] + d[1] * cam.dist, t[2] + d[2] * cam.dist];
    view = lookAt(eye, t, [0, 1, 0]);
    const proj = persp(cam.fov, aspect, Math.max(1, cam.dist * 0.3), cam.dist + R * 3 + 60, cam.shiftX, cam.shiftY);
    vp = mul(proj, view);
  }

  function resize() {
    const dpr = Math.min(window.devicePixelRatio || 1, Q.dpr) * (state.scale || 1);
    const w = Math.max(1, Math.round(canvas.clientWidth * dpr));
    const h = Math.max(1, Math.round(canvas.clientHeight * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
      state.dirty = true;
    }
  }

  function bindMesh() {
    gl.bindBuffer(gl.ARRAY_BUFFER, vbuf);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibuf);
    gl.enableVertexAttribArray(0);
    gl.enableVertexAttribArray(1);
    gl.enableVertexAttribArray(2);
    gl.enableVertexAttribArray(3);
    gl.vertexAttribPointer(0, 4, gl.UNSIGNED_SHORT, false, 20, 0);
    gl.vertexAttribPointer(1, 2, gl.UNSIGNED_SHORT, false, 20, 8);
    gl.vertexAttribPointer(2, 4, gl.UNSIGNED_BYTE, false, 20, 12);
    gl.vertexAttribPointer(3, 2, gl.UNSIGNED_BYTE, false, 20, 16);
  }

  function attribs(n) {
    for (let i = 0; i < 4; i++) {
      if (i < n) gl.enableVertexAttribArray(i);
      else gl.disableVertexAttribArray(i);
    }
  }

  function sortTrans() {
    if (!nTrans) return;
    if (sortedYaw !== null && Math.abs(((cam.yaw - sortedYaw + 540) % 360) - 180) < 6 && !state.dirtySort) return;
    sortedYaw = cam.yaw;
    state.dirtySort = false;
    const key = new Float32Array(nTrans);
    for (let i = 0; i < nTrans; i++) {
      const q = nOpaque + i;
      const dx = centers[q * 3] - eye[0];
      const dy = centers[q * 3 + 1] - eye[1];
      const dz = centers[q * 3 + 2] - eye[2];
      key[i] = dx * dx + dy * dy + dz * dz;
    }
    const ord = Array.from(transOrder.keys()).sort((a, b) => key[b] - key[a]);
    for (let i = 0; i < nTrans; i++) {
      const b = (nOpaque + ord[i]) * 4;
      transIdx.set([b, b + 1, b + 2, b, b + 2, b + 3], i * 6);
    }
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibuf);
    gl.bufferSubData(gl.ELEMENT_ARRAY_BUFFER, nOpaque * 6 * 4, transIdx);
  }

  function renderShadow() {
    if (!shadow || shadow.dirtyT === state.t) return;
    shadow.dirtyT = state.t;
    const p = prog.shadow;
    gl.bindFramebuffer(gl.FRAMEBUFFER, shadow.fbo);
    gl.viewport(0, 0, shadow.side, shadow.side);
    gl.clearColor(1, 1, 1, 1);
    gl.disable(gl.BLEND);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.depthMask(true);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.disable(gl.CULL_FACE);
    gl.useProgram(p.p);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.uniform1i(p.u.uTex, 0);
    gl.uniformMatrix4fv(p.u.uLVP, false, shadow.m);
    gl.uniform1f(p.u.uT, state.t);
    gl.uniform1f(p.u.uDrop, state.drop);
    bindMesh();
    attribs(2);
    gl.drawElements(gl.TRIANGLES, nOpaque * 6, gl.UNSIGNED_INT, 0);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  }

  function draw() {
    resize();
    matrices();
    renderShadow();
    const time = state.frozen !== null ? state.frozen : state.time;
    const building = state.t < 1 + state.drop;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.depthMask(true);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.disable(gl.BLEND);
    if (building) gl.disable(gl.CULL_FACE);
    else {
      gl.enable(gl.CULL_FACE);
      gl.cullFace(gl.BACK);
      gl.frontFace(gl.CCW);
    }
    const m = prog.main;
    const u = m.u;
    gl.useProgram(m.p);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, shadow ? shadow.tex : tex);
    gl.uniform1i(u.uTex, 0);
    gl.uniform1i(u.uShadow, 1);
    gl.uniformMatrix4fv(u.uVP, false, vp);
    gl.uniformMatrix4fv(u.uLVP, false, shadow ? shadow.m : vp);
    gl.uniform1f(u.uShadowOn, shadow ? 1 : 0);
    gl.uniform2f(u.uShT, shadow ? 1 / shadow.side : 0, shadow ? 1 / shadow.side : 0);
    gl.uniform1f(u.uBias, shadow ? shadow.bias : 0);
    gl.uniform1f(u.uT, state.t);
    gl.uniform1f(u.uDrop, state.drop);
    gl.uniform1f(u.uTime, time);
    gl.uniform1f(u.uMotion, opts.still ? 0 : 1);
    gl.uniform3fv(u.uSun, sunDir);
    gl.uniform3fv(u.uSunCol, LOOK.sun);
    gl.uniform3fv(u.uAmbUp, LOOK.ambUp);
    gl.uniform3fv(u.uAmbDn, LOOK.ambDn);
    gl.uniform3fv(u.uTorch, LOOK.torch);
    gl.uniform3fv(u.uZen, LOOK.zen);
    gl.uniform3fv(u.uHor, LOOK.hor);
    gl.uniform3fv(u.uEye, eye);
    gl.uniform1f(u.uExpo, LOOK.expo);
    gl.uniform1f(u.uFloor, floorY + 3);
    gl.uniform3f(u.uRing, cx, cz, R);
    gl.uniform2f(u.uFade, fade[0], fade[1]);
    gl.uniform1f(u.uPass, 0);
    gl.uniform1f(u.uCut, 0.5);
    bindMesh();
    gl.drawElements(gl.TRIANGLES, nOpaque * 6, gl.UNSIGNED_INT, 0);
    if (nTrans) {
      sortTrans();
      bindMesh();
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      gl.depthMask(false);
      gl.uniform1f(u.uPass, 1);
      gl.uniform1f(u.uCut, 0.004);
      gl.drawElements(gl.TRIANGLES, nTrans * 6, gl.UNSIGNED_INT, nOpaque * 6 * 4);
    }
    gl.disable(gl.CULL_FACE);
    gl.enable(gl.BLEND);
    gl.depthMask(false);
    if (meta.glow.length) {
      const g = prog.glow;
      const { r, u: up } = basis();
      gl.useProgram(g.p);
      gl.uniformMatrix4fv(g.u.uVP, false, vp);
      gl.uniform3fv(g.u.uRight, r);
      gl.uniform3fv(g.u.uUp, up);
      gl.uniform1f(g.u.uTime, time);
      gl.uniform1f(g.u.uT, state.t);
      gl.uniform1f(g.u.uK, 0.7);
      gl.blendFunc(gl.ONE, gl.ONE);
      gl.bindBuffer(gl.ARRAY_BUFFER, gbuf);
      attribs(2);
      gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 28, 0);
      gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 28, 16);
      gl.drawArrays(gl.TRIANGLES, 0, meta.glow.length * 6);
    }
    if (markCount && mark) {
      const k = prog.mark;
      gl.useProgram(k.p);
      gl.uniformMatrix4fv(k.u.uVP, false, vp);
      gl.uniform1f(k.u.uPulse, 0.5 + 0.5 * Math.sin(time * 3.2));
      gl.uniform3fv(k.u.uC, mark.color);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      gl.bindBuffer(gl.ARRAY_BUFFER, mbuf);
      attribs(2);
      gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 20, 0);
      gl.vertexAttribPointer(1, 2, gl.FLOAT, false, 20, 12);
      gl.depthFunc(gl.GREATER);
      gl.uniform1f(k.u.uA, 0.45 * mark.a);
      gl.drawArrays(gl.TRIANGLES, 0, markCount);
      gl.depthFunc(gl.LEQUAL);
      gl.uniform1f(k.u.uA, mark.a);
      gl.drawArrays(gl.TRIANGLES, 0, markCount);
    }
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    state.dirty = false;
    if (opts.onFrame) opts.onFrame(api);
  }

  function setMarker(box, color) {
    if (!box) {
      mark = null;
      markCount = 0;
      state.dirty = true;
      return;
    }
    const a = [box[0] - o[0] - 0.04, box[1] - o[1] - 0.04, box[2] - o[2] - 0.04];
    const b = [box[3] - o[0] + 1.04, box[4] - o[1] + 1.04, box[5] - o[2] + 1.04];
    const P = (x, y, z) => [x ? b[0] : a[0], y ? b[1] : a[1], z ? b[2] : a[2]];
    const faces = [
      [P(1, 0, 0), P(1, 0, 1), P(1, 1, 1), P(1, 1, 0)],
      [P(0, 0, 1), P(0, 0, 0), P(0, 1, 0), P(0, 1, 1)],
      [P(0, 1, 0), P(1, 1, 0), P(1, 1, 1), P(0, 1, 1)],
      [P(0, 0, 1), P(1, 0, 1), P(1, 0, 0), P(0, 0, 0)],
      [P(0, 0, 1), P(0, 1, 1), P(1, 1, 1), P(1, 0, 1)],
      [P(1, 0, 0), P(1, 1, 0), P(0, 1, 0), P(0, 0, 0)],
    ];
    const e = [[0, 0], [1, 0], [1, 1], [0, 1]];
    const out = [];
    for (const f of faces) for (const k of [0, 1, 2, 0, 2, 3]) out.push(...f[k], ...e[k]);
    gl.bindBuffer(gl.ARRAY_BUFFER, mbuf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(out), gl.DYNAMIC_DRAW);
    markCount = out.length / 5;
    mark = { color: color || [0.94, 0.3, 0.27], a: 1, center: [(a[0] + b[0]) / 2, b[1], (a[2] + b[2]) / 2] };
    state.dirty = true;
  }

  function project(p) {
    if (!vp) return null;
    const q = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
    const x = vp[0] * q[0] + vp[4] * q[1] + vp[8] * q[2] + vp[12];
    const y = vp[1] * q[0] + vp[5] * q[1] + vp[9] * q[2] + vp[13];
    const w = vp[3] * q[0] + vp[7] * q[1] + vp[11] * q[2] + vp[15];
    if (w <= 0.01) return null;
    return [((x / w) * 0.5 + 0.5) * canvas.clientWidth, (0.5 - (y / w) * 0.5) * canvas.clientHeight];
  }

  let frames = 0;
  let fpsT0 = 0;
  function adapt(now) {
    frames++;
    if (!fpsT0) fpsT0 = now;
    const el = now - fpsT0;
    if (el < 1500) return;
    api.fps = (frames * 1000) / el;
    frames = 0;
    fpsT0 = now;
    if (api.fps < 40 && now - state.born > 4000) state.slow = (state.slow || 0) + 1;
    else state.slow = 0;
    if (state.slow >= 2 && (state.scale || 1) > 0.6) {
      state.scale = Math.max(0.6, (state.scale || 1) * 0.85);
      state.slow = 0;
    } else if (api.fps > 58 && (state.scale || 1) < 1) state.scale = Math.min(1, (state.scale || 1) * 1.08);
  }

  function tick(now) {
    state.raf = 0;
    if (!state.visible || document.hidden) {
      state.running = false;
      return;
    }
    const dt = state.last ? Math.min(0.1, (now - state.last) / 1000) : 0;
    state.last = now;
    state.time += dt;
    let moving = false;
    if (state.dragging) moving = true;
    else if (Math.abs(state.vel) > 0.01) {
      cam.yaw += state.vel * dt;
      state.vel *= Math.exp(-dt * 3.2);
      moving = true;
    } else if (state.orbit && now > state.idleAt) {
      cam.yaw += state.speed * dt;
      moving = true;
    }
    if (Math.abs(state.target - state.t) > 1e-5) {
      const k = 1 - Math.exp(-dt * (state.follow || 5));
      state.t += (state.target - state.t) * k;
      if (Math.abs(state.target - state.t) < 1e-4) state.t = state.target;
      moving = true;
    }
    if (mark || meta.glow.length) moving = moving || !opts.still;
    if (moving || state.dirty) {
      draw();
      adapt(now);
    }
    if (moving) state.raf = requestAnimationFrame(tick);
    else {
      state.running = false;
      state.last = 0;
    }
  }

  function wake() {
    if (state.raf || !state.visible || document.hidden) return;
    state.running = true;
    state.raf = requestAnimationFrame(tick);
  }

  let px = 0;
  let py = 0;
  let pid = null;
  let lastMove = 0;
  canvas.addEventListener("pointerdown", (e) => {
    if (e.button !== undefined && e.button !== 0) return;
    pid = e.pointerId;
    px = e.clientX;
    py = e.clientY;
    state.dragging = e.pointerType === "mouse";
    state.pending = e.pointerType !== "mouse";
    state.vel = 0;
    if (state.dragging) {
      canvas.setPointerCapture(pid);
      canvas.classList.add("drag");
    }
    wake();
  });
  canvas.addEventListener("pointermove", (e) => {
    if (e.pointerId !== pid) return;
    const dx = e.clientX - px;
    const dy = e.clientY - py;
    if (state.pending) {
      if (Math.abs(dx) > 8 && Math.abs(dx) > Math.abs(dy) * 1.2) {
        state.pending = false;
        state.dragging = true;
        canvas.setPointerCapture(pid);
      } else if (Math.abs(dy) > 8) {
        state.pending = false;
        pid = null;
      }
      return;
    }
    if (!state.dragging) return;
    px = e.clientX;
    py = e.clientY;
    const now = performance.now();
    const k = 0.32;
    cam.yaw -= dx * k;
    cam.pitch = Math.max(14, Math.min(58, cam.pitch + dy * 0.18));
    const dtm = Math.max(8, now - lastMove);
    state.vel = (-dx * k * 1000) / dtm;
    state.vel = Math.max(-240, Math.min(240, state.vel));
    lastMove = now;
    state.dirty = true;
    wake();
    if (opts.onInteract) opts.onInteract();
  });
  const end = (e) => {
    if (e.pointerId !== pid) return;
    pid = null;
    if (performance.now() - lastMove > 90) state.vel = 0;
    state.dragging = false;
    state.pending = false;
    state.idleAt = performance.now() + 1800;
    canvas.classList.remove("drag");
    wake();
  };
  canvas.addEventListener("pointerup", end);
  canvas.addEventListener("pointercancel", end);
  canvas.addEventListener("keydown", (e) => {
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      cam.yaw += e.key === "ArrowLeft" ? 12 : -12;
      state.idleAt = performance.now() + 2500;
      state.dirty = true;
      wake();
      e.preventDefault();
    }
  });
  canvas.addEventListener("webglcontextlost", (e) => {
    e.preventDefault();
    if (opts.onLost) opts.onLost();
  });
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) wake();
  });

  const api = {
    fps: 0,
    gl,
    meta,
    cam,
    state,
    renderer: isGL2 ? "webgl2" : "webgl",
    quality,
    setBuild(t, instant) {
      state.target = t;
      if (instant) {
        state.t = t;
        state.dirty = true;
      }
      wake();
    },
    setFollow(k) {
      state.follow = k;
    },
    setOrbit(on) {
      state.orbit = !!on;
      wake();
    },
    setVisible(on) {
      state.visible = !!on;
      if (on) wake();
    },
    setMarker(box, color) {
      setMarker(box, color);
      wake();
    },
    setMarkerAlpha(a) {
      if (mark) mark.a = a;
      state.dirty = true;
      wake();
    },
    markerAnchor() {
      return mark ? project([mark.center[0] + o[0], mark.center[1] + o[1], mark.center[2] + o[2]]) : null;
    },
    project,
    draw() {
      draw();
    },
    freeze(t) {
      state.frozen = t === undefined || t === null ? null : t;
      state.dirty = true;
      wake();
    },
    bench(n = 120) {
      const px1 = new Uint8Array(4);
      draw();
      gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px1);
      const t0 = performance.now();
      for (let i = 0; i < n; i++) {
        cam.yaw += 0.5;
        draw();
      }
      gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px1);
      const ms = (performance.now() - t0) / n;
      return { msPerFrame: +ms.toFixed(2), fps: +(1000 / ms).toFixed(1), width: canvas.width, height: canvas.height, quads: nq, renderer: gl.getParameter(gl.RENDERER) };
    },
  };
  draw();
  wake();
  return api;
}
