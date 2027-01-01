(function () {
  "use strict";

  const params = new URLSearchParams(location.search);
  const has = (k) => params.has(k);
  const num = (k, d) => {
    const v = parseFloat(params.get(k));
    return Number.isFinite(v) ? v : d;
  };
  const flag = (k, d) => (has(k) ? !/^(0|false|no|off)$/i.test(params.get(k)) : d);

  const REPO = "https://github.com/apps-for-ai-agents/voxyard";
  const STRIDE = 24;
  const showUi = flag("ui", true);
  const showAgents = flag("agents", true);
  const landOn = flag("land", true);
  const automated = !!navigator.webdriver;

  const $ = (id) => document.getElementById(id);
  const canvas = $("gl");
  const ui = {
    info: $("info"),
    play: $("play"),
    playIcon: $("playicon"),
    playText: $("playtext"),
    slider: $("slider"),
    label: $("label"),
    orbit: $("orbit"),
    open: $("open"),
    file: $("file"),
    msg: $("msg"),
    check: $("check"),
    badge: $("badge"),
    ctext: $("ctext"),
    issues: $("issues"),
    tags: $("tags"),
    hint: $("hint"),
    repo: $("repo"),
  };
  if (!showUi) document.body.classList.add("noui");
  if (ui.repo) ui.repo.href = REPO + "#install";

  const api = {
    ready: false,
    steps: 0,
    step: 0,
    label: "",
    error: null,
    check: null,
    quality: "",
    renderer: "",
    seek,
    setYaw,
    setPitch,
    setZoom,
    setOrtho,
    fit: refit,
    frame,
    play,
    orbit,
    load: loadText,
    freeze,
    bench,
    stats: () => ({ fps: fpsNow, scale: renderScale, verts: counts.slice(), quality: api.quality, renderer: api.renderer, gl2: isGL2, canvas: [canvas.width, canvas.height] }),
  };
  window.voxyard = api;

  let wasm = null;
  let gl = null;
  let isGL2 = false;
  let highp = true;
  let Q = null;
  const prog = {};
  const bufs = [];
  const counts = [0, 0, 0, 0];
  let atlas = null;
  let noiseTex = null;
  let shadow = null;
  let skyBuf = null;
  let glowBuf = null;
  let glowCount = 0;
  let markBuf = null;
  let markCount = 0;
  let anisoExt = null;

  const cam = { yaw: num("yaw", 35), pitch: num("pitch", 26), dist: 40, fov: num("fov", 36), scale: 10, zoom: num("zoom", 1), target: [0, 0, 0], radius: 20, ortho: flag("ortho", false) };
  let focus = [0, 0, 0, 1, 1, 1];
  let region = [0, 0, 0, 1, 1, 1];
  let lbox = [0, 0, 0, 1, 1, 1];
  let landR = 0;
  let loaded = false;
  let playing = false;
  let orbiting = false;
  let drift = flag("drift", !automated);
  let lastTime = 0;
  let stepAcc = 0;
  let sortedEye = null;
  let worldName = "";
  let frozenT = has("t") ? num("t", 0) : null;
  let fpsNow = 0;
  let fpsFrames = 0;
  let fpsT0 = 0;
  let renderScale = 1;
  let adaptive = flag("adaptive", !automated);
  let slowWindows = 0;
  let interacted = false;
  let viewMat = null;
  let projMat = null;
  let vpMat = null;
  let skyInv = null;
  let checkIssues = [];
  let tagEls = [];
  let detailsOpen = false;

  const rad = (d) => (d * Math.PI) / 180;
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  const lin = (h, k) => [(h >> 16) & 255, (h >> 8) & 255, h & 255].map((v) => Math.pow(v / 255, 2.2) * (k === undefined ? 1 : k));
  const mul3 = (a, k) => [a[0] * k, a[1] * k, a[2] * k];

  const LOOK = {
    zen: lin(0x2c6cc4, 1.05),
    hor: lin(0xc3dbee, 1.1),
    gnd: lin(0xa7bac6, 0.95),
    sun: mul3([1.0, 0.9, 0.76], 2.9),
    ambUp: lin(0x9cbcf0, 0.85),
    ambDn: lin(0x9a8a70, 0.5),
    torch: mul3([1.0, 0.58, 0.24], 2.6),
    cloudLit: mul3([1.0, 0.99, 0.97], 1.55),
    cloudShade: lin(0x8f9db3, 1.0),
    expo: num("exposure", 1.0),
    sunEl: num("sunel", 41),
    sunAz: num("sunaz", 112),
  };
  const sunDir = (() => {
    const e = rad(LOOK.sunEl);
    const a = rad(LOOK.sunAz);
    return [Math.sin(a) * Math.cos(e), Math.sin(e), Math.cos(a) * Math.cos(e)];
  })();

  function message(html) {
    ui.msg.innerHTML = html || "";
    ui.msg.classList.toggle("on", !!html);
  }

  function fail(text) {
    api.error = String(text);
    if (!loaded) ui.info.textContent = "no world loaded";
    message(escapeHtml(String(text)) + (wasm && gl ? "<small>Drop a voxyard world save (.vxy) here, or use open.</small>" : ""));
  }

  function escapeHtml(s) {
    return String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  }

  function b64bytes(s) {
    const bin = atob(s);
    const out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out;
  }

  function readText(len) {
    const n = len === undefined ? wasm.vx_text_len() : len;
    const ptr = wasm.vx_text();
    return new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, ptr, n));
  }

  async function wasmBytes() {
    if (window.VOXYARD_WASM_B64) return b64bytes(window.VOXYARD_WASM_B64);
    if (location.protocol === "file:") throw new Error("This page needs a web server. Open dist/viewer.html instead, or run python3 -m http.server in this folder.");
    const r = await fetch("voxyard.wasm");
    if (!r.ok) throw new Error("voxyard.wasm not found (" + r.status + ")");
    return new Uint8Array(await r.arrayBuffer());
  }

  function pickQuality() {
    const q = params.get("quality");
    if (q === "low" || q === "high") return q;
    const small = Math.min(screen.width || 9999, screen.height || 9999) < 620;
    const coarse = window.matchMedia && matchMedia("(pointer: coarse)").matches;
    return small || coarse ? "low" : "high";
  }

  const COMMON = `
uniform vec3 uSun;
uniform vec3 uSunCol;
uniform vec3 uZen;
uniform vec3 uHor;
uniform vec3 uGnd;
uniform float uExpo;
vec3 skyCol(vec3 d) {
  float y = d.y;
  vec3 c = y >= 0.0 ? mix(uHor, uZen, pow(min(y, 1.0), 0.5)) : mix(uHor, uGnd, smoothstep(0.0, 0.3, -y));
  float mu = max(dot(d, uSun), 0.0);
  float hz = 1.0 - 0.75 * clamp(y, 0.0, 1.0);
  c += uSunCol * (0.07 * pow(mu, 3.0) + 0.16 * pow(mu, 20.0) + 0.25 * pow(mu, 180.0)) * hz;
  return c;
}
vec3 tone(vec3 x) {
  x *= uExpo;
  vec3 a = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
  return pow(clamp(a, 0.0, 1.0), vec3(0.4545));
}
`;

  const VS_MAIN = `
attribute vec3 aPos;
attribute vec2 aUv;
attribute vec4 aCol;
attribute vec4 aAux;
uniform mat4 uVP;
uniform mat4 uL0;
uniform mat4 uL1;
uniform float uTime;
uniform vec4 uAtl;
uniform vec4 uAtl2;
uniform float uMotion;
varying vec2 vUv;
varying vec4 vCol;
varying vec4 vAux;
varying vec3 vW;
varying vec3 vN;
varying vec4 vS0;
varying vec4 vS1;
vec2 atlasUv(vec2 uv) {
  vec2 px = uv * uAtl.xy;
  vec2 cr = floor(px / uAtl.z);
  vec2 loc = px - cr * uAtl.z - uAtl.w;
  return (cr * uAtl2.w + uAtl2.x + loc) / uAtl2.yz;
}
void main() {
  float a = floor(aAux.x * 255.0 + 0.5);
  float ni = mod(a, 8.0);
  float fl = floor(a / 8.0);
  float ax = floor(ni / 2.0);
  float sg = 1.0 - 2.0 * mod(ni, 2.0);
  vec3 N = vec3(ax < 0.5 ? sg : 0.0, abs(ax - 1.0) < 0.5 ? sg : 0.0, ax > 1.5 ? sg : 0.0);
  vec3 p = aPos;
  float water = mod(floor(fl / 2.0), 2.0);
  float leaf = mod(floor(fl / 4.0), 2.0);
  if (leaf > 0.5) {
    p += vec3(sin(uTime * 1.6 + p.x * 0.9 + p.z * 0.37 + p.y * 0.5), 0.0, cos(uTime * 1.3 + p.z * 0.8 + p.y * 0.6)) * 0.03 * uMotion;
  }
  if (water > 0.5 && N.y > 0.5) {
    p.y += ((sin(uTime * 1.1 + p.x * 0.65 + p.z * 0.4) + sin(uTime * 0.83 - p.z * 0.9 + p.x * 0.31)) * 0.022 - 0.03) * uMotion;
  }
  vUv = atlasUv(aUv);
  vCol = aCol;
  vAux = vec4(aAux.yzw, fl / 255.0);
  vW = p;
  vN = N;
  vS0 = uL0 * vec4(p + N * 0.045, 1.0);
  vS1 = uL1 * vec4(p + N * 0.14, 1.0);
  gl_Position = uVP * vec4(p, 1.0);
}
`;

  function fsMain() {
    return `
${highp ? "precision highp float;" : "precision mediump float;"}
${COMMON}
uniform sampler2D uTex;
uniform sampler2D uShadow;
uniform sampler2D uNoise;
uniform float uCut;
uniform float uPass;
uniform float uTime;
uniform vec4 uShT;
uniform vec2 uBias;
uniform vec3 uEye;
uniform vec3 uFwd;
uniform float uOrtho;
uniform mat4 uInv;
uniform vec2 uRes;
uniform vec3 uAmbUp;
uniform vec3 uAmbDn;
uniform vec3 uTorch;
uniform vec4 uFog;
uniform vec2 uCtr;
varying vec2 vUv;
varying vec4 vCol;
varying vec4 vAux;
varying vec3 vW;
varying vec3 vN;
varying vec4 vS0;
varying vec4 vS1;
float unpackD(vec4 c) {
  return dot(c, vec4(1.0, 1.0 / 255.0, 1.0 / 65025.0, 1.0 / 16581375.0));
}
float pcf(vec3 p, float ox, float bias) {
  float s = 0.0;
  for (int i = 0; i < ${Q.taps}; i++) {
    float fi = float(i);
    float an = fi * 2.39996 + 0.6;
    float r = sqrt((fi + 0.5) / ${Q.taps}.0) * ${Q.spread.toFixed(2)};
    vec2 o = vec2(cos(an), sin(an)) * r * uShT.xy;
    float d = unpackD(texture2D(uShadow, vec2(p.x * 0.5 + ox, p.y) + o));
    s += step(p.z - bias, d);
  }
  return s / ${Q.taps}.0;
}
float sunVis() {
  if (uShT.w < 0.5) return 1.0;
  vec3 a = vS0.xyz * 0.5 + 0.5;
  if (a.x > 0.01 && a.x < 0.99 && a.y > 0.01 && a.y < 0.99 && a.z < 0.999) return pcf(a, 0.0, uBias.x);
  vec3 b = vS1.xyz * 0.5 + 0.5;
  if (b.x > 0.004 && b.x < 0.996 && b.y > 0.004 && b.y < 0.996 && b.z < 0.999) return pcf(b, 0.5, uBias.y);
  return 1.0;
}
vec3 rayDir() {
  vec2 ndc = gl_FragCoord.xy / uRes * 2.0 - 1.0;
  vec4 w = uInv * vec4(ndc, 1.0, 1.0);
  return normalize(w.xyz / w.w);
}
void main() {
  vec4 t = texture2D(uTex, vUv);
  float a = t.a * vCol.a;
  if (a < uCut) discard;
  float fl = floor(vAux.w * 255.0 + 0.5);
  float emit = mod(fl, 2.0);
  float water = mod(floor(fl / 2.0), 2.0);
  float leaf = mod(floor(fl / 4.0), 2.0);
  vec3 N = normalize(vN);
  vec3 srgb = t.rgb * vCol.rgb * 1.0526;
  vec3 alb = pow(srgb, vec3(2.2));
  float ao = vAux.x;
  float sk = vAux.y;
  float bl = vAux.z;
  float aoc = 0.22 + 0.78 * ao;
  float ndl = dot(N, uSun);
  float vis = ndl > 0.0 ? sunVis() * smoothstep(0.03, 0.3, sk) : 0.0;
  vec3 direct = uSunCol * max(ndl, 0.0) * vis;
  vec3 amb = mix(uAmbDn, uAmbUp, N.y * 0.5 + 0.5) * (0.035 + 0.965 * sk * sk) * aoc;
  vec3 tl = uTorch * bl * bl * bl * (0.45 + 0.55 * aoc);
  vec3 col = alb * (direct + amb + tl);
  col *= N.y > 0.5 ? 1.0 : (N.y < -0.5 ? 0.6 : (abs(N.x) > 0.5 ? 0.72 : 0.85));
  if (leaf > 0.5) col += alb * uSunCol * 0.2 * max(-ndl, 0.0) * smoothstep(0.4, 0.9, sk);
  if (emit > 0.5) col += alb * 3.2 * smoothstep(0.3, 0.7, dot(srgb, vec3(0.3, 0.55, 0.15)));
  float alpha = 1.0;
  vec3 V = uOrtho > 0.5 ? -uFwd : normalize(uEye - vW);
  if (uPass > 0.5) {
    alpha = a;
    if (water > 0.5) {
      vec3 wn = N;
      if (N.y > 0.5) {
        vec2 q = vW.xz;
        vec2 g = (texture2D(uNoise, q * 0.037 + uTime * vec2(0.011, 0.007)).gb - 0.5) * 0.55 + (texture2D(uNoise, q * 0.11 - uTime * vec2(0.009, 0.015)).ga - 0.5) * 0.35;
        wn = normalize(vec3(g.x, 1.0, g.y));
      }
      float fr = 0.03 + 0.97 * pow(1.0 - max(dot(wn, V), 0.0), 5.0);
      vec3 R = reflect(-V, wn);
      R.y = abs(R.y);
      vec3 refl = skyCol(R) + uSunCol * pow(max(dot(R, uSun), 0.0), 350.0) * 5.0 * vis;
      vec3 body = alb * vec3(0.5, 0.72, 0.8) * (direct * 0.55 + amb + tl);
      col = mix(body, refl, fr);
      alpha = mix(0.66, 0.97, fr);
    } else {
      float fr = 0.04 + 0.96 * pow(1.0 - max(dot(N, V), 0.0), 5.0);
      col = mix(col, skyCol(reflect(-V, N)) * 0.9, fr * 0.6);
      alpha = clamp(max(a, fr * 0.55), 0.0, 1.0);
    }
  }
  vec3 wv = vW - uEye;
  float dist = uOrtho > 0.5 ? dot(wv, uFwd) : length(wv);
  float f = 1.0 - exp(-max(dist - uFog.x, 0.0) * uFog.y);
  f = max(f, smoothstep(uFog.z * 0.66, uFog.z * 0.97, length(vW.xz - uCtr)));
  col = mix(col, skyCol(rayDir()), clamp(f, 0.0, 1.0));
  gl_FragColor = vec4(tone(col), alpha);
}
`;
  }

  const VS_SKY = `
attribute vec2 aPos;
void main() { gl_Position = vec4(aPos, 0.9999, 1.0); }
`;

  function fsSky() {
    return `
${highp ? "precision highp float;" : "precision mediump float;"}
${COMMON}
uniform mat4 uInv;
uniform vec2 uRes;
uniform float uTime;
uniform sampler2D uNoise;
uniform vec3 uCloudA;
uniform vec3 uCloudB;
float fbm(vec2 p) {
  float s = 0.0;
  float w = 0.5;
  for (int i = 0; i < ${Q.cloudOct}; i++) {
    s += w * texture2D(uNoise, p).r;
    p = p * 2.07 + vec2(0.31, 0.17);
    w *= 0.5;
  }
  return s / (1.0 - w * 2.0 + 1e-4);
}
void main() {
  vec2 ndc = gl_FragCoord.xy / uRes * 2.0 - 1.0;
  vec4 w = uInv * vec4(ndc, 1.0, 1.0);
  vec3 d = normalize(w.xyz / w.w);
  vec3 c = skyCol(d);
  float mu = dot(d, uSun);
  c += uSunCol * 7.0 * smoothstep(0.99955, 0.99985, mu);
  if (d.y > 0.0) {
    vec2 cp = d.xz / (d.y + 0.07) * 0.11 + vec2(uTime * 0.0021, uTime * 0.0009);
    float n = fbm(cp);
    float cov = smoothstep(0.5, 0.78, n);
    float n2 = fbm(cp + uSun.xz * 0.012);
    float lit = clamp(0.62 + (n - n2) * 5.0, 0.0, 1.0);
    vec3 cc = mix(uCloudB, uCloudA, lit) + uSunCol * pow(max(mu, 0.0), 8.0) * 0.35;
    c = mix(c, cc, cov * smoothstep(0.0, 0.25, d.y) * 0.92);
  }
  gl_FragColor = vec4(tone(c), 1.0);
}
`;
  }

  const VS_SHADOW = `
attribute vec3 aPos;
attribute vec2 aUv;
uniform mat4 uLVP;
uniform vec4 uAtl;
uniform vec4 uAtl2;
varying vec2 vUv;
void main() {
  vec2 px = aUv * uAtl.xy;
  vec2 cr = floor(px / uAtl.z);
  vec2 loc = px - cr * uAtl.z - uAtl.w;
  vUv = (cr * uAtl2.w + uAtl2.x + loc) / uAtl2.yz;
  gl_Position = uLVP * vec4(aPos, 1.0);
}
`;

  function fsShadow() {
    return `
${highp ? "precision highp float;" : "precision mediump float;"}
uniform sampler2D uTex;
varying vec2 vUv;
void main() {
  if (texture2D(uTex, vUv).a < 0.5) discard;
  vec4 e = fract(gl_FragCoord.z * vec4(1.0, 255.0, 65025.0, 16581375.0));
  e -= e.yzww * vec4(1.0 / 255.0, 1.0 / 255.0, 1.0 / 255.0, 0.0);
  gl_FragColor = e;
}
`;
  }

  const VS_MARK = `
attribute vec3 aPos;
attribute vec2 aE;
attribute vec4 aC;
uniform mat4 uVP;
varying vec2 vE;
varying vec4 vC;
void main() { vE = aE; vC = aC; gl_Position = uVP * vec4(aPos, 1.0); }
`;

  const FS_MARK = `
precision mediump float;
uniform float uA;
uniform float uPulse;
varying vec2 vE;
varying vec4 vC;
void main() {
  float e = min(min(vE.x, 1.0 - vE.x), min(vE.y, 1.0 - vE.y));
  float edge = 1.0 - smoothstep(0.045, 0.085, e);
  float a = (0.2 + 0.12 * uPulse) + edge * 0.85;
  gl_FragColor = vec4(mix(vC.rgb, vec3(1.0, 0.92, 0.9), edge * 0.25 * uPulse), a * uA);
}
`;

  const VS_GLOW = `
attribute vec3 aPos;
attribute vec3 aQ;
uniform mat4 uVP;
uniform vec3 uRight;
uniform vec3 uUp;
uniform float uTime;
varying vec2 vQ;
varying float vK;
void main() {
  float fl = 0.92 + 0.08 * sin(uTime * 9.0 + aPos.x * 3.1 + aPos.z * 1.7) * sin(uTime * 5.3 + aPos.y);
  float s = aQ.z * fl;
  vQ = aQ.xy;
  vK = fl;
  gl_Position = uVP * vec4(aPos + (uRight * aQ.x + uUp * aQ.y) * s, 1.0);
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
  gl_FragColor = vec4(vec3(1.0, 0.62, 0.28) * g * uK * vK, 1.0);
}
`;

  function shader(type, src) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s) || "shader compile failed");
    return s;
  }

  function program(vs, fs, attribs) {
    const p = gl.createProgram();
    gl.attachShader(p, shader(gl.VERTEX_SHADER, vs));
    gl.attachShader(p, shader(gl.FRAGMENT_SHADER, fs));
    attribs.forEach((a, i) => gl.bindAttribLocation(p, i, a));
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p) || "program link failed");
    const u = {};
    const n = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS);
    for (let i = 0; i < n; i++) {
      const info = gl.getActiveUniform(p, i);
      u[info.name.replace(/\[0\]$/, "")] = gl.getUniformLocation(p, info.name);
    }
    return { p, u };
  }

  function pot(n) {
    let p = 1;
    while (p < n) p *= 2;
    return p;
  }

  function makeAtlas() {
    const aw = wasm.vx_atlas_w();
    const ah = wasm.vx_atlas_h();
    const tile = wasm.vx_atlas_tile();
    const pad = wasm.vx_atlas_pad();
    const cell = tile + 2 * pad;
    const cols = Math.max(1, Math.floor(aw / cell));
    const rows = Math.max(1, Math.floor(ah / cell));
    const pc = tile * 2;
    const pp = Math.floor(tile / 2);
    const W = pot(cols * pc);
    const H = pot(rows * pc);
    const ptr = wasm.vx_atlas();
    const src = new Uint8Array(wasm.memory.buffer, ptr, aw * ah * 4).slice();
    const dst = new Uint8Array(W * H * 4);
    for (let r = 0; r < rows; r++)
      for (let c = 0; c < cols; c++) {
        const sx = c * cell + pad;
        const sy = r * cell + pad;
        for (let y = 0; y < pc; y++) {
          const ty = (((y - pp) % tile) + tile) % tile;
          for (let x = 0; x < pc; x++) {
            const tx = (((x - pp) % tile) + tile) % tile;
            const si = ((sy + ty) * aw + sx + tx) * 4;
            const di = ((r * pc + y) * W + c * pc + x) * 4;
            dst[di] = src[si];
            dst[di + 1] = src[si + 1];
            dst[di + 2] = src[si + 2];
            dst[di + 3] = src[si + 3];
          }
        }
      }
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, W, H, 0, gl.RGBA, gl.UNSIGNED_BYTE, dst);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    if (anisoExt) gl.texParameterf(gl.TEXTURE_2D, anisoExt.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(8, gl.getParameter(anisoExt.MAX_TEXTURE_MAX_ANISOTROPY_EXT)));
    return { tex, u1: [aw, ah, cell, pad], u2: [pp, W, H, pc] };
  }

  function makeNoise() {
    const N = 256;
    const G = 32;
    let seed = 0x9e3779b9;
    const rnd = () => {
      seed ^= seed << 13;
      seed ^= seed >>> 17;
      seed ^= seed << 5;
      return (seed >>> 0) / 4294967296;
    };
    const grids = [];
    for (let ch = 0; ch < 4; ch++) {
      const g = new Float32Array(G * G);
      for (let i = 0; i < g.length; i++) g[i] = rnd();
      grids.push(g);
    }
    const s = (t) => t * t * t * (t * (t * 6 - 15) + 10);
    const px = new Uint8Array(N * N * 4);
    for (let y = 0; y < N; y++)
      for (let x = 0; x < N; x++) {
        const fx = (x / N) * G;
        const fy = (y / N) * G;
        const x0 = Math.floor(fx);
        const y0 = Math.floor(fy);
        const tx = s(fx - x0);
        const ty = s(fy - y0);
        for (let ch = 0; ch < 4; ch++) {
          const g = grids[ch];
          const at = (i, j) => g[((j + G) % G) * G + ((i + G) % G)];
          const v = (at(x0, y0) * (1 - tx) + at(x0 + 1, y0) * tx) * (1 - ty) + (at(x0, y0 + 1) * (1 - tx) + at(x0 + 1, y0 + 1) * tx) * ty;
          px[(y * N + x) * 4 + ch] = Math.round(v * 255);
        }
      }
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, N, N, 0, gl.RGBA, gl.UNSIGNED_BYTE, px);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
    return tex;
  }

  function makeShadow() {
    if (!Q.shadow) return null;
    const maxTex = Math.min(gl.getParameter(gl.MAX_TEXTURE_SIZE), gl.getParameter(gl.MAX_RENDERBUFFER_SIZE));
    let side = Q.shadow;
    while (side * 2 > maxTex && side > 512) side /= 2;
    const W = side * 2;
    const H = side;
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, W, H, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    const rb = gl.createRenderbuffer();
    gl.bindRenderbuffer(gl.RENDERBUFFER, rb);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT16, W, H);
    const fbo = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, rb);
    const ok = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    if (!ok) return null;
    return { tex, rb, fbo, W, H, mats: [ident(), ident()], bias: [0.0005, 0.001], dirty: true };
  }

  function initGl() {
    Q =
      pickQuality() === "high"
        ? { name: "high", shadow: 2048, taps: 12, spread: 1.6, cloudOct: 5, land: 84, dprMax: 2 }
        : { name: "low", shadow: 1024, taps: 5, spread: 1.3, cloudOct: 4, land: 60, dprMax: 2 };
    if (has("land")) {
      const v = num("land", Q.land);
      if (v > 1) Q.land = v;
    }
    if (has("shadows") && !flag("shadows", true)) Q.shadow = 0;
    api.quality = Q.name;
    const opts = { antialias: true, alpha: false, depth: true, stencil: false, preserveDrawingBuffer: flag("preserve", false), premultipliedAlpha: false, powerPreference: "high-performance" };
    if (!flag("webgl1", false)) gl = canvas.getContext("webgl2", opts);
    isGL2 = !!gl;
    if (!gl) gl = canvas.getContext("webgl", opts) || canvas.getContext("experimental-webgl", opts);
    if (!gl) throw new Error("WebGL is not available in this browser.");
    const hp = gl.getShaderPrecisionFormat(gl.FRAGMENT_SHADER, gl.HIGH_FLOAT);
    highp = !!(hp && hp.precision > 0);
    if (!highp) Q.shadow = 0;
    const dbg = gl.getExtension("WEBGL_debug_renderer_info");
    api.renderer = dbg ? String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL)) : String(gl.getParameter(gl.RENDERER));
    anisoExt = gl.getExtension("EXT_texture_filter_anisotropic") || gl.getExtension("WEBKIT_EXT_texture_filter_anisotropic");
    prog.main = program(VS_MAIN, fsMain(), ["aPos", "aUv", "aCol", "aAux"]);
    prog.sky = program(VS_SKY, fsSky(), ["aPos"]);
    prog.shadow = program(VS_SHADOW, fsShadow(), ["aPos", "aUv"]);
    prog.mark = program(VS_MARK, FS_MARK, ["aPos", "aE", "aC"]);
    prog.glow = program(VS_GLOW, FS_GLOW, ["aPos", "aQ"]);
    skyBuf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, skyBuf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    for (let k = 0; k < 4; k++) bufs.push(gl.createBuffer());
    glowBuf = gl.createBuffer();
    markBuf = gl.createBuffer();
    atlas = makeAtlas();
    noiseTex = makeNoise();
    shadow = makeShadow();
  }

  function upload(kind) {
    const n = wasm.vx_count(kind);
    counts[kind] = n;
    gl.bindBuffer(gl.ARRAY_BUFFER, bufs[kind]);
    const ptr = wasm.vx_buf(kind);
    gl.bufferData(gl.ARRAY_BUFFER, n ? new Uint8Array(wasm.memory.buffer, ptr, n * STRIDE) : new Uint8Array(STRIDE), kind >= 2 ? gl.STATIC_DRAW : gl.DYNAMIC_DRAW);
  }

  function uploadGlow() {
    const n = wasm.vx_glow_n();
    const ptr = wasm.vx_glow();
    const src = n ? new Float32Array(wasm.memory.buffer, ptr, n * 4).slice() : new Float32Array(0);
    const corners = [-1, -1, 1, -1, 1, 1, -1, -1, 1, 1, -1, 1];
    const out = new Float32Array(n * 6 * 6);
    let o = 0;
    for (let i = 0; i < n; i++) {
      const size = src[i * 4 + 3] >= 15 ? 1.5 : 1.15;
      for (let k = 0; k < 6; k++) {
        out[o++] = src[i * 4];
        out[o++] = src[i * 4 + 1];
        out[o++] = src[i * 4 + 2];
        out[o++] = corners[k * 2];
        out[o++] = corners[k * 2 + 1];
        out[o++] = size;
      }
    }
    glowCount = n * 6;
    gl.bindBuffer(gl.ARRAY_BUFFER, glowBuf);
    gl.bufferData(gl.ARRAY_BUFFER, out.length ? out : new Float32Array(6), gl.DYNAMIC_DRAW);
  }

  function remesh() {
    wasm.vx_mesh(showAgents ? 1 : 0);
    upload(0);
    upload(1);
    uploadGlow();
    sortedEye = null;
    if (shadow) shadow.dirty = true;
    runCheck();
  }

  function basis() {
    const y = rad(cam.yaw);
    const p = rad(cam.pitch);
    const d = [Math.cos(p) * Math.sin(y), Math.sin(p), Math.cos(p) * Math.cos(y)];
    const f = [-d[0], -d[1], -d[2]];
    const r = [Math.cos(y), 0, -Math.sin(y)];
    const u = [r[1] * f[2] - r[2] * f[1], r[2] * f[0] - r[0] * f[2], r[0] * f[1] - r[1] * f[0]];
    return { d, f, r, u };
  }

  function camDist() {
    return cam.ortho ? cam.radius * 3 + 24 : cam.dist / cam.zoom;
  }

  function eye() {
    const { d } = basis();
    const t = cam.target;
    const k = camDist();
    return [t[0] + d[0] * k, t[1] + d[1] * k, t[2] + d[2] * k];
  }

  function pads() {
    if (!showUi) return [0, 0];
    const dpr = canvas.height / Math.max(1, canvas.clientHeight);
    const top = document.getElementById("top");
    const bar = document.getElementById("bar");
    const chk = ui.check;
    const t = top ? top.getBoundingClientRect().bottom + 6 : 0;
    let b = bar ? window.innerHeight - bar.getBoundingClientRect().top + 6 : 0;
    if (chk && chk.classList.contains("on")) b = Math.max(b, window.innerHeight - chk.getBoundingClientRect().top + 6);
    return [t * dpr, b * dpr];
  }

  function corners() {
    const f = focus;
    const out = [];
    for (let i = 0; i < 8; i++) out.push([i & 1 ? f[3] : f[0], i & 2 ? f[4] : f[1], i & 4 ? f[5] : f[2]]);
    return out;
  }

  function fit() {
    const f = focus;
    cam.target = [(f[0] + f[3]) / 2, f[1] + (f[4] - f[1]) * 0.45, (f[2] + f[5]) / 2];
    cam.radius = Math.max(4, Math.hypot(f[3] - f[0], f[4] - f[1], f[5] - f[2]) / 2);
    const W = canvas.width;
    const H = canvas.height;
    const [pt, pb] = pads();
    const availY = Math.max(0.25, (H - pt - pb) / H) * 0.86;
    const availX = 0.86;
    const pts = corners();
    const { f: fw, r, u } = basis();
    const t = cam.target;
    if (cam.ortho) {
      let mx = 0;
      let my = 0;
      for (const p of pts) {
        const rx = p[0] - t[0];
        const ry = p[1] - t[1];
        const rz = p[2] - t[2];
        mx = Math.max(mx, Math.abs(rx * r[0] + ry * r[1] + rz * r[2]));
        my = Math.max(my, Math.abs(rx * u[0] + ry * u[1] + rz * u[2]));
      }
      cam.scale = Math.min((W / 2) * availX / Math.max(1e-3, mx), (H / 2) * availY / Math.max(1e-3, my));
      return;
    }
    const ty = Math.tan(rad(cam.fov / 2));
    const tx = ty * (W / H);
    const fits = (dist) => {
      const e = [t[0] - fw[0] * dist, t[1] - fw[1] * dist, t[2] - fw[2] * dist];
      for (const p of pts) {
        const rx = p[0] - e[0];
        const ry = p[1] - e[1];
        const rz = p[2] - e[2];
        const z = rx * fw[0] + ry * fw[1] + rz * fw[2];
        if (z < 0.5) return false;
        const x = (rx * r[0] + ry * r[1] + rz * r[2]) / z;
        const y = (rx * u[0] + ry * u[1] + rz * u[2]) / z;
        if (Math.abs(x) > tx * availX || Math.abs(y) > ty * availY) return false;
      }
      return true;
    };
    let lo = cam.radius * 0.6;
    let hi = cam.radius * 40;
    for (let i = 0; i < 40; i++) {
      const m = (lo + hi) / 2;
      if (fits(m)) hi = m;
      else lo = m;
    }
    cam.dist = hi * (W >= H ? 0.9 : 1);
  }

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

  function ident() {
    return new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
  }

  function mat4mul(a, b) {
    const o = new Float32Array(16);
    for (let c = 0; c < 4; c++)
      for (let r = 0; r < 4; r++) {
        let s = 0;
        for (let k = 0; k < 4; k++) s += a[k * 4 + r] * b[c * 4 + k];
        o[c * 4 + r] = s;
      }
    return o;
  }

  function inv4(m) {
    const a = m;
    const o = new Float32Array(16);
    const b00 = a[0] * a[5] - a[1] * a[4];
    const b01 = a[0] * a[6] - a[2] * a[4];
    const b02 = a[0] * a[7] - a[3] * a[4];
    const b03 = a[1] * a[6] - a[2] * a[5];
    const b04 = a[1] * a[7] - a[3] * a[5];
    const b05 = a[2] * a[7] - a[3] * a[6];
    const b06 = a[8] * a[13] - a[9] * a[12];
    const b07 = a[8] * a[14] - a[10] * a[12];
    const b08 = a[8] * a[15] - a[11] * a[12];
    const b09 = a[9] * a[14] - a[10] * a[13];
    const b10 = a[9] * a[15] - a[11] * a[13];
    const b11 = a[10] * a[15] - a[11] * a[14];
    let det = b00 * b11 - b01 * b10 + b02 * b09 + b03 * b08 - b04 * b07 + b05 * b06;
    if (!det) return ident();
    det = 1 / det;
    o[0] = (a[5] * b11 - a[6] * b10 + a[7] * b09) * det;
    o[1] = (a[2] * b10 - a[1] * b11 - a[3] * b09) * det;
    o[2] = (a[13] * b05 - a[14] * b04 + a[15] * b03) * det;
    o[3] = (a[10] * b04 - a[9] * b05 - a[11] * b03) * det;
    o[4] = (a[6] * b08 - a[4] * b11 - a[7] * b07) * det;
    o[5] = (a[0] * b11 - a[2] * b08 + a[3] * b07) * det;
    o[6] = (a[14] * b02 - a[12] * b05 - a[15] * b01) * det;
    o[7] = (a[8] * b05 - a[10] * b02 + a[11] * b01) * det;
    o[8] = (a[4] * b10 - a[5] * b08 + a[7] * b06) * det;
    o[9] = (a[1] * b08 - a[0] * b10 - a[3] * b06) * det;
    o[10] = (a[12] * b04 - a[13] * b02 + a[15] * b00) * det;
    o[11] = (a[9] * b02 - a[8] * b04 - a[11] * b00) * det;
    o[12] = (a[5] * b07 - a[4] * b09 - a[6] * b06) * det;
    o[13] = (a[0] * b09 - a[1] * b07 + a[2] * b06) * det;
    o[14] = (a[13] * b01 - a[12] * b03 - a[14] * b00) * det;
    o[15] = (a[8] * b03 - a[9] * b01 + a[10] * b00) * det;
    return o;
  }

  function perspective(fovDeg, aspect, near, far, sy) {
    const f = 1 / Math.tan(rad(fovDeg) / 2);
    const P = new Float32Array(16);
    P[0] = f / aspect;
    P[5] = f;
    P[9] = -sy;
    P[10] = (far + near) / (near - far);
    P[11] = -1;
    P[14] = (2 * far * near) / (near - far);
    return P;
  }

  function updateMatrices() {
    const W = canvas.width;
    const H = canvas.height;
    const [pt, pb] = pads();
    const sy = (pb - pt) / H;
    const e = eye();
    viewMat = lookAt(e, cam.target, [0, 1, 0]);
    const k = camDist();
    const reach = landR > 0 ? landR * 2.2 + 40 : cam.radius * 3 + 40;
    const near = Math.max(0.2, k * 0.02);
    const far = k + reach;
    const sky = perspective(cam.fov, W / H, 0.5, 1000, cam.ortho ? 0 : sy);
    if (cam.ortho) {
      const P = new Float32Array(16);
      const s = cam.scale * cam.zoom;
      P[0] = (2 * s) / W;
      P[5] = (2 * s) / H;
      P[13] = sy;
      P[10] = -2 / (far - 0.5);
      P[14] = -(far + 0.5) / (far - 0.5);
      P[15] = 1;
      projMat = P;
    } else {
      projMat = perspective(cam.fov, W / H, near, far, sy);
    }
    vpMat = mat4mul(projMat, viewMat);
    const rot = viewMat.slice();
    rot[12] = rot[13] = rot[14] = 0;
    skyInv = inv4(mat4mul(sky, rot));
  }

  function lightMat(box, extend) {
    const L = sunDir;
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
    const n = -z1 - extend;
    const f = -z0 + 2;
    const P = new Float32Array(16);
    P[0] = 2 / (x1 - x0);
    P[5] = 2 / (y1 - y0);
    P[10] = -2 / (f - n);
    P[12] = -(x1 + x0) / (x1 - x0);
    P[13] = -(y1 + y0) / (y1 - y0);
    P[14] = -(f + n) / (f - n);
    P[15] = 1;
    return { m: mat4mul(P, V), range: f - n, texel: Math.max(x1 - x0, y1 - y0) };
  }

  function bindMesh(kind) {
    gl.bindBuffer(gl.ARRAY_BUFFER, bufs[kind]);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, STRIDE, 0);
    gl.vertexAttribPointer(1, 2, gl.UNSIGNED_SHORT, true, STRIDE, 12);
    gl.vertexAttribPointer(2, 4, gl.UNSIGNED_BYTE, true, STRIDE, 16);
    gl.vertexAttribPointer(3, 4, gl.UNSIGNED_BYTE, true, STRIDE, 20);
  }

  function attribs(n) {
    for (let i = 0; i < 4; i++) {
      if (i < n) gl.enableVertexAttribArray(i);
      else gl.disableVertexAttribArray(i);
    }
  }

  function renderShadow() {
    if (!shadow) return;
    shadow.dirty = false;
    const inner = [region[0] - 1, region[1] - 1, region[2] - 1, region[3] + 2, region[4] + 2, region[5] + 2];
    const outer = landR > 0 ? [lbox[0], lbox[1], lbox[2], lbox[3] + 1, lbox[4] + 1, lbox[5] + 1] : inner;
    const lm = [lightMat(inner, 90), lightMat(outer, 40)];
    shadow.mats = [lm[0].m, lm[1].m];
    shadow.bias = [(0.06 * lm[0].texel) / shadow.H / lm[0].range + 0.02 / lm[0].range, (0.06 * lm[1].texel) / shadow.H / lm[1].range + 0.05 / lm[1].range];
    gl.bindFramebuffer(gl.FRAMEBUFFER, shadow.fbo);
    gl.viewport(0, 0, shadow.W, shadow.H);
    gl.clearColor(1, 1, 1, 1);
    gl.disable(gl.BLEND);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.depthMask(true);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.disable(gl.CULL_FACE);
    const p = prog.shadow;
    gl.useProgram(p.p);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, atlas.tex);
    gl.uniform1i(p.u.uTex, 0);
    gl.uniform4fv(p.u.uAtl, atlas.u1);
    gl.uniform4fv(p.u.uAtl2, atlas.u2);
    attribs(2);
    for (let c = 0; c < 2; c++) {
      gl.viewport(c * shadow.H, 0, shadow.H, shadow.H);
      gl.uniformMatrix4fv(p.u.uLVP, false, shadow.mats[c]);
      for (const kind of [2, 0]) {
        if (!counts[kind]) continue;
        bindMesh(kind);
        gl.drawArrays(gl.TRIANGLES, 0, counts[kind]);
      }
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  }

  function now() {
    return frozenT !== null ? frozenT : (performance.now() - 0) / 1000;
  }

  function resize() {
    const dpr = Math.min(window.devicePixelRatio || 1, num("dpr", Q ? Q.dprMax : 2)) * renderScale;
    const w = Math.max(1, Math.round(canvas.clientWidth * dpr));
    const h = Math.max(1, Math.round(canvas.clientHeight * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
      if (loaded) fit();
    }
  }

  function setMainUniforms(p, t, e) {
    const u = p.u;
    gl.uniformMatrix4fv(u.uVP, false, vpMat);
    if (shadow) {
      gl.uniformMatrix4fv(u.uL0, false, shadow.mats[0]);
      gl.uniformMatrix4fv(u.uL1, false, shadow.mats[1]);
      gl.uniform4f(u.uShT, 1 / shadow.W, 1 / shadow.H, 0, 1);
      gl.uniform2f(u.uBias, shadow.bias[0], shadow.bias[1]);
    } else {
      gl.uniformMatrix4fv(u.uL0, false, ident());
      gl.uniformMatrix4fv(u.uL1, false, ident());
      gl.uniform4f(u.uShT, 0, 0, 0, 0);
      gl.uniform2f(u.uBias, 0, 0);
    }
    gl.uniform1f(u.uTime, t);
    gl.uniform1f(u.uMotion, flag("motion", true) ? 1 : 0);
    gl.uniform4fv(u.uAtl, atlas.u1);
    gl.uniform4fv(u.uAtl2, atlas.u2);
    gl.uniform3fv(u.uSun, sunDir);
    gl.uniform3fv(u.uSunCol, LOOK.sun);
    gl.uniform3fv(u.uZen, LOOK.zen);
    gl.uniform3fv(u.uHor, LOOK.hor);
    gl.uniform3fv(u.uGnd, LOOK.gnd);
    gl.uniform1f(u.uExpo, LOOK.expo);
    gl.uniform3fv(u.uAmbUp, LOOK.ambUp);
    gl.uniform3fv(u.uAmbDn, LOOK.ambDn);
    gl.uniform3fv(u.uTorch, LOOK.torch);
    gl.uniform3fv(u.uEye, e);
    gl.uniform3fv(u.uFwd, basis().f);
    gl.uniform1f(u.uOrtho, cam.ortho ? 1 : 0);
    gl.uniformMatrix4fv(u.uInv, false, skyInv);
    gl.uniform2f(u.uRes, canvas.width, canvas.height);
    const k = camDist();
    const reach = landR > 0 ? landR : cam.radius * 2.5;
    gl.uniform4f(u.uFog, k + cam.radius * 0.35, 1.0 / Math.max(20, reach), landR > 0 ? landR : 1e6, 0);
    gl.uniform2f(u.uCtr, (lbox[0] + lbox[3] + 1) / 2, (lbox[2] + lbox[5] + 1) / 2);
    gl.uniform1i(u.uTex, 0);
    gl.uniform1i(u.uShadow, 1);
    gl.uniform1i(u.uNoise, 2);
  }

  function draw() {
    resize();
    updateMatrices();
    if (shadow && shadow.dirty && loaded) renderShadow();
    const t = now();
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.disable(gl.BLEND);
    gl.disable(gl.CULL_FACE);
    gl.disable(gl.DEPTH_TEST);
    gl.depthMask(true);
    const s = prog.sky;
    gl.useProgram(s.p);
    gl.uniformMatrix4fv(s.u.uInv, false, skyInv);
    gl.uniform2f(s.u.uRes, canvas.width, canvas.height);
    gl.uniform1f(s.u.uTime, t);
    gl.uniform3fv(s.u.uSun, sunDir);
    gl.uniform3fv(s.u.uSunCol, LOOK.sun);
    gl.uniform3fv(s.u.uZen, LOOK.zen);
    gl.uniform3fv(s.u.uHor, LOOK.hor);
    gl.uniform3fv(s.u.uGnd, LOOK.gnd);
    gl.uniform1f(s.u.uExpo, LOOK.expo);
    gl.uniform3fv(s.u.uCloudA, LOOK.cloudLit);
    gl.uniform3fv(s.u.uCloudB, LOOK.cloudShade);
    gl.activeTexture(gl.TEXTURE2);
    gl.bindTexture(gl.TEXTURE_2D, noiseTex);
    gl.uniform1i(s.u.uNoise, 2);
    gl.bindBuffer(gl.ARRAY_BUFFER, skyBuf);
    attribs(1);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    if (!loaded) return;
    gl.clear(gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.enable(gl.CULL_FACE);
    gl.cullFace(gl.BACK);
    gl.frontFace(gl.CCW);
    const e = eye();
    const m = prog.main;
    gl.useProgram(m.p);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, atlas.tex);
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, shadow ? shadow.tex : noiseTex);
    gl.activeTexture(gl.TEXTURE2);
    gl.bindTexture(gl.TEXTURE_2D, noiseTex);
    setMainUniforms(m, t, e);
    attribs(4);
    gl.uniform1f(m.u.uCut, 0.5);
    gl.uniform1f(m.u.uPass, 0);
    for (const kind of [0, 2]) {
      if (!counts[kind]) continue;
      bindMesh(kind);
      gl.drawArrays(gl.TRIANGLES, 0, counts[kind]);
    }
    if (counts[1] > 0 && (!sortedEye || Math.hypot(e[0] - sortedEye[0], e[1] - sortedEye[1], e[2] - sortedEye[2]) > 0.4)) {
      wasm.vx_sort(e[0], e[1], e[2]);
      upload(1);
      sortedEye = e;
    }
    gl.enable(gl.BLEND);
    gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ZERO, gl.ONE);
    gl.depthMask(false);
    gl.uniform1f(m.u.uCut, 0.004);
    gl.uniform1f(m.u.uPass, 1);
    for (const kind of [3, 1]) {
      if (!counts[kind]) continue;
      bindMesh(kind);
      gl.drawArrays(gl.TRIANGLES, 0, counts[kind]);
    }
    const { r, u } = basis();
    if (glowCount) {
      const g = prog.glow;
      gl.useProgram(g.p);
      gl.uniformMatrix4fv(g.u.uVP, false, vpMat);
      gl.uniform3fv(g.u.uRight, r);
      gl.uniform3fv(g.u.uUp, u);
      gl.uniform1f(g.u.uTime, t);
      gl.uniform1f(g.u.uK, 0.55);
      gl.blendFunc(gl.ONE, gl.ONE);
      gl.disable(gl.CULL_FACE);
      gl.bindBuffer(gl.ARRAY_BUFFER, glowBuf);
      attribs(2);
      gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 24, 0);
      gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 24, 12);
      gl.drawArrays(gl.TRIANGLES, 0, glowCount);
    }
    if (markCount) {
      const k = prog.mark;
      gl.useProgram(k.p);
      gl.uniformMatrix4fv(k.u.uVP, false, vpMat);
      gl.uniform1f(k.u.uPulse, 0.5 + 0.5 * Math.sin(t * 4.2));
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
      gl.disable(gl.CULL_FACE);
      gl.bindBuffer(gl.ARRAY_BUFFER, markBuf);
      attribs(3);
      gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 36, 0);
      gl.vertexAttribPointer(1, 2, gl.FLOAT, false, 36, 12);
      gl.vertexAttribPointer(2, 4, gl.FLOAT, false, 36, 20);
      gl.depthFunc(gl.GREATER);
      gl.uniform1f(k.u.uA, 0.38);
      gl.drawArrays(gl.TRIANGLES, 0, markCount);
      gl.depthFunc(gl.LEQUAL);
      gl.uniform1f(k.u.uA, 1.0);
      gl.drawArrays(gl.TRIANGLES, 0, markCount);
    }
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    placeTags();
  }

  function project(p) {
    const m = vpMat;
    const x = m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12];
    const y = m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13];
    const w = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
    if (w <= 0.01) return null;
    return [((x / w) * 0.5 + 0.5) * canvas.clientWidth, (0.5 - (y / w) * 0.5) * canvas.clientHeight];
  }

  function placeTags() {
    if (!tagEls.length) return;
    const placed = [];
    for (const t of tagEls) {
      const s = project(t.p);
      let show = !!s && s[0] > 8 && s[0] < canvas.clientWidth - 8 && s[1] > 40 && s[1] < canvas.clientHeight - 40;
      if (show) for (const q of placed) if (Math.abs(q[0] - s[0]) < 90 && Math.abs(q[1] - s[1]) < 26) show = false;
      t.el.style.display = show ? "" : "none";
      if (show) {
        placed.push(s);
        t.el.style.transform = "translate(" + s[0].toFixed(1) + "px," + s[1].toFixed(1) + "px)";
      }
    }
  }

  function words(kind) {
    return String(kind).replace(/_/g, " ");
  }

  function runCheck() {
    const n = wasm.vx_check();
    let r = null;
    if (n > 0) {
      try {
        r = JSON.parse(readText(n));
      } catch (e) {
        r = null;
      }
    }
    api.check = r;
    checkIssues = r ? r.issues : [];
    buildMarkers(shownIssues());
    renderCheck(r);
  }

  function shownIssues() {
    return detailsOpen ? checkIssues : checkIssues.filter((is) => is.severity === "error");
  }

  function summary(r) {
    const groups = [];
    for (const is of r.issues) {
      if (is.severity !== "error") continue;
      const k = words(is.kind);
      const n = is.kind === "roof_hole" ? Math.max(1, is.cells.length) : 1;
      const g = groups.find((x) => x.k === k);
      if (g) g.n += n;
      else groups.push({ k, n });
    }
    return groups.map((g) => (g.n > 1 ? g.k + " \u00d7" + g.n : g.k)).join(" \u00b7 ");
  }

  function renderCheck(r) {
    if (!ui.check) return;
    for (const t of tagEls) t.el.remove();
    tagEls = [];
    if (!r) {
      ui.check.className = "panel on none";
      ui.badge.textContent = "CHECK";
      ui.ctext.textContent = api.step === 0 && api.steps > 0 ? "nothing built yet" : "no placed blocks to check";
      ui.issues.innerHTML = "";
      ui.issues.classList.remove("on");
      return;
    }
    const warn = r.warnings > 0 ? " \u00b7 " + r.warnings + (r.warnings === 1 ? " warning" : " warnings") : "";
    if (r.ok) {
      ui.check.className = "panel on pass";
      ui.badge.textContent = "PASS";
      ui.ctext.textContent = "all checks pass" + warn;
    } else {
      ui.check.className = "panel on fail";
      ui.badge.textContent = "FAIL";
      ui.ctext.textContent = summary(r) + warn;
    }
    ui.check.title = r.issues.length ? "Show issues" : "";
    const rows = r.issues.map((is) => '<li class="' + (is.severity === "error" ? "e" : "w") + '"><b>' + escapeHtml(words(is.kind)) + "</b> " + escapeHtml(is.message) + (is.fix ? '<code>fix: ' + escapeHtml(is.fix) + "</code>" : "") + "</li>");
    ui.issues.innerHTML = rows.length ? "<ul>" + rows.join("") + "</ul>" : "";
    ui.issues.classList.toggle("on", detailsOpen && rows.length > 0);
    const seen = new Set();
    for (const is of shownIssues()) {
      const key = is.kind + ":" + (is.kind === "roof_hole" ? "" : is.at.join(","));
      if (seen.has(key) || tagEls.length >= 4) continue;
      seen.add(key);
      const at = is.kind === "roof_hole" && is.cells.length ? is.cells[0] : is.at;
      const el = document.createElement("div");
      el.className = "tag " + (is.severity === "error" ? "e" : "w");
      el.innerHTML = "<span>" + escapeHtml(words(is.kind)) + "</span>";
      ui.tags.appendChild(el);
      tagEls.push({ el, p: [at[0] + 0.5, at[1] + 1.25, at[2] + 0.5] });
    }
  }

  function buildMarkers(issues) {
    const out = [];
    const faces = [
      [[1, 0, 1], [1, 0, 0], [1, 1, 0], [1, 1, 1]],
      [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]],
      [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]],
      [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
      [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]],
      [[1, 0, 0], [0, 0, 0], [0, 1, 0], [1, 1, 0]],
    ];
    const uv = [[0, 0], [1, 0], [1, 1], [0, 1]];
    const seen = new Set();
    let n = 0;
    for (const is of issues) {
      const c = is.severity === "error" ? [0.96, 0.26, 0.2, 1] : [0.98, 0.7, 0.16, 1];
      const cells = is.cells && is.cells.length ? is.cells : [is.at];
      for (const p of cells) {
        const key = p.join(",");
        if (seen.has(key) || n >= 256) continue;
        seen.add(key);
        n++;
        const g = 0.04;
        for (const f of faces)
          for (const k of [0, 1, 2, 0, 2, 3]) {
            const s = f[k];
            out.push(p[0] - g + s[0] * (1 + 2 * g), p[1] - g + s[1] * (1 + 2 * g), p[2] - g + s[2] * (1 + 2 * g), uv[k][0], uv[k][1], c[0], c[1], c[2], c[3]);
          }
      }
    }
    markCount = out.length / 9;
    gl.bindBuffer(gl.ARRAY_BUFFER, markBuf);
    gl.bufferData(gl.ARRAY_BUFFER, out.length ? new Float32Array(out) : new Float32Array(9), gl.DYNAMIC_DRAW);
  }

  function action(i) {
    if (i < 0) return "";
    const n = wasm.vx_action(i);
    return readText(n);
  }

  function updateUi() {
    const cur = wasm.vx_cur();
    const steps = api.steps;
    api.step = cur;
    const act = cur > 0 ? action(cur - 1) : "start";
    api.label = cur + "/" + steps + " " + act;
    ui.label.innerHTML = '<span class="n">' + cur + "/" + steps + '</span> <span class="a">' + escapeHtml(act) + "</span>";
    ui.label.title = api.label;
    ui.slider.max = String(steps);
    ui.slider.value = String(cur);
    ui.slider.style.setProperty("--p", steps ? ((cur / steps) * 100).toFixed(2) + "%" : "0%");
    ui.play.setAttribute("aria-label", playing ? "Pause" : "Play");
    ui.playIcon.setAttribute("d", playing ? "M3 2h3.2v12H3zM9.8 2H13v12H9.8z" : "M4 2.2l10 5.8-10 5.8z");
    if (ui.playText) ui.playText.textContent = playing ? "pause" : cur >= steps && steps > 0 ? "replay the build" : "play";
    document.body.classList.toggle("playing", playing);
    document.body.classList.toggle("atend", cur >= steps);
    ui.orbit.setAttribute("aria-pressed", orbiting ? "true" : "false");
  }

  function seek(n) {
    if (!loaded) return "";
    const target = clamp(Math.round(Number(n) || 0), 0, api.steps);
    if (target !== wasm.vx_cur()) {
      wasm.vx_seek(target);
      api.step = target;
      remesh();
    }
    updateUi();
    draw();
    return api.label;
  }

  function stopDrift() {
    drift = false;
  }

  function setYaw(deg) {
    stopDrift();
    cam.yaw = Number(deg) || 0;
    draw();
    return cam.yaw;
  }

  function setPitch(deg) {
    stopDrift();
    cam.pitch = clamp(Number(deg) || 0, -89, 89);
    draw();
    return cam.pitch;
  }

  function setZoom(z) {
    cam.zoom = clamp(Number(z) || 1, 0.05, 50);
    draw();
    return cam.zoom;
  }

  function setOrtho(on) {
    cam.ortho = !!on;
    if (loaded) fit();
    draw();
    return cam.ortho;
  }

  function refit() {
    if (loaded) fit();
    draw();
    return cam.ortho ? cam.scale : cam.dist;
  }

  function frame() {
    draw();
    return api.label;
  }

  function freeze(t) {
    frozenT = t === undefined || t === null ? null : Number(t);
    draw();
    return frozenT;
  }

  function bench(n) {
    n = Math.max(1, n | 0 || 60);
    const px = new Uint8Array(4);
    draw();
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
    const t0 = performance.now();
    for (let i = 0; i < n; i++) {
      cam.yaw += 0.5;
      draw();
    }
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
    const ms = (performance.now() - t0) / n;
    cam.yaw -= 0.5 * n;
    draw();
    return { msPerFrame: +ms.toFixed(2), fps: +(1000 / ms).toFixed(1), width: canvas.width, height: canvas.height, verts: counts.reduce((a, b) => a + b, 0) };
  }

  function play(on) {
    if (!loaded) return false;
    playing = on === undefined ? !playing : !!on;
    if (playing && wasm.vx_cur() >= api.steps) seek(0);
    stepAcc = 0;
    if (playing) noteInteract();
    updateUi();
    return playing;
  }

  function orbit(on) {
    orbiting = on === undefined ? !orbiting : !!on;
    if (orbiting) drift = false;
    updateUi();
    return orbiting;
  }

  function noteInteract() {
    if (interacted) return;
    interacted = true;
    document.body.classList.add("touched");
  }

  function loadText(text, name) {
    if (!wasm) return false;
    playing = false;
    const bytes = new TextEncoder().encode(String(text));
    const p = wasm.vx_alloc(bytes.length);
    new Uint8Array(wasm.memory.buffer, p, bytes.length).set(bytes);
    const t0 = performance.now();
    const n = wasm.vx_load(p, bytes.length, landOn ? 1 : 0);
    wasm.vx_free(p, bytes.length);
    if (n < 0) {
      fail("Could not read this world: " + readText());
      return false;
    }
    api.error = null;
    message("");
    worldName = name || worldName || "world";
    api.steps = n;
    loaded = true;
    for (let k = 0; k < 6; k++) {
      focus[k] = wasm.vx_focus(k);
      region[k] = wasm.vx_region(k);
    }
    wasm.vx_land(landOn ? Q.land : 0);
    landR = 0;
    for (let k = 0; k < 6; k++) lbox[k] = wasm.vx_land_box(k);
    if (landOn) landR = (lbox[3] - lbox[0]) / 2;
    upload(2);
    upload(3);
    if (has("step")) wasm.vx_seek(clamp(Math.round(num("step", n)), 0, n));
    if (flag("autoplay", false)) wasm.vx_seek(0);
    api.step = wasm.vx_cur();
    remesh();
    api.loadMs = Math.round(performance.now() - t0);
    resize();
    fit();
    const agents = wasm.vx_agents();
    const lo = [0, 1, 2].map((k) => wasm.vx_region(k));
    const hi = [3, 4, 5].map((k) => wasm.vx_region(k));
    ui.info.textContent = worldName + " \u00b7 " + n + " steps \u00b7 " + agents + (agents === 1 ? " agent" : " agents") + " \u00b7 " + (hi[0] - lo[0] + 1) + "\u00d7" + (hi[2] - lo[2] + 1) + "\u00d7" + (hi[1] - lo[1] + 1);
    updateUi();
    draw();
    api.ready = true;
    return true;
  }

  async function fetchWorld() {
    const url = params.get("world");
    if (url) {
      const r = await fetch(url);
      if (!r.ok) throw new Error("Could not fetch " + url + " (" + r.status + ")");
      return { text: await r.text(), name: url.split("/").pop() || url };
    }
    if (window.VOXYARD_DEMO_B64) return { text: new TextDecoder().decode(b64bytes(window.VOXYARD_DEMO_B64)), name: window.VOXYARD_DEMO_NAME || "demo.vxy" };
    try {
      const r = await fetch("demo.vxy");
      if (r.ok) return { text: await r.text(), name: "demo.vxy" };
    } catch (e) {}
    return null;
  }

  function adapt(dt) {
    fpsFrames++;
    if (!fpsT0) fpsT0 = performance.now();
    const el = performance.now() - fpsT0;
    if (el < 1500) return;
    fpsNow = (fpsFrames * 1000) / el;
    fpsFrames = 0;
    fpsT0 = performance.now();
    if (!adaptive || document.hidden) return;
    if (fpsNow < 42) {
      slowWindows++;
      if (slowWindows >= 1 && renderScale > 0.55) {
        renderScale = Math.max(0.55, renderScale * 0.82);
        slowWindows = 0;
      }
    } else if (fpsNow > 57 && renderScale < 1) {
      renderScale = Math.min(1, renderScale * 1.08);
    } else slowWindows = 0;
  }

  function tick(t) {
    const dt = lastTime ? Math.min(0.1, (t - lastTime) / 1000) : 0;
    lastTime = t;
    if (loaded && playing) {
      const rate = clamp(api.steps / 12, 1.6, 20) * num("speed", 1);
      stepAcc += dt * rate;
      if (stepAcc >= 1) {
        const k = Math.floor(stepAcc);
        stepAcc -= k;
        const next = Math.min(api.steps, wasm.vx_cur() + k);
        wasm.vx_seek(next);
        api.step = next;
        remesh();
        if (next >= api.steps) playing = false;
        updateUi();
      }
    }
    if (orbiting) cam.yaw = (cam.yaw + dt * num("orbitspeed", 14)) % 360;
    else if (drift && loaded) cam.yaw = (cam.yaw + dt * 1.6) % 360;
    if (!document.hidden) draw();
    adapt(dt);
    requestAnimationFrame(tick);
  }

  function bindInput() {
    const ptrs = new Map();
    let pinch = 0;
    canvas.addEventListener("pointerdown", (e) => {
      ptrs.set(e.pointerId, { x: e.clientX, y: e.clientY });
      canvas.setPointerCapture(e.pointerId);
      canvas.classList.add("drag");
      stopDrift();
      noteInteract();
      if (ptrs.size === 2) {
        const [a, b] = [...ptrs.values()];
        pinch = Math.hypot(a.x - b.x, a.y - b.y);
      }
    });
    canvas.addEventListener("pointermove", (e) => {
      const prev = ptrs.get(e.pointerId);
      if (!prev) return;
      const cur = { x: e.clientX, y: e.clientY };
      ptrs.set(e.pointerId, cur);
      if (ptrs.size >= 2) {
        const [a, b] = [...ptrs.values()];
        const d = Math.hypot(a.x - b.x, a.y - b.y);
        if (pinch > 0 && d > 0) cam.zoom = clamp(cam.zoom * (d / pinch), 0.3, 6);
        pinch = d;
        return;
      }
      cam.yaw -= (cur.x - prev.x) * 0.4;
      cam.pitch = clamp(cam.pitch + (cur.y - prev.y) * 0.3, 2, 88);
    });
    const end = (e) => {
      ptrs.delete(e.pointerId);
      if (ptrs.size < 2) pinch = 0;
      if (!ptrs.size) canvas.classList.remove("drag");
      if (e.pointerId !== undefined && canvas.hasPointerCapture(e.pointerId)) canvas.releasePointerCapture(e.pointerId);
    };
    canvas.addEventListener("pointerup", end);
    canvas.addEventListener("pointercancel", end);
    canvas.addEventListener(
      "wheel",
      (e) => {
        e.preventDefault();
        stopDrift();
        noteInteract();
        const k = Math.exp((e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY) * 0.0015);
        cam.zoom = clamp(cam.zoom / k, 0.3, 6);
      },
      { passive: false }
    );
    canvas.addEventListener("dblclick", () => {
      cam.zoom = 1;
      fit();
    });
    ui.play.addEventListener("click", () => play());
    ui.orbit.addEventListener("click", () => orbit());
    ui.slider.addEventListener("input", () => {
      playing = false;
      noteInteract();
      seek(parseInt(ui.slider.value, 10));
    });
    ui.check.addEventListener("click", () => {
      detailsOpen = !detailsOpen;
      buildMarkers(shownIssues());
      renderCheck(api.check);
    });
    ui.open.addEventListener("click", () => ui.file.click());
    ui.file.addEventListener("change", () => {
      const f = ui.file.files && ui.file.files[0];
      if (f) readFile(f);
      ui.file.value = "";
    });
    window.addEventListener("keydown", (e) => {
      if (e.target && e.target.tagName === "INPUT" && e.target.type !== "range") return;
      if (e.code === "Space") {
        e.preventDefault();
        play();
      } else if (e.code === "ArrowRight") {
        playing = false;
        seek(wasm.vx_cur() + 1);
      } else if (e.code === "ArrowLeft") {
        playing = false;
        seek(wasm.vx_cur() - 1);
      } else if (e.code === "Home") {
        seek(0);
      } else if (e.code === "End") {
        seek(api.steps);
      } else if (e.key === "o") {
        orbit();
      }
    });
    window.addEventListener("dragover", (e) => {
      e.preventDefault();
      document.body.classList.add("dragging");
    });
    window.addEventListener("dragleave", () => document.body.classList.remove("dragging"));
    window.addEventListener("drop", (e) => {
      e.preventDefault();
      document.body.classList.remove("dragging");
      const f = e.dataTransfer && e.dataTransfer.files && e.dataTransfer.files[0];
      if (f) readFile(f);
    });
    window.addEventListener("resize", () => {
      if (loaded) fit();
    });
    canvas.addEventListener("webglcontextlost", (e) => {
      e.preventDefault();
      fail("The graphics context was lost. Reload the page to continue.");
    });
  }

  function readFile(f) {
    const r = new FileReader();
    r.onload = () => loadText(r.result, f.name);
    r.onerror = () => fail("Could not read " + f.name);
    r.readAsText(f);
  }

  async function main() {
    try {
      const bytes = await wasmBytes();
      const { instance } = await WebAssembly.instantiate(bytes, {});
      wasm = instance.exports;
      initGl();
    } catch (e) {
      fail(e && e.message ? e.message : e);
      return;
    }
    bindInput();
    resize();
    updateMatrices();
    draw();
    try {
      const w = await fetchWorld();
      if (w) loadText(w.text, w.name);
      else {
        ui.info.textContent = "no world loaded";
        message("Drop a voxyard world save (.vxy) here<small>or use open, or pass ?world=&lt;url&gt;</small>");
      }
    } catch (e) {
      fail(e && e.message ? e.message : e);
    }
    if (loaded && flag("autoplay", false)) play(true);
    if (flag("orbit", false)) orbit(true);
    requestAnimationFrame(tick);
  }

  main();
})();
