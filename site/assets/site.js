window.__site = 1;
document.documentElement.classList.add("js");
const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
const fine = matchMedia("(hover: hover) and (pointer: fine)").matches;

const io = new IntersectionObserver(
  (es) => {
    for (const e of es) {
      if (e.isIntersecting) {
        e.target.classList.add("in");
        io.unobserve(e.target);
      }
    }
  },
  { rootMargin: "0px 0px -12% 0px", threshold: 0.08 }
);
document.querySelectorAll(".rv, .code.seq, .nums").forEach((el) => io.observe(el));

document.querySelectorAll(".code.seq pre").forEach((pre) => {
  pre.querySelectorAll(".ln").forEach((ln, i) => (ln.style.transitionDelay = 0.25 + i * 0.16 + "s"));
});

document.querySelectorAll(".bar").forEach((b) => {
  const w = parseFloat(b.style.getPropertyValue("--w")) / 100 || 1;
  const fl = b.querySelector(".fl");
  if (fl) fl.style.setProperty("--d", Math.max(0.35, 1.9 * w).toFixed(2) + "s");
});

document.querySelectorAll("[data-copy]").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const pre = btn.parentElement.querySelector("pre");
    const text = Array.from(pre.querySelectorAll(".ln")).map((l) => l.textContent).join("\n") || pre.textContent;
    try {
      await navigator.clipboard.writeText(text.trim() + "\n");
      btn.textContent = "Copied";
    } catch (e) {
      btn.textContent = "Select and copy";
    }
    setTimeout(() => (btn.textContent = "Copy"), 1800);
  });
});

document.querySelectorAll(".faq details").forEach((d) => {
  const s = d.querySelector("summary");
  const a = d.querySelector(".ans");
  if (!s || !a || reduce) return;
  s.addEventListener("click", (ev) => {
    ev.preventDefault();
    if (d.open) {
      const h = a.offsetHeight;
      a.animate([{ height: h + "px", opacity: 1 }, { height: "0px", opacity: 0 }], { duration: 320, easing: "cubic-bezier(.22,.8,.24,1)" }).onfinish = () => (d.open = false);
    } else {
      d.open = true;
      const h = a.offsetHeight;
      a.animate([{ height: "0px", opacity: 0 }, { height: h + "px", opacity: 1 }], { duration: 420, easing: "cubic-bezier(.22,.8,.24,1)" });
    }
  });
});

if (fine && !reduce) {
  document.querySelectorAll("[data-tilt]").forEach((card) => {
    const pic = card.querySelector(".pic");
    if (!pic) return;
    card.addEventListener("pointermove", (e) => {
      const r = pic.getBoundingClientRect();
      const x = (e.clientX - r.left) / r.width - 0.5;
      const y = (e.clientY - r.top) / r.height - 0.5;
      pic.style.setProperty("--ry", (x * 7).toFixed(2) + "deg");
      pic.style.setProperty("--rx", (-y * 5).toFixed(2) + "deg");
    });
    card.addEventListener("pointerleave", () => {
      pic.style.setProperty("--ry", "0deg");
      pic.style.setProperty("--rx", "0deg");
    });
  });
}

const scrollers = [];
const par = Array.from(document.querySelectorAll("[data-tilt] .pic img, .build .pic img"));
if (par.length && !reduce)
  scrollers.push(() => {
    const vh = innerHeight;
    for (const img of par) {
      const r = img.parentElement.getBoundingClientRect();
      if (r.bottom < -100 || r.top > vh + 100) continue;
      const k = (r.top + r.height / 2 - vh / 2) / vh;
      img.style.setProperty("--py", (-k * 26).toFixed(1) + "px");
    }
  });

const fx = document.getElementById("checkfx");
if (fx) {
  const after = fx.querySelector(".shot .a");
  const shot = fx.querySelector(".shot");
  const report = document.getElementById("report");
  let fixed = null;
  scrollers.push(() => {
    const r = fx.getBoundingClientRect();
    const vh = innerHeight;
    const p = Math.min(1, Math.max(0, (vh * 0.62 - r.top) / Math.max(1, r.height * 0.9)));
    const k = reduce ? (p > 0.55 ? 1 : 0) : Math.min(1, Math.max(0, (p - 0.42) / 0.3));
    if (after) after.style.opacity = k.toFixed(3);
    const now = k > 0.5;
    if (now !== fixed) {
      fixed = now;
      shot.classList.toggle("fixed", now);
      report.classList.toggle("fixed", now);
    }
  });
}

let ticking = false;
const onScroll = () => {
  if (ticking) return;
  ticking = true;
  requestAnimationFrame(() => {
    ticking = false;
    for (const f of scrollers) f();
  });
};
if (scrollers.length) {
  addEventListener("scroll", onScroll, { passive: true });
  addEventListener("resize", onScroll);
  onScroll();
}

if (document.getElementById("story")) {
  const evs = ["pointermove", "pointerdown", "touchstart", "wheel", "scroll", "keydown"];
  let go = false;
  const run = () => import("./story.js").then((m) => m.start()).catch(() => {});
  const start = () => {
    if (go) return;
    go = true;
    evs.forEach((e) => removeEventListener(e, start, true));
    if (document.readyState === "complete") run();
    else addEventListener("load", run, { once: true });
  };
  evs.forEach((e) => addEventListener(e, start, { capture: true, passive: true }));
  const fallback = () => setTimeout(start, 6000);
  if (document.readyState === "complete") fallback();
  else addEventListener("load", fallback, { once: true });
}
