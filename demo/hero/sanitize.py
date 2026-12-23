#!/usr/bin/env python3
import argparse
import glob
import json
import os
import re
import subprocess
import sys
from collections import Counter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import session

DEMO_DIR = "/home/user/voxyard-demo"
INIT_KEEP = ["type", "subtype", "cwd", "session_id", "tools", "mcp_servers", "model", "permissionMode", "claude_code_version", "output_style", "uuid", "written_at"]
DROP_TYPES = {"rate_limit_event"}
DROP_SUBTYPES = {"hook_started", "hook_response"}
FORBIDDEN = re.compile("|".join(re.escape(t) for t in ["/Users/", os.path.expanduser("~"), os.path.basename(os.path.expanduser("~"))] + [t for t in os.environ.get("SANITIZE_FORBID", "").split(",") if t]), re.I)


def scrub(o, subs):
    if isinstance(o, str):
        for a, b in subs:
            o = o.replace(a, b)
        return o
    if isinstance(o, list):
        return [scrub(v, subs) for v in o]
    if isinstance(o, dict):
        out = {}
        for k, v in o.items():
            if k == "source" and isinstance(v, dict) and v.get("type") == "base64":
                out[k] = {"type": "base64", "media_type": v.get("media_type"), "data": "", "omitted_base64_chars": len(v.get("data", ""))}
            elif k == "signature" and isinstance(v, str):
                out[k] = ""
            else:
                out[k] = scrub(v, subs)
        return out
    return o


def clean_lines(src, subs):
    out = []
    for line in open(src, encoding="utf-8"):
        if not line.strip():
            continue
        m = json.loads(line)
        if m.get("type") in DROP_TYPES or m.get("subtype") in DROP_SUBTYPES:
            continue
        if m.get("type") == "system" and m.get("subtype") == "init":
            m = {k: m[k] for k in INIT_KEEP if k in m}
        out.append(scrub(m, subs))
    return out


def trunc(s, n):
    return s if len(s) <= n else s[:n] + f"\n... [{len(s) - n} more characters]"


def to_markdown(msgs, task):
    md = ["# Transcript", "", f"**Prompt:** {task}", ""]
    names = []
    for m in msgs:
        t = m.get("type")
        if t == "system" and m.get("subtype") == "init":
            md += [f"model `{m.get('model')}`, Claude Code {m.get('claude_code_version')}, tools: {', '.join(m.get('tools', []))}", ""]
        elif t == "assistant":
            for c in m["message"].get("content", []):
                if c.get("type") == "text" and c["text"].strip():
                    md += [f"**assistant:** {c['text'].strip()}", ""]
                elif c.get("type") == "tool_use":
                    names.append(c["name"].split("__")[-1])
                    md += [f"### tool call {len(names)}: `{names[-1]}`  ({m.get('timestamp', '')})", "```json", json.dumps(c.get("input"), indent=1, ensure_ascii=False), "```", ""]
        elif t == "user":
            content = m["message"].get("content")
            if isinstance(content, list):
                for c in content:
                    if c.get("type") == "tool_result":
                        parts = c.get("content")
                        txt = []
                        for p in parts if isinstance(parts, list) else [{"type": "text", "text": str(parts)}]:
                            if p.get("type") == "text":
                                txt.append(p["text"])
                            elif p.get("type") == "image":
                                txt.append("[image returned to the agent]")
                        err = " (is_error)" if c.get("is_error") else ""
                        md += [f"result{err}:", "```", trunc("\n".join(txt), 4000), "```", ""]
        elif t == "result":
            md += ["## Result", "", f"duration_ms={m.get('duration_ms')} num_turns={m.get('num_turns')} total_cost_usd={m.get('total_cost_usd')} subtype={m.get('subtype')}", "", m.get("result") or "", ""]
    md.insert(4, f"**Tool calls:** {len(names)}: " + ", ".join(f"{k} {v}" for k, v in Counter(names).most_common()))
    md.insert(5, "")
    return "\n".join(md)


def final_world(raw):
    best = None
    for p in glob.glob(os.path.join(raw, "*.vxy")):
        n = len(json.load(open(p, encoding="utf-8"))["steps"])
        key = (n, os.path.getmtime(p))
        if best is None or key > best[0]:
            best = (key, p)
    return best[1]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("raw")
    ap.add_argument("out")
    ap.add_argument("--bin", required=True)
    ap.add_argument("--seed", type=int)
    ap.add_argument("--sub", action="append", default=[])
    args = ap.parse_args()
    raw = os.path.abspath(args.raw)
    os.makedirs(args.out, exist_ok=True)
    home = os.path.expanduser("~")
    mcp = json.load(open(os.path.join(raw, "mcp.json"), encoding="utf-8"))
    server = mcp["mcpServers"]["voxyard"]["command"]
    subs = [tuple(x.split("=", 1)) for x in args.sub] + [(raw, DEMO_DIR), (server, "voxyard"), (home, "/home/user")]
    msgs = clean_lines(os.path.join(raw, "transcript.jsonl"), subs)
    with open(os.path.join(args.out, "transcript.jsonl"), "w", encoding="utf-8") as f:
        for m in msgs:
            f.write(json.dumps(m, ensure_ascii=False) + "\n")
    task = open(os.path.join(raw, "task.txt"), encoding="utf-8").read()
    open(os.path.join(args.out, "task.txt"), "w", encoding="utf-8").write(task)
    open(os.path.join(args.out, "transcript.md"), "w", encoding="utf-8").write(to_markdown(msgs, task.strip()))
    mcp["mcpServers"]["voxyard"]["command"] = "voxyard"
    open(os.path.join(args.out, "mcp.json"), "w", encoding="utf-8").write(json.dumps(mcp) + "\n")
    seed = args.seed if args.seed is not None else int(open(os.path.join(raw, "seed.txt")).read())
    start = os.path.join(args.out, "start.vxy")
    if os.path.exists(start):
        os.remove(start)
    subprocess.run([args.bin, "new", start, "--seed", str(seed)], check=True, capture_output=True)
    w = open(final_world(raw), "rb").read()
    open(os.path.join(args.out, "world.vxy"), "wb").write(w)
    bad = []
    for name in os.listdir(args.out):
        p = os.path.join(args.out, name)
        if os.path.isfile(p):
            for i, line in enumerate(open(p, encoding="utf-8", errors="replace")):
                for hit in FORBIDDEN.findall(line):
                    bad.append(f"{name}:{i + 1}: {hit}")
    s = session.load(os.path.join(args.out, "transcript.jsonl"))
    print(json.dumps({"out": args.out, "model": s["model"], "duration_ms": s["duration_ms"], "cost": s["cost"], "tool_calls": len(s["calls"]), "leaks": bad[:20]}))
    if bad:
        sys.exit("personal strings left in the session files")


if __name__ == "__main__":
    main()
