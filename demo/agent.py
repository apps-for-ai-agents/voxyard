#!/usr/bin/env python3
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
BIN = os.environ.get("VOXYARD", os.path.join(ROOT, "target", "release", "voxyard" + (".exe" if os.name == "nt" else "")))
OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "out")
SEED = int(os.environ.get("VOXYARD_SEED", "35"))


class Mcp:
    def __init__(self, cmd):
        self.p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8")
        self.n = 0

    def rpc(self, method, params=None, notify=False):
        msg = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            msg["params"] = params
        if not notify:
            self.n += 1
            msg["id"] = self.n
        self.p.stdin.write(json.dumps(msg) + "\n")
        self.p.stdin.flush()
        if notify:
            return None
        reply = json.loads(self.p.stdout.readline())
        if "error" in reply:
            raise RuntimeError(reply["error"])
        return reply["result"]

    def tool(self, name, **args):
        r = self.rpc("tools/call", {"name": name, "arguments": args})
        texts = [c["text"] for c in r["content"] if c["type"] == "text"]
        images = [c for c in r["content"] if c["type"] == "image"]
        return "\n".join(texts), images, r.get("isError", False)

    def close(self):
        self.p.stdin.close()
        self.p.wait()


def say(who, text):
    print(f"\n[{who}] {text}")


def pick_site(obs, size=9):
    g = obs["grid"]
    tops, hs, x0, z0 = g["surface_top"], g["surface_y"], g["x0"], g["z0"]
    best = None
    n = len(tops)
    for zi in range(n - size + 1):
        for xi in range(n - size + 1):
            cells = [(xi + dx, zi + dz) for dz in range(size) for dx in range(size)]
            if any(tops[z][x] != "g" for x, z in cells):
                continue
            front = [(x, z) for z in range(zi + size, min(n, zi + size + 5)) for x in range(max(0, xi - 2), min(n, xi + size + 3))]
            side = [(x, z) for z in range(max(0, zi - 1), min(n, zi + size + 5)) for x in range(xi + size, min(n, xi + size + 4))]
            if any(tops[z][x] in "*L~" for x, z in front + side):
                continue
            hh = [hs[z][x] for x, z in cells]
            spread = max(hh) - min(hh)
            d = abs(xi + size // 2 - n // 2) + abs(zi + size // 2 - n // 2)
            key = (spread > 3, d)
            if best is None or key < best[0]:
                best = (key, x0 + xi, z0 + zi, max(hh[i] for i, (x, z) in enumerate(cells) if 1 <= x - xi <= 7 and 1 <= z - zi <= 7), min(hh))
    return best


def main():
    os.makedirs(OUT, exist_ok=True)
    world = os.path.join(OUT, "demo.vxy")
    m = Mcp([BIN, "mcp"])
    init = m.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "demo-agent", "version": "1"}})
    m.rpc("notifications/initialized", notify=True)
    tools = [t["name"] for t in m.rpc("tools/list")["tools"]]
    say("mcp", f"{init['serverInfo']['name']} {init['serverInfo']['version']}, tools: {', '.join(tools)}")

    txt, _, _ = m.tool("new_world", seed=SEED, path=world)
    say("agent", f"new world, seed {SEED}")
    obs = json.loads(m.tool("observe", radius=16, format="json")[0])
    me = obs["agent"]["block"]
    say("agent", f"I stand at {tuple(me)}. Looking for a 9x9 grassy spot for my cottage.")
    site = pick_site(obs)
    if site is None:
        say("agent", "no flat 9x9 grassy spot without trees within 16 blocks; try another seed")
        m.close()
        sys.exit(2)
    _, sx, sz, top, low = site
    floor_y = top + 1
    say("agent", f"site at x {sx}..{sx + 8}, z {sz}..{sz + 8}; ground from y {low} to {top}. Floor goes at y {floor_y}, on a rubble plinth.")

    spot = (sx + 11, sz + 6)
    txt, _, err = m.tool("act", actions=f"goto {spot[0]} {spot[1]}")
    say("voxyard", txt.strip())
    if err:
        txt, _, _ = m.tool("act", actions=f"tp {spot[0]} {top + 1} {spot[1]}")
        say("voxyard", txt.strip())

    txt, _, err = m.tool("fill", **{"from": [sx + 1, low + 1, sz + 1], "to": [sx + 7, floor_y - 1, sz + 7], "block": "rubble", "mode": "keep"})
    say("voxyard", txt.strip())
    bp = json.load(open(os.path.join(HERE, "cottage.json")))
    txt, _, err = m.tool("build", blueprint=bp, at=[sx, floor_y, sz])
    say("voxyard", txt.strip())

    txt, imgs, _ = m.tool("render", path=os.path.join(OUT, "1-built.png"), width=960, height=720)
    rep = json.loads(m.tool("check", format="json")[0])
    say("voxyard", m.tool("check")[0].strip())
    if rep["ok"]:
        say("agent", "nothing to fix")
    for issue in rep["issues"]:
        if not issue["fix"]:
            continue
        say("agent", f"fixing {issue['kind']}: {issue['fix']}")
        txt, _, err = m.tool("act", actions=issue["fix"])
        say("voxyard", txt.strip())

    txt = m.tool("check")[0]
    say("voxyard", txt.strip())
    final = json.loads(m.tool("check", format="json")[0])
    txt, imgs, _ = m.tool("render", path=os.path.join(OUT, "2-fixed.png"), width=960, height=720)
    say("voxyard", f"{txt.strip()} (image returned inline: {len(imgs)} PNG)")
    m.tool("save_world")
    m.close()
    say("agent", f"done; world saved to {world}")
    return 0 if final["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
