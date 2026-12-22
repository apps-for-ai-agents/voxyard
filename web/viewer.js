(function () {
  "use strict";

  const params = new URLSearchParams(location.search);
  const has = (k) => params.has(k);
  const num = (k, d) => {
    const v = parseFloat(params.get(k));
    return Number.isFinite(v) ? v : d;
  };
  const flag = (k, d) => (has(k) ? !/^(0|false|no|off)$/i.test(params.get(k)) : d);

  const SKY_TOP = [150, 186, 222];
  const SKY_BOTTOM = [228, 234, 238];
  const showUi = flag("ui", true);
  const showAgents = flag("agents", true);

  const $ = (id) => document.getElementById(id);
  const canvas = $("gl");
  const ui = {
    info: $("info"),
    play: $("play"),
    playIcon: $("playicon"),
    slider: $("slider"),
    label: $("label"),
    orbit: $("orbit"),
    open: $("open"),
    file: $("file"),
    msg: $("msg"),
  };
  if (!showUi) document.body.classList.add("noui");

  const api = {
    ready: false,
    steps: 0,
    step: 0,
    label: "",
    error: null,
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
  };
  window.voxyard = api;

  let wasm = null;
  let gl = null;
  let prog = null;
  let sky = null;
  let atlasTex = null;
  const bufs = [];
  const counts = [0, 0];
  const cam = { yaw: num("yaw", 45), pitch: num("pitch", 30), dist: 40, scale: 10, zoom: num("zoom", 1), target: [0, 0, 0], radius: 20, ortho: flag("ortho", false) };
  let fitPts = null;
  let bounds = [0, 0, 0, 1, 1, 1];
  let loaded = false;
  let playing = false;
  let orbiting = false;
  let dirty = true;
  let lastTime = 0;
  let stepAcc = 0;
  let sortedEye = null;
  let worldName = "";

  const rad = (d) => (d * Math.PI) / 180;
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));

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
    return s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  }

  function b64bytes(s) {
    const bin = atob(s);
    const out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out;
  }

  function readText(len) {
    const n = len === undefined ? wasm.vx_text_len() : len;
    return new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, wasm.vx_text(), n));
  }

  async function wasmBytes() {
    if (window.VOXYARD_WASM_B64) return b64bytes(window.VOXYARD_WASM_B64);
    if (location.protocol === "file:") throw new Error("This page needs a web server. Open dist/viewer.html instead, or run python3 -m http.server in this folder.");
    const r = await fetch("voxyard.wasm");
    if (!r.ok) throw new Error("voxyard.wasm not found (" + r.status + ")");
    return new Uint8Array(await r.arrayBuffer());
  }

  function shader(type, src) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
    return s;
  }

  function program(vs, fs, attribs) {
    const p = gl.createProgram();
    gl.attachShader(p, shader(gl.VERTEX_SHADER, vs));
    gl.attachShader(p, shader(gl.FRAGMENT_SHADER, fs));
    attribs.forEach((a, i) => gl.bindAttribLocation(p, i, a));
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p));
    return p;
  }

  const VS = [
    "attribute vec3 aPos;",
    "attribute vec2 aUv;",
    "attribute vec4 aCol;",
    "uniform mat4 uMvp;",
    "varying vec2 vUv;",
    "varying vec4 vCol;",
    "void main(){gl_Position=uMvp*vec4(aPos,1.0);vUv=aUv;vCol=aCol;}",
  ].join("\n");

  const FS = [
    "#ifdef GL_FRAGMENT_PRECISION_HIGH",
    "precision highp float;",
    "#else",
    "precision mediump float;",
    "#endif",
    "uniform sampler2D uTex;",
    "uniform float uCut;",
    "uniform float uOpaque;",
    "varying vec2 vUv;",
    "varying vec4 vCol;",
    "void main(){vec4 t=texture2D(uTex,vUv);float a=t.a*vCol.a;if(a<uCut)discard;gl_FragColor=vec4(t.rgb*vCol.rgb,mix(a,1.0,uOpaque));}",
  ].join("\n");

  const SKY_VS = "attribute vec2 aPos;void main(){gl_Position=vec4(aPos,0.0,1.0);}";
  const SKY_FS = [
    "precision mediump float;",
    "uniform vec3 uTop;",
    "uniform vec3 uBottom;",
    "uniform float uH;",
    "void main(){float t=clamp(1.0-gl_FragCoord.y/uH,0.0,1.0);t=t*t*(3.0-2.0*t);gl_FragColor=vec4(mix(uTop,uBottom,t),1.0);}",
  ].join("\n");

  function initGl() {
    const opts = { antialias: true, alpha: false, depth: true, preserveDrawingBuffer: true, premultipliedAlpha: false };
    gl = canvas.getContext("webgl", opts) || canvas.getContext("experimental-webgl", opts);
    if (!gl) throw new Error("WebGL is not available in this browser.");
    prog = program(VS, FS, ["aPos", "aUv", "aCol"]);
    prog.uMvp = gl.getUniformLocation(prog, "uMvp");
    prog.uTex = gl.getUniformLocation(prog, "uTex");
    prog.uCut = gl.getUniformLocation(prog, "uCut");
    prog.uOpaque = gl.getUniformLocation(prog, "uOpaque");
    sky = program(SKY_VS, SKY_FS, ["aPos"]);
    sky.uTop = gl.getUniformLocation(sky, "uTop");
    sky.uBottom = gl.getUniformLocation(sky, "uBottom");
    sky.uH = gl.getUniformLocation(sky, "uH");
    sky.buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, sky.buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    for (let k = 0; k < 2; k++) bufs.push({ pos: gl.createBuffer(), uv: gl.createBuffer(), col: gl.createBuffer() });
    const aw = wasm.vx_atlas_w();
    const ah = wasm.vx_atlas_h();
    const ptr = wasm.vx_atlas();
    const px = new Uint8Array(wasm.memory.buffer, ptr, aw * ah * 4).slice();
    atlasTex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, atlasTex);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, aw, ah, 0, gl.RGBA, gl.UNSIGNED_BYTE, px);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  }

  function upload(kind) {
    const n = wasm.vx_count(kind);
    counts[kind] = n;
    const b = bufs[kind];
    const mem = wasm.memory.buffer;
    gl.bindBuffer(gl.ARRAY_BUFFER, b.pos);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(mem, wasm.vx_pos(kind), n * 3), gl.DYNAMIC_DRAW);
    gl.bindBuffer(gl.ARRAY_BUFFER, b.uv);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(mem, wasm.vx_uv(kind), n * 2), gl.DYNAMIC_DRAW);
    gl.bindBuffer(gl.ARRAY_BUFFER, b.col);
    gl.bufferData(gl.ARRAY_BUFFER, new Uint8Array(mem, wasm.vx_col(kind), n * 4), gl.DYNAMIC_DRAW);
  }

  function remesh() {
    wasm.vx_mesh(showAgents ? 1 : 0);
    upload(0);
    upload(1);
    sortedEye = null;
    dirty = true;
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

  function eye() {
    const { d } = basis();
    const t = cam.target;
    return [t[0] + d[0] * cam.dist, t[1] + d[1] * cam.dist, t[2] + d[2] * cam.dist];
  }

  function collectFitPoints() {
    const pts = [];
    for (let kind = 0; kind < 2; kind++) {
      const n = wasm.vx_count(kind);
      if (!n) continue;
      const pos = new Float32Array(wasm.memory.buffer, wasm.vx_pos(kind), n * 3);
      const stride = Math.max(1, Math.floor(n / 24000));
      for (let i = 0; i < n; i += stride) pts.push(pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]);
    }
    fitPts = new Float32Array(pts);
  }

  function extents() {
    const { f, r, u } = basis();
    const e = eye();
    let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity;
    const p = fitPts;
    for (let i = 0; i < p.length; i += 3) {
      const rx = p[i] - e[0], ry = p[i + 1] - e[1], rz = p[i + 2] - e[2];
      let x = rx * r[0] + ry * r[1] + rz * r[2];
      let y = rx * u[0] + ry * u[1] + rz * u[2];
      if (!cam.ortho) {
        const z = rx * f[0] + ry * f[1] + rz * f[2];
        if (z < 0.05) continue;
        x /= z;
        y /= z;
      }
      if (x < x0) x0 = x;
      if (x > x1) x1 = x;
      if (y < y0) y0 = y;
      if (y > y1) y1 = y;
    }
    if (!(x1 > x0)) return { x0: -1, x1: 1, y0: -1, y1: 1 };
    return { x0, x1, y0, y1 };
  }

  function uiPad() {
    return showUi ? 64 * (window.devicePixelRatio || 1) : 0;
  }

  function fit() {
    const b = bounds;
    cam.target = [(b[0] + b[3]) / 2, (b[1] + b[4]) / 2, (b[2] + b[5]) / 2];
    cam.radius = Math.max(1, Math.hypot(b[3] - b[0], b[4] - b[1], b[5] - b[2]) / 2);
    cam.dist = cam.ortho ? cam.radius * 3 + 16 : cam.radius * 2.4;
    if (!fitPts) return;
    const ex = extents();
    const W = canvas.width, H = canvas.height;
    const m = 0.06 * Math.min(W, H);
    cam.scale = Math.min((W - 2 * m) / Math.max(1e-4, ex.x1 - ex.x0), (H - 2 * m - uiPad()) / Math.max(1e-4, ex.y1 - ex.y0));
  }

  function viewProj() {
    const { f, r, u } = basis();
    const e = eye();
    const view = new Float32Array([r[0], u[0], -f[0], 0, r[1], u[1], -f[1], 0, r[2], u[2], -f[2], 0, -(r[0] * e[0] + r[1] * e[1] + r[2] * e[2]), -(u[0] * e[0] + u[1] * e[1] + u[2] * e[2]), f[0] * e[0] + f[1] * e[1] + f[2] * e[2], 1]);
    const near = Math.max(0.25, cam.dist - cam.radius * 1.3);
    const far = cam.dist + cam.radius * 1.3 + 8;
    const ex = extents();
    const cx = (ex.x0 + ex.x1) / 2;
    const cy = (ex.y0 + ex.y1) / 2;
    const W = canvas.width, H = canvas.height;
    const px = cam.scale * cam.zoom;
    const a = px / (W / 2);
    const bb = px / (H / 2);
    const oy = uiPad() / H;
    const P = new Float32Array(16);
    P[0] = a;
    P[5] = bb;
    if (cam.ortho) {
      P[12] = -a * cx;
      P[13] = -bb * cy + oy;
      P[10] = -2 / (far - near);
      P[14] = -(far + near) / (far - near);
      P[15] = 1;
    } else {
      P[8] = a * cx;
      P[9] = bb * cy - oy;
      P[10] = (far + near) / (near - far);
      P[11] = -1;
      P[14] = (2 * far * near) / (near - far);
    }
    return mat4mul(P, view);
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

  function resize() {
    const dpr = window.devicePixelRatio || 1;
    const w = Math.max(1, Math.round(canvas.clientWidth * dpr));
    const h = Math.max(1, Math.round(canvas.clientHeight * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
      if (loaded) fit();
      dirty = true;
    }
  }

  function bindMesh(kind) {
    const b = bufs[kind];
    gl.bindBuffer(gl.ARRAY_BUFFER, b.pos);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
    gl.bindBuffer(gl.ARRAY_BUFFER, b.uv);
    gl.vertexAttribPointer(1, 2, gl.FLOAT, false, 0, 0);
    gl.bindBuffer(gl.ARRAY_BUFFER, b.col);
    gl.vertexAttribPointer(2, 4, gl.UNSIGNED_BYTE, true, 0, 0);
  }

  function draw() {
    resize();
    dirty = false;
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.BLEND);
    gl.disable(gl.CULL_FACE);
    gl.useProgram(sky);
    gl.uniform3f(sky.uTop, SKY_TOP[0] / 255, SKY_TOP[1] / 255, SKY_TOP[2] / 255);
    gl.uniform3f(sky.uBottom, SKY_BOTTOM[0] / 255, SKY_BOTTOM[1] / 255, SKY_BOTTOM[2] / 255);
    gl.uniform1f(sky.uH, canvas.height);
    gl.bindBuffer(gl.ARRAY_BUFFER, sky.buf);
    gl.enableVertexAttribArray(0);
    gl.disableVertexAttribArray(1);
    gl.disableVertexAttribArray(2);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    if (!loaded) return;
    gl.clear(gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.depthMask(true);
    gl.enable(gl.CULL_FACE);
    gl.cullFace(gl.BACK);
    gl.frontFace(gl.CCW);
    gl.useProgram(prog);
    gl.uniformMatrix4fv(prog.uMvp, false, viewProj());
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, atlasTex);
    gl.uniform1i(prog.uTex, 0);
    gl.enableVertexAttribArray(0);
    gl.enableVertexAttribArray(1);
    gl.enableVertexAttribArray(2);
    if (counts[0] > 0) {
      gl.uniform1f(prog.uCut, 0.5);
      gl.uniform1f(prog.uOpaque, 1);
      bindMesh(0);
      gl.drawArrays(gl.TRIANGLES, 0, counts[0]);
    }
    if (counts[1] > 0) {
      const e = eye();
      if (!sortedEye || Math.hypot(e[0] - sortedEye[0], e[1] - sortedEye[1], e[2] - sortedEye[2]) > 0.2) {
        wasm.vx_sort(e[0], e[1], e[2]);
        upload(1);
        sortedEye = e;
      }
      gl.enable(gl.BLEND);
      gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ZERO, gl.ONE);
      gl.depthMask(false);
      gl.uniform1f(prog.uCut, 0.004);
      gl.uniform1f(prog.uOpaque, 0);
      bindMesh(1);
      gl.drawArrays(gl.TRIANGLES, 0, counts[1]);
      gl.depthMask(true);
      gl.disable(gl.BLEND);
    }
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
    api.label = cur + "/" + steps + " " + (cur > 0 ? action(cur - 1) : "start");
    ui.label.textContent = api.label;
    ui.label.title = api.label;
    ui.slider.max = String(steps);
    ui.slider.value = String(cur);
    ui.play.setAttribute("aria-label", playing ? "Pause" : "Play");
    ui.playIcon.setAttribute("d", playing ? "M2 1h3v10H2zM7 1h3v10H7z" : "M2 1l9 5-9 5z");
    ui.orbit.setAttribute("aria-pressed", orbiting ? "true" : "false");
  }

  function seek(n) {
    if (!loaded) return "";
    const target = clamp(Math.round(Number(n) || 0), 0, api.steps);
    if (target !== wasm.vx_cur()) {
      wasm.vx_seek(target);
      remesh();
    }
    updateUi();
    draw();
    return api.label;
  }

  function setYaw(deg) {
    cam.yaw = Number(deg) || 0;
    draw();
    return cam.yaw;
  }

  function setPitch(deg) {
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
    return cam.scale;
  }

  function frame() {
    draw();
    return api.label;
  }

  function play(on) {
    if (!loaded) return false;
    playing = on === undefined ? !playing : !!on;
    if (playing && wasm.vx_cur() >= api.steps) seek(0);
    stepAcc = 0;
    updateUi();
    return playing;
  }

  function orbit(on) {
    orbiting = on === undefined ? !orbiting : !!on;
    updateUi();
    return orbiting;
  }

  function loadText(text, name) {
    if (!wasm) return false;
    playing = false;
    const bytes = new TextEncoder().encode(String(text));
    const p = wasm.vx_alloc(bytes.length);
    new Uint8Array(wasm.memory.buffer, p, bytes.length).set(bytes);
    const n = wasm.vx_load(p, bytes.length);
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
    for (let k = 0; k < 6; k++) bounds[k] = wasm.vx_bounds(k);
    wasm.vx_mesh(showAgents ? 1 : 0);
    collectFitPoints();
    if (has("step")) wasm.vx_seek(clamp(Math.round(num("step", n)), 0, n));
    if (flag("autoplay", false)) wasm.vx_seek(0);
    remesh();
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
    if (window.VOXYARD_DEMO_B64) return { text: new TextDecoder().decode(b64bytes(window.VOXYARD_DEMO_B64)), name: "demo.vxy" };
    try {
      const r = await fetch("demo.vxy");
      if (r.ok) return { text: await r.text(), name: "demo.vxy" };
    } catch (e) {}
    return null;
  }

  function tick(t) {
    const dt = lastTime ? Math.min(0.1, (t - lastTime) / 1000) : 0;
    lastTime = t;
    if (loaded && playing) {
      const rate = clamp(api.steps / 15, 2, 20) * num("speed", 1);
      stepAcc += dt * rate;
      if (stepAcc >= 1) {
        const k = Math.floor(stepAcc);
        stepAcc -= k;
        const next = Math.min(api.steps, wasm.vx_cur() + k);
        wasm.vx_seek(next);
        remesh();
        if (next >= api.steps) playing = false;
        updateUi();
      }
    }
    if (orbiting) {
      cam.yaw = (cam.yaw + dt * num("orbitspeed", 14)) % 360;
      dirty = true;
    }
    if (dirty) draw();
    requestAnimationFrame(tick);
  }

  function bindInput() {
    let drag = null;
    canvas.addEventListener("pointerdown", (e) => {
      drag = { x: e.clientX, y: e.clientY };
      canvas.setPointerCapture(e.pointerId);
      canvas.classList.add("drag");
    });
    canvas.addEventListener("pointermove", (e) => {
      if (!drag) return;
      const dx = e.clientX - drag.x;
      const dy = e.clientY - drag.y;
      drag = { x: e.clientX, y: e.clientY };
      cam.yaw -= dx * 0.4;
      cam.pitch = clamp(cam.pitch + dy * 0.3, -5, 89);
      dirty = true;
    });
    const end = (e) => {
      drag = null;
      canvas.classList.remove("drag");
      if (e.pointerId !== undefined && canvas.hasPointerCapture(e.pointerId)) canvas.releasePointerCapture(e.pointerId);
    };
    canvas.addEventListener("pointerup", end);
    canvas.addEventListener("pointercancel", end);
    canvas.addEventListener(
      "wheel",
      (e) => {
        e.preventDefault();
        const k = Math.exp((e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY) * 0.0015);
        cam.zoom = clamp(cam.zoom / k, 0.2, 8);
        dirty = true;
      },
      { passive: false }
    );
    canvas.addEventListener("dblclick", () => {
      cam.zoom = 1;
      fit();
      dirty = true;
    });
    ui.play.addEventListener("click", () => play());
    ui.orbit.addEventListener("click", () => orbit());
    ui.slider.addEventListener("input", () => {
      playing = false;
      seek(parseInt(ui.slider.value, 10));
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
      dirty = true;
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
