import json
import re
from datetime import datetime

MUTATING = {"act", "build", "fill", "new_world", "load_world", "save_world"}


def stamp(s):
    return datetime.fromisoformat(s.replace("Z", "+00:00")).timestamp()


def result_text(content):
    if isinstance(content, list):
        return "\n".join(p.get("text", "") for p in content if p.get("type") == "text")
    return str(content or "")


def model_label(model):
    m = re.match(r"claude-([a-z]+)-(\d+)-(\d+)", model or "")
    if not m:
        return model or "unknown model"
    return f"{m.group(1).capitalize()} {m.group(2)}.{m.group(3)}"


def load(path):
    msgs = [json.loads(line) for line in open(path, encoding="utf-8") if line.strip()]
    s = {"model": None, "t0": None, "calls": [], "duration_ms": None, "cost": None, "turns": None, "final": "", "ok": False, "texts": []}
    byid = {}
    for m in msgs:
        t = m.get("timestamp") or m.get("written_at")
        tt = stamp(t) if t else None
        kind = m.get("type")
        if kind == "system" and m.get("subtype") == "init":
            s["model"] = m.get("model")
            if tt is not None:
                s["t0"] = tt
        elif kind == "assistant":
            for c in m["message"].get("content", []):
                if c.get("type") == "tool_use":
                    call = {"i": len(s["calls"]), "id": c["id"], "name": c["name"].split("__")[-1], "input": c.get("input") or {}, "t": tt, "t_end": None, "result": "", "error": False}
                    s["calls"].append(call)
                    byid[c["id"]] = call
                elif c.get("type") == "text" and c.get("text", "").strip():
                    s["texts"].append((tt, c["text"].strip()))
        elif kind == "user":
            content = m["message"].get("content")
            if isinstance(content, list):
                for c in content:
                    if c.get("type") == "tool_result" and c.get("tool_use_id") in byid:
                        call = byid[c["tool_use_id"]]
                        call["result"] = result_text(c.get("content"))
                        call["error"] = bool(c.get("is_error"))
                        call["t_end"] = tt
        elif kind == "result":
            s["duration_ms"] = m.get("duration_ms")
            s["cost"] = m.get("total_cost_usd")
            s["turns"] = m.get("num_turns")
            s["final"] = m.get("result") or ""
            s["ok"] = m.get("subtype") == "success" and not m.get("is_error")
    if s["t0"] is None:
        s["t0"] = next((c["t"] for c in s["calls"] if c["t"] is not None), 0.0)
    for c in s["calls"]:
        c["rel"] = (c["t"] - s["t0"]) if c["t"] is not None else 0.0
    return s


def actions_of(text):
    out = []
    for line in str(text).replace(";", "\n").splitlines():
        line = " ".join(line.split())
        if line:
            out.append(line)
    return out


def blueprint_name(bp):
    if isinstance(bp, dict):
        return bp.get("name") or "blueprint"
    if isinstance(bp, str):
        try:
            d = json.loads(bp)
            if isinstance(d, dict):
                return d.get("name") or "blueprint"
        except ValueError:
            pass
        return bp.replace("\\", "/").split("/")[-1]
    return "blueprint"


def coords(v):
    if isinstance(v, (list, tuple)):
        return " ".join(str(int(x)) if isinstance(x, (int, float)) else str(x) for x in v)
    return str(v)


def caption(call):
    name, a = call["name"], call["input"]
    if name == "act":
        acts = actions_of(a.get("actions", ""))
        head = acts[0] if acts else ""
        more = len(acts) - 1
        return name, head, more
    if name == "build":
        text = f"{blueprint_name(a.get('blueprint'))} at {coords(a.get('at', []))}"
        if a.get("rotate"):
            text += f" rotate {a['rotate']}"
        return name, text, 0
    if name == "fill":
        text = f"{coords(a.get('from', []))} to {coords(a.get('to', []))} {a.get('block', '')}"
        if a.get("mode") and a.get("mode") != "solid":
            text += f" {a['mode']}"
            if a.get("mode") == "replace" and a.get("replace"):
                text += f" {a['replace']}"
        return name, text, 0
    if name == "new_world":
        parts = []
        if "seed" in a:
            parts.append(f"seed {a['seed']}")
        if a.get("flat") is not None:
            parts.append(f"flat {a['flat']}")
        if a.get("mode"):
            parts.append(a["mode"])
        return name, " ".join(parts), 0
    return name, "", 0


ISSUE = re.compile(r"^\s+(error|warning)\s+(\S+)\s+(.*)$")


def check_result(text):
    text = text.strip()
    if text.startswith("{"):
        try:
            d = json.loads(text)
        except ValueError:
            d = None
        if isinstance(d, dict):
            issues = []
            for st in d.get("structures", []):
                for it in st.get("issues", []):
                    issues.append((it.get("severity", ""), it.get("kind", ""), it.get("message", "")))
            for it in d.get("issues", []):
                issues.append((it.get("severity", ""), it.get("kind", ""), it.get("message", "")))
            return {"pass": bool(d.get("ok")), "errors": int(d.get("errors", 0)), "warnings": int(d.get("warnings", 0)), "issues": issues, "head": ""}
    lines = text.splitlines()
    head = lines[0] if lines else ""
    m = re.search(r"check: (PASS|FAIL)\s+(\d+) errors?, (\d+) warnings?", head)
    issues = [(g.group(1), g.group(2), g.group(3)) for g in (ISSUE.match(line) for line in lines[1:]) if g]
    if not m:
        return {"pass": False, "errors": 0, "warnings": 0, "issues": issues, "head": head}
    return {"pass": m.group(1) == "PASS", "errors": int(m.group(2)), "warnings": int(m.group(3)), "issues": issues, "head": head}
