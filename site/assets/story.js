import { fetchWorld, mountTown } from "./town.js";

const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
const ROOM = [-34, 70, 9, -26, 73, 12];
const LAST = 1.05;

function webgl() {
  try {
    const c = document.createElement("canvas");
    return !!(window.WebGLRenderingContext && (c.getContext("webgl2") || c.getContext("webgl")));
  } catch (e) {
    return false;
  }
}

export async function start() {
  if (!webgl() || !("DecompressionStream" in window)) return;
  await Promise.all([town(), lighthouse()]);
}

async function town() {
  const story = document.getElementById("story");
  const view = document.getElementById("view");
  const canvas = document.getElementById("town");
  const pin = document.getElementById("pin");
  const pintext = document.getElementById("pintext");
  const chip = document.getElementById("chip");
  const chipk = document.getElementById("chipk");
  const chipt = document.getElementById("chipt");
  const stepEl = document.getElementById("step");
  const beats = Array.from(document.querySelectorAll("#watch .beat"));
  let data;
  try {
    data = await fetchWorld(new URL("town.bin.gz", import.meta.url));
  } catch (e) {
    return;
  }
  const meta = data.meta;
  const spans = meta.spans;
  const spanOf = (i) => spans.find((s) => s[0] === i);
  const before = spans.filter((s) => s[0] < 517);
  const tCheck = before.length ? before[before.length - 1][2] + 0.024 : 0.95;
  const torch = spanOf(517);
  const tTorch = torch ? torch[1] : tCheck;
  const fixEnd = spanOf(523);
  const tPass = fixEnd ? fixEnd[2] : tTorch;
  let shownStep = -1;
  let api;
  let lastLabel = "";
  const onFrame = (a) => {
    const t = a.state.t;
    let idx = spans.length - 1;
    if (t < LAST - 0.01) {
      let lo = 0;
      let hi = spans.length - 1;
      while (lo < hi) {
        const m = (lo + hi + 1) >> 1;
        if (spans[m][1] <= t) lo = m;
        else hi = m - 1;
      }
      idx = lo;
    }
    const step = t <= 0.0005 ? -1 : spans[idx][0];
    if (step !== shownStep) {
      shownStep = step;
      const b = stepEl.querySelector("b");
      const s = stepEl.querySelector("span");
      if (step < 0) {
        b.textContent = "step 0 of " + meta.steps;
        s.textContent = "an empty hill on seed 3";
      } else {
        b.textContent = "step " + (step + 1) + " of " + meta.steps;
        s.textContent = meta.actions[step];
      }
    }
    const anchor = a.markerAnchor();
    if (anchor && pin.classList.contains("on")) pin.style.transform = "translate(" + anchor[0].toFixed(1) + "px," + anchor[1].toFixed(1) + "px)";
  };
  try {
    api = mountTown(canvas, data, { yaw: 45, pitch: 30, zoom: 1.1, orbit: !reduce, still: reduce, speed: 3.2, onFrame, onLost: () => view.classList.remove("live") });
  } catch (e) {
    return;
  }
  window.__town = api;
  if (reduce) api.setFollow(60);
  requestAnimationFrame(() => requestAnimationFrame(() => view.classList.add("live")));

  let phase = -1;
  const setPhase = (p) => {
    if (p === phase) return;
    phase = p;
    if (p >= 2) {
      api.setMarker(ROOM, p >= 3 ? [0.28, 0.76, 0.48] : [0.94, 0.3, 0.27]);
      pin.classList.add("on");
      pin.classList.toggle("ok", p >= 3);
      pintext.textContent = p >= 3 ? "lit: torch at -30 70 10" : "room_dark";
      chip.classList.add("on");
      chip.classList.toggle("fail", p === 2);
      chip.classList.toggle("pass", p >= 3);
      chipk.textContent = p >= 3 ? "PASS" : "FAIL";
      chipt.textContent = p >= 3 ? "0 errors, 30 warnings" : "2 errors, 34 warnings";
    } else {
      api.setMarker(null);
      pin.classList.remove("on");
      chip.classList.remove("on", "fail", "pass");
    }
  };

  const update = () => {
    const vh = innerHeight;
    const sr = story.getBoundingClientRect();
    const wr = document.getElementById("watch").getBoundingClientRect();
    const watching = wr.top < vh * 0.72 && sr.bottom > vh * 0.3;
    story.classList.toggle("watching", watching);
    let target = LAST;
    let p = -1;
    if (watching) {
      const loc = beats.map((b) => {
        const r = b.getBoundingClientRect();
        return Math.min(1, Math.max(0, (vh * 0.62 - r.top) / Math.max(1, r.height)));
      });
      if (loc[3] > 0) {
        target = tCheck + Math.min(1, loc[3] / 0.7) * (LAST - tCheck);
        p = target < tPass ? 2 : 3;
      } else if (loc[2] > 0) {
        p = 2;
        target = tCheck;
      } else if (loc[1] > 0) {
        p = 1;
        target = Math.min(1, loc[1] / 0.92) * tCheck;
      } else {
        p = 0;
        target = LAST * (1 - Math.min(1, loc[0] / 0.8));
      }
    }
    setPhase(p);
    api.setBuild(target);
  };
  let pending = false;
  addEventListener(
    "scroll",
    () => {
      if (pending) return;
      pending = true;
      requestAnimationFrame(() => {
        pending = false;
        update();
      });
    },
    { passive: true }
  );
  addEventListener("resize", update);
  update();
  new IntersectionObserver((es) => api.setVisible(es[0].isIntersecting), { threshold: 0 }).observe(story);
}

async function lighthouse() {
  const fig = document.getElementById("lh");
  const canvas = document.getElementById("lhc");
  if (!fig || !canvas) return;
  await new Promise((res) => {
    const o = new IntersectionObserver(
      (es) => {
        if (es[0].isIntersecting) {
          o.disconnect();
          res();
        }
      },
      { rootMargin: "60% 0px" }
    );
    o.observe(fig);
  });
  let data;
  try {
    data = await fetchWorld(new URL("lighthouse.bin.gz", import.meta.url));
  } catch (e) {
    return;
  }
  let api;
  try {
    api = mountTown(canvas, data, { yaw: 30, pitch: 26, orbit: !reduce, still: reduce, speed: 5, build: reduce ? LAST : 0, frame: 0.6, fade: [0.36, 0.62], quality: "low" });
  } catch (e) {
    return;
  }
  window.__lh = api;
  let built = reduce;
  const vis = new IntersectionObserver(
    (es) => {
      const on = es[0].isIntersecting;
      api.setVisible(on);
      if (on && !built && es[0].intersectionRatio > 0.45) {
        built = true;
        api.setFollow(0.55);
        api.setBuild(LAST);
      }
    },
    { threshold: [0, 0.45, 0.8] }
  );
  vis.observe(fig);
  requestAnimationFrame(() => requestAnimationFrame(() => fig.classList.add("on")));
}
