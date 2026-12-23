import json
import os
import shutil
import subprocess

from session import MUTATING


class Mcp:
    def __init__(self, cmd, cwd):
        self.p = subprocess.Popen(cmd, cwd=cwd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8")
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

    def tool(self, name, args):
        r = self.rpc("tools/call", {"name": name, "arguments": args})
        text = "\n".join(c["text"] for c in r.get("content", []) if c.get("type") == "text")
        return text, bool(r.get("isError"))

    def close(self):
        self.p.stdin.close()
        self.p.wait()


def world_steps(path):
    return json.load(open(path, encoding="utf-8"))["steps"]


def same_world(a, b):
    da = json.load(open(a, encoding="utf-8"))
    db = json.load(open(b, encoding="utf-8"))
    keys = ("seed", "terrain", "mode", "steps")
    return all(da.get(k) == db.get(k) for k in keys)


def run(binary, start_world, calls, work, final_world):
    shutil.rmtree(work, ignore_errors=True)
    os.makedirs(work)
    cur = os.path.join(work, "replay.vxy")
    shutil.copyfile(start_world, cur)
    probe = os.path.join(work, "probe.vxy")
    names = {}

    def mapped(p):
        key = os.path.basename(str(p).replace("\\", "/"))
        names.setdefault(key, os.path.join(work, "w-" + key))
        return names[key]

    m = Mcp([binary, "mcp", cur], work)
    m.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "voxyard-hero-replay", "version": "1"}})
    m.rpc("notifications/initialized", notify=True)
    epoch = 0
    count = len(world_steps(cur))
    for c in calls:
        c["epoch"], c["s0"], c["s1"] = epoch, count, count
        if c["name"] not in MUTATING:
            continue
        args = dict(c["input"])
        if "path" in args:
            args["path"] = mapped(args["path"])
        if c["name"] == "build" and isinstance(args.get("blueprint"), str) and args["blueprint"].strip().endswith(".json") and not args["blueprint"].strip().startswith("{"):
            args["blueprint"] = mapped(args["blueprint"])
        text, err = m.tool(c["name"], args)
        c["replay_error"] = err
        c["replay_result"] = text
        m.tool("save_world", {"path": probe})
        n = len(world_steps(probe))
        if c["name"] in ("new_world", "load_world") or n < count:
            epoch += 1
            c["epoch"], c["s0"] = epoch, (0 if c["name"] == "new_world" else n)
        c["s1"] = n
        count = n
    m.close()
    ok = same_world(probe, final_world)
    return {"epoch": epoch, "steps": count, "matches": ok, "probe": probe}
