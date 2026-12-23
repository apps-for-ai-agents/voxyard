#!/usr/bin/env python3
import argparse
import json
import math
import os
import re
import shlex
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

from PIL import Image, ImageChops

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import compose
import replay
import session

W, H = 1920, 1080
SCENE = (W, H - compose.PANEL)


def mmss(t):
    t = max(0, int(round(t)))
    return f"{t // 60}:{t % 60:02d}"


def duration_text(ms):
    s = (ms or 0) / 1000
    if s < 60:
        return f"{s:.0f} s"
    return f"{int(s // 60)} min {int(round(s % 60))} s"


def final_state(steps):
    cells = {}
    for st in steps:
        for x, y, z, block, placed in st.get("set", []):
            cells[(x, y, z)] = (block, placed)
    return cells


def build_region(steps, pad_frac, pad_min, depth):
    pts = [p for p, (b, placed) in final_state(steps).items() if placed and b != "air"]
    if not pts:
        sys.exit("the session placed no blocks")
    lo = [min(p[k] for p in pts) for k in range(3)]
    hi = [max(p[k] for p in pts) for k in range(3)]
    ys = sorted(p[1] for p in pts)
    ground = ys[len(ys) // 10]
    ext = max(hi[0] - lo[0], hi[2] - lo[2]) + 1
    pad = max(pad_min, int(round(ext * pad_frac)))
    return [lo[0] - pad, max(1, ground - depth), lo[2] - pad, hi[0] + pad, min(127, hi[1] + 2), hi[2] + pad]


class Renderer:
    def __init__(self, binary, world, region, pitch, extra, cache):
        self.binary, self.world, self.region, self.pitch, self.extra, self.cache = binary, world, region, pitch, extra, cache
        os.makedirs(cache, exist_ok=True)
        self.cams = {}

    def raw(self, out, size, step, yaw, checks, cam, region=None):
        center, scale = cam
        cmd = [self.binary, "render", self.world, out, "--size", f"{size[0]}x{size[1]}", "--yaw", f"{yaw:.3f}", "--pitch", str(self.pitch), "--region", *map(str, region or self.region), "--agents", "--no-banner", "--center", *(f"{v:.4f}" for v in center), "--scale", f"{scale:.5f}"]
        if step is not None:
            cmd += ["--step", str(step)]
        if not checks:
            cmd += ["--no-checks"]
        cmd += self.extra
        r = subprocess.run(cmd, capture_output=True, text=True)
        if r.returncode not in (0, 1) or not os.path.exists(out):
            sys.exit(f"render failed: {' '.join(cmd)}\n{r.stderr}")

    def path(self, size, step, yaw, checks, cam):
        return os.path.join(self.cache, f"r_{cam}_{size[0]}x{size[1]}_{'end' if step is None else step}_{yaw:.3f}_{int(checks)}.png")

    def job(self, size, step, yaw, checks, cam):
        out = self.path(size, step, yaw, checks, cam)
        if not os.path.exists(out):
            self.raw(out, size, step, yaw, checks, self.cams[cam])
        return out

    def run(self, jobs, workers):
        with ThreadPoolExecutor(max_workers=workers) as ex:
            list(ex.map(lambda j: self.job(*j), jobs))

    def get(self, size, step, yaw, checks, cam):
        return Image.open(self.path(size, step, yaw, checks, cam)).convert("RGB")

    def extents(self, size, yaws):
        lo, hi = self.region[:3], self.region[3:]
        c0 = [(lo[k] + hi[k] + 1) / 2.0 for k in range(3)]
        diag = math.sqrt(sum((hi[k] + 1 - lo[k]) ** 2 for k in range(3)))
        s0 = 0.9 * min(size) / diag
        out = []
        for y in yaws:
            p = os.path.join(self.cache, f"probe_{size[0]}x{size[1]}_{y:.3f}.png")
            self.raw(p, size, None, y, False, (c0, s0))
            img = Image.open(p).convert("RGB")
            bb = content_mask(img, edge_sky(img)).getbbox()
            w, h = size
            out.append(((bb[0] - w / 2) / s0, (bb[2] - w / 2) / s0, (h / 2 - bb[3]) / s0, (h / 2 - bb[1]) / s0))
        return c0, out

    def solve(self, name, size, yaws, rect, recenter):
        c0, ext = self.extents(size, yaws)
        w, h = size
        rw, rh = rect[2] - rect[0], rect[3] - rect[1]
        rx, ry = (rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0
        yb = min(e[2] for e in ext)
        yt = max(e[3] for e in ext)
        if recenter:
            xl, xr = ext[0][0], ext[0][1]
            s = min(rw / (xr - xl), rh / (yt - yb))
            sx = (xl + xr) / 2.0 - (rx - w / 2.0) / s
        else:
            hx = max(max(abs(e[0]), abs(e[1])) for e in ext)
            s = min(rw / 2.0 / hx, rh / (yt - yb))
            sx = -(rx - w / 2.0) / s
        sy = (yb + yt) / 2.0 - (h / 2.0 - ry) / s
        t = math.radians(yaws[0])
        c = [c0[0] + sx * math.cos(t), c0[1] + sy / math.cos(math.radians(self.pitch)), c0[2] - sx * math.sin(t)]
        self.cams[name] = (c, s)
        return c, s


def edge_sky(img):
    w, h = img.size
    cols = Image.new("RGB", (2, h))
    cols.paste(img.crop((0, 0, 1, h)), (0, 0))
    cols.paste(img.crop((w - 1, 0, w, h)), (1, 0))
    return cols.resize((w, h), Image.BILINEAR)


def content_mask(img, sky):
    diff = ImageChops.difference(img, sky)
    r, g, b = diff.split()
    m = ImageChops.lighter(ImageChops.lighter(r, g), b)
    return m.point(lambda v: 255 if v > 10 else 0)


COORDS = re.compile(r"\s*(?:\b(?:at|from|to)\s*)?\(-?\d+,-?\d+,-?\d+\)(?:-\(-?\d+,-?\d+,-?\d+\))?,?")


def plural(n, word):
    return f"{n} {word}{'' if n == 1 else 's'}"


def check_line(res):
    counts = f"{plural(res['errors'], 'error')}, {plural(res['warnings'], 'warning')}"
    sev = "error" if res["errors"] else "warning"
    pick = [i for i in res["issues"] if i[0] == sev]
    if not pick:
        return counts
    kind, msg = pick[0][1], " ".join(COORDS.sub("", pick[0][2]).split())
    return f"{counts}  \u00b7  {kind}: {msg}"


POINT = re.compile(r"\((-?\d+),(-?\d+),(-?\d+)\)")


def error_focus(res):
    pts = []
    for sev, kind, msg in res["issues"]:
        if sev == "error":
            m = POINT.search(msg)
            if m:
                pts.append([int(v) + 0.5 for v in m.groups()])
    if not pts:
        return None
    c = [sum(p[k] for p in pts) / len(pts) for k in range(3)]
    spread = max(math.dist(p, q) for p in pts for q in pts)
    return (tuple(c), spread)


def zoom_cam(scene, focus, zoom):
    c, s = scene
    pt, spread = focus
    z = zoom if spread <= 0 else min(zoom, SCENE[0] / (s * spread * 1.6))
    return list(pt), s * max(1.3, z)


def view_cam(scene, view, zoom):
    fa, fb, t = view
    a = scene if fa is None else zoom_cam(scene, fa, zoom)
    b = scene if fb is None else zoom_cam(scene, fb, zoom)
    e = t * t * (3 - 2 * t)
    return [a[0][k] + (b[0][k] - a[0][k]) * e for k in range(3)], a[1] * (b[1] / a[1]) ** e


def verdict_of(res):
    if not res["pass"] or res["errors"]:
        return "FAIL"
    return "WARN" if res["warnings"] else "PASS"


def history_entry(call):
    if call["name"] == "check":
        res = session.check_result(call["result"])
        return ("check", f"{'PASS' if res['pass'] else 'FAIL'}  {plural(res['errors'], 'error')}, {plural(res['warnings'], 'warning')}")
    tool, text, more = session.caption(call)
    if more > 0:
        text += f"   (+{more} more)"
    return (tool, text)


def plan(sess, calls, steps, args, total_s):
    fps = args.fps
    fin_epoch = max(c["epoch"] for c in calls) if calls else 0
    fin = [c for c in calls if c["epoch"] == fin_epoch]
    beats = []
    prev_check = None
    checks = [c for c in fin if c["name"] == "check"]
    for c in fin:
        if c["name"] in ("act", "build", "fill") and c["s1"] > c["s0"]:
            blocks = sum(len(steps[k].get("set", [])) for k in range(c["s0"], c["s1"]))
            beats.append({"type": "build", "call": c, "w": 1.0 + math.log2(1 + blocks)})
        elif c["name"] == "check":
            res = session.check_result(c["result"])
            v = verdict_of(res)
            sig = (v, res["errors"], res["warnings"])
            last = c is checks[-1]
            if prev_check is None or sig != prev_check or last:
                secs = {"FAIL": args.fail_hold, "WARN": args.warn_hold, "PASS": args.pass_hold}[v]
                beats.append({"type": "check", "call": c, "verdict": v, "line": check_line(res), "n": max(2, round(secs * fps))})
            prev_check = sig
    first_build = next((b for b in beats if b["type"] == "build"), None)
    if first_build is None:
        sys.exit("no build steps in the final world")
    total_frames = round(args.replay * fps)
    intro_n = round(args.intro * fps)
    fixed = intro_n + sum(b["n"] for b in beats if b["type"] == "check")
    budget = max(len([b for b in beats if b["type"] == "build"]) // 3 + 1, total_frames - fixed)
    wsum = sum(b["w"] for b in beats if b["type"] == "build")
    acc = 0.0
    done = 0
    for b in beats:
        if b["type"] == "build":
            acc += budget * b["w"] / wsum
            b["n"] = round(acc) - done
            done += b["n"]
    frames = []
    hist = []
    ci = 0
    order = {c["i"]: k for k, c in enumerate(fin)}

    def upto(call):
        nonlocal ci
        while ci < len(fin) and order[fin[ci]["i"]] <= order[call["i"]]:
            hist.append(history_entry(fin[ci]))
            ci += 1

    def frame(step, call, view, checks_on=False, badge=None):
        frames.append({"kind": "replay", "step": step, "checks": checks_on, "history": list(hist[-3:]), "counter": f"tool call {call['i'] + 1} of {len(calls)}", "clock": f"{mmss(call['rel'])} / {mmss(total_s)}", "badge": badge, "view": view})

    pre = [c for c in fin if order[c["i"]] < order[first_build["call"]["i"]]]
    if pre:
        upto(pre[-1])
    for k in range(intro_n):
        frame(first_build["call"]["s0"], pre[-1] if pre else first_build["call"], (None, None, 0.0))
    cur = None
    for b in beats:
        c = b["call"]
        upto(c)
        if b["type"] == "build":
            n = b["n"]
            for k in range(1, n + 1):
                frame(c["s0"] + math.ceil((c["s1"] - c["s0"]) * k / n), c, (cur, cur, 1.0))
            continue
        n = b["n"]
        ramp = min(4, max(1, n // 3))
        badge = (b["verdict"], b["line"])
        if b["verdict"] == "FAIL" and args.zoom > 1:
            target = error_focus(session.check_result(c["result"]))
            if target:
                for k in range(n):
                    frame(c["s0"], c, (cur, target, min(1.0, (k + 1) / ramp)), True, badge)
                cur = target
                continue
        if cur is not None:
            for k in range(n):
                t = max(0.0, (k - (n - ramp) + 1) / ramp)
                frame(c["s0"], c, (cur, None, t), False, badge)
            cur = None
            continue
        for k in range(n):
            frame(c["s0"], c, (None, None, 0.0), b["verdict"] != "PASS", badge)
    return frames, checks


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("session")
    ap.add_argument("--out", default=os.path.join(HERE, "..", "hero-out"))
    ap.add_argument("--bin", default=os.environ.get("VOXYARD", os.path.join(HERE, "..", "..", "target", "release", "voxyard")))
    ap.add_argument("--fps", type=int, default=12)
    ap.add_argument("--hero", type=float, default=2.5)
    ap.add_argument("--intro", type=float, default=0.5)
    ap.add_argument("--replay", type=float, default=7.0)
    ap.add_argument("--orbit", type=float, default=3.0)
    ap.add_argument("--orbit-deg", type=float, default=70.0)
    ap.add_argument("--fail-hold", type=float, default=1.4)
    ap.add_argument("--warn-hold", type=float, default=1.0)
    ap.add_argument("--pass-hold", type=float, default=0.9)
    ap.add_argument("--zoom", type=float, default=2.2)
    ap.add_argument("--yaw", type=float, default=45.0)
    ap.add_argument("--pitch", type=float, default=30.0)
    ap.add_argument("--pad", type=float, default=0.06)
    ap.add_argument("--pad-min", type=int, default=3)
    ap.add_argument("--depth", type=int, default=5)
    ap.add_argument("--region", type=int, nargs=6)
    ap.add_argument("--render-args", default="")
    ap.add_argument("--brand", default="voxyard")
    ap.add_argument("--gif-width", type=int, default=960)
    ap.add_argument("--gif-colors", type=int, default=192)
    ap.add_argument("--workers", type=int, default=16)
    ap.add_argument("--allow-mismatch", action="store_true")
    first = ap.parse_args()
    cfg = os.path.join(first.session, "hero.json")
    if os.path.exists(cfg):
        ap.set_defaults(**{k.replace("-", "_"): v for k, v in json.load(open(cfg, encoding="utf-8")).items()})
    args = ap.parse_args()

    sdir = os.path.abspath(args.session)
    out = os.path.abspath(args.out)
    os.makedirs(out, exist_ok=True)
    binary = os.path.abspath(args.bin)
    world = os.path.join(sdir, "world.vxy")
    start = os.path.join(sdir, "start.vxy")
    prompt = open(os.path.join(sdir, "task.txt"), encoding="utf-8").read().strip()
    sess = session.load(os.path.join(sdir, "transcript.jsonl"))
    calls = sess["calls"]
    rep = replay.run(binary, start, calls, os.path.join(out, "replay"), world)
    print(json.dumps({"replay_steps": rep["steps"], "matches_session_world": rep["matches"], "epochs": rep["epoch"]}))
    if not rep["matches"] and not args.allow_mismatch:
        sys.exit("replaying the transcript with this binary does not give the session's world.vxy; record the session again with this binary or pass --allow-mismatch")
    steps = json.load(open(world, encoding="utf-8"))["steps"]
    region = args.region or build_region(steps, args.pad, args.pad_min, args.depth)
    total_s = (sess["duration_ms"] or 0) / 1000
    frames, checks = plan(sess, calls, steps, args, total_s)
    model = session.model_label(sess["model"])
    last = session.check_result(checks[-1]["result"]) if checks else None
    fv = verdict_of(last) if last else None

    n_orbit = round(args.orbit * args.fps)
    yaws = [args.yaw + args.orbit_deg * (0.5 - 0.5 * math.cos(math.pi * k / max(1, n_orbit - 1))) for k in range(n_orbit)]
    r = Renderer(binary, world, region, args.pitch, shlex.split(args.render_args), os.path.join(out, "renders"))
    social_size = (1920, 960)
    sw, sh = SCENE
    probe_yaws = yaws[:: max(1, len(yaws) // 8)] + [yaws[-1]]
    r.solve("scene", SCENE, probe_yaws, (40, 64, sw - 40, sh - 12), False)
    band = compose.prompt_layout(W, prompt, args.brand)[1]
    r.solve("hero", (W, H), [args.yaw], (60, band + 24, W - 60, H - 150), True)
    r.solve("social", social_size, [args.yaw], (60, band + 20, social_size[0] - 60, social_size[1] - 150), True)
    names = {}
    for f in frames:
        cam = view_cam(r.cams["scene"], f["view"], args.zoom)
        key = (tuple(round(v, 3) for v in cam[0]), round(cam[1], 4))
        if key not in names:
            names[key] = "scene" if f["view"] == (None, None, 0.0) else f"v{len(names)}"
            r.cams.setdefault(names[key], cam)
        f["cam"] = names[key]
    jobs = {(SCENE, f["step"], args.yaw, f["checks"], f["cam"]) for f in frames}
    jobs |= {(SCENE, None, y, False, "scene") for y in yaws}
    jobs |= {((W, H), None, args.yaw, False, "hero"), (social_size, None, args.yaw, False, "social")}
    r.run(sorted(jobs, key=lambda j: (j[4], j[0], -1 if j[1] is None else j[1], j[2], j[3])), args.workers)

    fdir = os.path.join(out, "frames")
    shutil.rmtree(fdir, ignore_errors=True)
    os.makedirs(fdir)
    idx = 0

    def emit(img):
        nonlocal idx
        img.save(os.path.join(fdir, f"f{idx:04d}.png"))
        idx += 1

    cost = sess["cost"] or 0.0
    vcolor = {"PASS": compose.GREEN, "WARN": compose.GREEN, "FAIL": compose.RED}.get(fv, compose.INK)
    vword = {"PASS": "PASS", "WARN": "PASS", "FAIL": "FAIL"}.get(fv, "not run")
    headline = f"Claude Code ({model}), unscripted"
    sub = [(f"{duration_text(sess['duration_ms'])}, ${cost:.2f}  \u00b7  {len(calls)} tool calls  \u00b7  ", (214, 220, 230)), ("check: ", (214, 220, 230)), (vword, vcolor)]

    hero = r.get((W, H), None, args.yaw, False, "hero")
    compose.hero_overlay(hero, prompt, headline, sub, args.brand)
    hero.save(os.path.join(out, "hero-frame0.png"))
    for _ in range(round(args.hero * args.fps)):
        emit(hero)

    social = r.get(social_size, None, args.yaw, False, "social")
    compose.hero_overlay(social, prompt, headline, sub, args.brand)
    social.resize((1280, 640), Image.LANCZOS).save(os.path.join(out, "social-preview.png"))

    speed = max(1, round(total_s / max(0.1, args.replay + args.intro)))
    for f in frames:
        canvas = Image.new("RGB", (W, H), compose.PANEL_BG)
        canvas.paste(r.get(SCENE, f["step"], args.yaw, f["checks"], f["cam"]), (0, 0))
        compose.replay_chips(canvas, speed, f["clock"])
        compose.panel_calls(canvas, f["history"], f["counter"])
        if f["badge"]:
            compose.check_badge(canvas, *f["badge"])
        emit(canvas)

    detail = f"Claude Code ({model}), unscripted  \u00b7  {duration_text(sess['duration_ms'])}, ${cost:.2f}  \u00b7  {len(calls)} tool calls"
    final_text = vword
    if last:
        final_text = f"{vword}  {plural(last['errors'], 'error')}, {plural(last['warnings'], 'warning')}"
    for y in yaws:
        canvas = Image.new("RGB", (W, H), compose.PANEL_BG)
        canvas.paste(r.get(SCENE, None, y, False, "scene"), (0, 0))
        compose.final_panel(canvas, final_text, vcolor, detail)
        emit(canvas)

    src = os.path.join(fdir, "f%04d.png")
    mp4 = os.path.join(out, "hero.mp4")
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-framerate", str(args.fps), "-i", src, "-vf", f"fps={args.fps * 2}", "-c:v", "libx264", "-preset", "slow", "-crf", "18", "-pix_fmt", "yuv420p", "-movflags", "+faststart", mp4], check=True)
    gw = args.gif_width
    gh = round(gw * H / W / 2) * 2
    pal = os.path.join(out, "palette.png")
    gif = os.path.join(out, "hero.gif")
    scale = f"scale={gw}:{gh}:flags=lanczos"
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-framerate", str(args.fps), "-i", src, "-vf", f"{scale},palettegen=max_colors={args.gif_colors}:stats_mode=full", pal], check=True)
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-framerate", str(args.fps), "-i", src, "-i", pal, "-lavfi", f"[0:v]{scale}[v];[v][1:v]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle", "-loop", "0", gif], check=True)
    info = {
        "gif": gif, "gif_bytes": os.path.getsize(gif), "gif_size": [gw, gh],
        "mp4": mp4, "mp4_bytes": os.path.getsize(mp4),
        "frames": idx, "fps": args.fps, "seconds": idx / args.fps,
        "region": region, "model": sess["model"], "duration_s": total_s, "cost_usd": cost,
        "tool_calls": len(calls), "final_check": fv, "speed": speed, "cameras": r.cams,
    }
    json.dump(info, open(os.path.join(out, "hero.json"), "w"), indent=1)
    print(json.dumps(info))


if __name__ == "__main__":
    main()
