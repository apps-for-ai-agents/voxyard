#!/usr/bin/env python3
import functools
import http.server
import json
import os
import re
import shutil
import subprocess
import sys
import threading

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
BIN = os.environ.get("VOXYARD", os.path.join(ROOT, "target", "release", "voxyard" + (".exe" if os.name == "nt" else "")))
OUT = os.path.join(HERE, "out")
FRAMES = os.path.join(OUT, "frames")
W, H = 640, 480
FPS = 12
YAW = 40
SWEEP = float(os.environ.get("VOXYARD_SWEEP", "110"))
ZOOM = float(os.environ.get("VOXYARD_ZOOM", "1.2"))


def run(*args):
    r = subprocess.run([BIN, *args], capture_output=True, text=True)
    if r.returncode not in (0, 1):
        sys.exit(r.stderr)
    return r.stdout


def steps(world):
    lines = run("steps", world).strip().splitlines()
    out = []
    for ln in lines:
        m = re.match(r"\s*(\d+) t=(\d+)\s+(\d+)\s+(.*)", ln)
        out.append((int(m.group(1)), int(m.group(3)), m.group(4)))
    return out


def render(world, path, step, region, caption=None):
    args = ["render", world, path, "--size", f"{W}x{H}", "--yaw", str(YAW), "--pitch", "30", "--step", str(step), "--region", *map(str, region), "--agents"]
    if caption:
        args += ["--no-checks", "--caption", caption]
    run(*args)


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


def viewer_frames(world, first_index, count, yaw0, yaw1):
    os.makedirs(os.path.join(OUT, "site"), exist_ok=True)
    handler = functools.partial(Quiet, directory=ROOT)
    httpd = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    port = httpd.server_address[1]
    t = threading.Thread(target=httpd.serve_forever, daemon=True)
    t.start()
    rel = os.path.relpath(world, ROOT).replace(os.sep, "/")
    from playwright.sync_api import sync_playwright

    with sync_playwright() as p:
        b = p.chromium.launch(args=["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"])
        pg = b.new_page(viewport={"width": W, "height": H}, device_scale_factor=1)
        pg.goto(f"http://127.0.0.1:{port}/web/index.html?world=/{rel}&yaw={yaw0}&pitch=30&zoom={ZOOM}&ortho=1")
        pg.wait_for_function("window.voxyard && (window.voxyard.ready || window.voxyard.error)", timeout=60000)
        err = pg.evaluate("window.voxyard.error")
        if err:
            sys.exit(f"viewer error: {err}")
        pg.evaluate("window.voxyard.seek(window.voxyard.steps)")
        for i in range(count):
            yaw = yaw0 + (yaw1 - yaw0) * i / max(1, count - 1)
            pg.evaluate(f"window.voxyard.setYaw({yaw})")
            pg.evaluate("window.voxyard.frame()")
            pg.screenshot(path=os.path.join(FRAMES, f"f{first_index + i:04d}.png"))
        b.close()
    httpd.shutdown()


def first_build(st):
    return min(i for i, n, a in st if a.startswith("build"))


def main():
    os.makedirs(OUT, exist_ok=True)
    seed = os.environ.get("VOXYARD_SEED", "19")
    env = dict(os.environ, VOXYARD_SEED=seed, VOXYARD=BIN)
    r = subprocess.run([sys.executable, os.path.join(HERE, "agent.py"), OUT], env=env, capture_output=True, text=True)
    open(os.path.join(OUT, "agent-log.txt"), "w").write(r.stdout + r.stderr)
    if r.returncode != 0:
        sys.exit("demo agent failed, see out/agent-log.txt")
    world = os.path.join(OUT, "demo.vxy")
    st = steps(world)
    total = len(st)
    built = max(i for i, n, a in st if a.startswith("build"))
    m = re.search(r"region \((-?\d+),(-?\d+),(-?\d+)\)-\((-?\d+),(-?\d+),(-?\d+)\)", run("render", world, os.path.join(OUT, "final.png"), "--size", f"{W}x{H}", "--agents"))
    region = [int(v) for v in m.groups()]
    shutil.rmtree(FRAMES, ignore_errors=True)
    os.makedirs(FRAMES)
    fills = [i for i, n, a in st if a.startswith("fill") and i < first_build(st)]
    layers = [(i, a) for i, n, a in st if a.startswith("build")]
    fixes = [(i, a) for i, n, a in st if i > built]
    door = [i for i, a in fixes if " stairs " in f" {a} " or "rubble" in a]
    roof = [i for i, a in fixes if "thatch" in a]
    plan = [(0, "an agent picks a build site")] * 5 + [(1, "an agent picks a build site")] * 5
    for i in fills:
        plan += [(i, "plinth: fill rubble")] * 3
    for i, a in layers:
        k = a.split("layer ")[-1]
        plan += [(i, f"build from blueprint: layer {k}")] * 3
    plan += [(built, None)] * 18
    for i in door:
        plan += [(i, "fix 1: stairs up to the door")] * 2
    plan += [(door[-1], None)] * 7
    for i in roof[:-1]:
        plan += [(i, "fix 2: patch the roof")] * 3
    plan += [(total, None)] * 14
    for f, (k, cap) in enumerate(plan):
        render(world, os.path.join(FRAMES, f"f{f:04d}.png"), k, region, cap)
    n_view = FPS * 10 - len(plan)
    viewer_frames(world, len(plan), max(n_view, FPS * 2), YAW, YAW + SWEEP)
    gif = os.path.join(OUT, "demo.gif")
    pal = os.path.join(OUT, "palette.png")
    src = os.path.join(FRAMES, "f%04d.png")
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-framerate", str(FPS), "-i", src, "-vf", "palettegen=max_colors=160:stats_mode=diff", pal], check=True)
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-framerate", str(FPS), "-i", src, "-i", pal, "-lavfi", "paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle", "-loop", "0", gif], check=True)
    frames = len(os.listdir(FRAMES))
    print(json.dumps({"gif": gif, "frames": frames, "seconds": frames / FPS, "bytes": os.path.getsize(gif), "steps": total, "region": region}))


if __name__ == "__main__":
    main()
