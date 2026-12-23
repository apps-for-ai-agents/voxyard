use crate::{check_opts, load_blueprint, pic, write_world, VERSION};
use std::io::{BufRead, Write};
use voxyard_core::actions::{format_results, run_script, HELP};
use voxyard_core::block;
use voxyard_core::blueprint;
use voxyard_core::check::check;
use voxyard_core::craft;
use voxyard_core::json::Json;
use voxyard_core::observe;
use voxyard_core::survey::{self, SurveyOpts};
use voxyard_core::{Mode, World};

const TOOLS: &str = r##"[
{"name":"new_world","description":"Start a fresh world (replaces the current one). Hills terrain from a seed, or flat ground. Creative mode: every block is free, place and mine reach any distance, and place replaces what is there. Survival: blocks come from the inventory, reach 5, tools needed for stone.","inputSchema":{"type":"object","properties":{"seed":{"type":"integer","description":"terrain seed, default 1"},"mode":{"type":"string","enum":["creative","survival"]},"flat":{"type":"integer","description":"if set, flat ground at this y instead of hills"},"path":{"type":"string","description":"save file; the world is saved there after every change"}}}},
{"name":"load_world","description":"Load a saved .vxy world file and keep saving to it after every change.","inputSchema":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}},
{"name":"save_world","description":"Save the world. Every change is already saved to the current file (the one the server was started with, or the last one loaded or created); with a path, this writes a copy there and the current file stays the same.","inputSchema":{"type":"object","properties":{"path":{"type":"string"}}}},
{"name":"observe","description":"What an agent sees: position, inventory, other agents, nearby blocks, three block layers around the feet and a surface height map. Coordinates are x (east), y (up), z (south). For a wider view use survey.","inputSchema":{"type":"object","properties":{"agent":{"type":"string","description":"agent name, default a"},"radius":{"type":"integer","description":"grid radius 2..16, default 5"},"format":{"type":"string","enum":["text","json"]}}}},
{"name":"act","description":"Run actions as one agent, in order, one per line or separated by ';'. Stops at the first failure and says why. A new agent name adds that agent next to the spawn point. ACTIONS_HELP","inputSchema":{"type":"object","properties":{"actions":{"type":"string"},"agent":{"type":"string","description":"agent name, default a; a new name adds an agent"}},"required":["actions"]}},
{"name":"survey","description":"Map a large area around an agent (default 128x128 blocks in 4x4 cells, up to 256): each cell's highest ground y and what covers it (water, trees, built, turf, stone, sand, snow), the highest ground, the nearest higher ground, water, trees, builds and other agents. With site [w, d] it also lists the best flat dry sites for that footprint near the center, each with the 'at' corner for build and a fill line to level it.","inputSchema":{"type":"object","properties":{"agent":{"type":"string","description":"agent name, default a"},"center":{"type":"array","items":{"type":"integer"},"minItems":2,"maxItems":2,"description":"[x, z]; default the agent's position"},"size":{"type":"integer","description":"side in blocks, 16..256, default 128"},"cell":{"type":"integer","description":"cell side in blocks, default 4"},"site":{"type":"array","items":{"type":"integer"},"minItems":2,"maxItems":2,"description":"footprint [width x, depth z] to find flat sites for, e.g. [9, 9]"},"format":{"type":"string","enum":["text","json"]}}}},
{"name":"build","description":"Build a blueprint. Blueprint JSON: {\"name\":..., \"palette\":{\"#\":\"planks\"}, \"layers\":[[rows...], ...]}; layers go bottom to top, rows north to south (z), characters west to east (x). '.' means air, ' ' means leave as is. Default characters: BLOCK_CHARS. 'at' is the minimum x, y, z corner (west, bottom, north; x grows east, z grows south). With rotate, the rotated footprint still starts at 'at'.","inputSchema":{"type":"object","properties":{"blueprint":{"description":"blueprint object, JSON text, or a path to a .json file"},"at":{"type":"array","items":{"type":"integer"},"minItems":3,"maxItems":3},"rotate":{"type":"integer","enum":[0,90,180,270]},"agent":{"type":"string","description":"agent name, default a"}},"required":["blueprint","at"]}},
{"name":"fill","description":"Fill a box with one block (both corners inclusive, up to 32768 cells). Block names are ours or Minecraft ids (oak_planks, cobblestone, stone_stairs). mode: solid (default), hollow (shell, inside cleared), outline (shell only), keep (only empty cells), replace (only cells holding 'replace').","inputSchema":{"type":"object","properties":{"from":{"type":"array","items":{"type":"integer"}},"to":{"type":"array","items":{"type":"integer"}},"block":{"type":"string"},"mode":{"type":"string","enum":["solid","hollow","outline","keep","replace"]},"replace":{"type":"string"},"agent":{"type":"string","description":"agent name, default a"}},"required":["from","to","block"]}},
{"name":"check","description":"Check what was built and say what is wrong, where, and how to fix it: roof holes, doors unreachable from the ground, unsupported bridge spans, overhangs, stairs too steep, rooms without light, floating structures, and (with a blueprint) missing, wrong and extra blocks. Each issue has coordinates and a 'fix' line you can pass to act.","inputSchema":{"type":"object","properties":{"from":{"type":"array","items":{"type":"integer"}},"to":{"type":"array","items":{"type":"integer"}},"blueprint":{"description":"optional blueprint to diff against (object, JSON text or path)"},"at":{"type":"array","items":{"type":"integer"}},"rotate":{"type":"integer"},"max_span":{"type":"integer","description":"longest allowed unsupported span, default 8"},"apply_fixes":{"type":"boolean","description":"apply every printed fix with act, then check again and report both"},"format":{"type":"string","enum":["text","json"]}}}},
{"name":"render","description":"Render a PNG of the build (isometric by default) with check issues marked, and return it as an image. Default region: everything built plus a margin.","inputSchema":{"type":"object","properties":{"path":{"type":"string","description":"also write the PNG here"},"from":{"type":"array","items":{"type":"integer"}},"to":{"type":"array","items":{"type":"integer"}},"yaw":{"type":"number"},"pitch":{"type":"number"},"width":{"type":"integer"},"height":{"type":"integer"},"show_issues":{"type":"boolean"}}}},
{"name":"reference","description":"List block names and characters, crafting recipes and the action grammar.","inputSchema":{"type":"object","properties":{}}}
]"##;

struct State {
    world: World,
    path: Option<String>,
}

fn arr3(v: Option<&Json>) -> Result<Option<[i32; 3]>, String> {
    match v {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Arr(a)) if a.len() == 3 => {
            let mut o = [0; 3];
            for k in 0..3 {
                o[k] = a[k].as_i64().ok_or("coordinates must be integers")? as i32;
            }
            Ok(Some(o))
        }
        Some(Json::Str(s)) => {
            let v: Vec<i32> = s.split(|c: char| c == ',' || c.is_whitespace()).filter(|t| !t.is_empty()).map(|t| t.trim_matches(|c| c == '(' || c == ')').parse::<i32>()).collect::<Result<_, _>>().map_err(|_| "coordinates must be integers".to_string())?;
            if v.len() != 3 {
                return Err("expected [x, y, z]".into());
            }
            Ok(Some([v[0], v[1], v[2]]))
        }
        _ => Err("expected [x, y, z]".into()),
    }
}

fn region(args: &Json) -> Result<Option<([i32; 3], [i32; 3])>, String> {
    match (arr3(args.get("from"))?, arr3(args.get("to"))?) {
        (Some(a), Some(b)) => Ok(Some(([a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])], [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])]))),
        (None, None) => Ok(None),
        _ => Err("give both 'from' and 'to'".into()),
    }
}

fn bp_arg(v: &Json) -> Result<blueprint::Blueprint, String> {
    match v {
        Json::Obj(_) => blueprint::from_json(v),
        Json::Str(s) => load_blueprint(s),
        _ => Err("blueprint must be an object, JSON text or a path".into()),
    }
}

fn status(w: &World, ai: usize) -> String {
    let a = &w.agents[ai];
    let b = a.block();
    format!("agent {} at ({},{},{}), tick {}", a.name, b[0], b[1], b[2], w.tick)
}

fn existing_agent(w: &World, args: &Json) -> Result<usize, String> {
    crate::agent_of(w, args.str_of("agent"))
}

fn acting_agent(w: &mut World, args: &Json) -> Result<(usize, String), String> {
    let (ai, joined) = w.act_as(args.str_of("agent"))?;
    Ok((ai, joined.map(|j| format!("{}\n", j)).unwrap_or_default()))
}

fn autosave(st: &State) -> String {
    match &st.path {
        Some(p) => match write_world(p, &st.world) {
            Ok(()) => String::new(),
            Err(e) => format!("\nwarning: {}", e),
        },
        None => String::new(),
    }
}

fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

fn text(t: String, is_error: bool) -> Json {
    Json::obj().set("content", vec![Json::obj().set("type", "text").set("text", t)]).set("isError", is_error)
}

fn call(st: &mut State, name: &str, args: &Json) -> Result<Json, String> {
    Ok(match name {
        "new_world" => {
            let mode = Mode::parse(args.str_of("mode").unwrap_or("creative")).ok_or("mode must be creative or survival")?;
            let target = args.str_of("path").map(|p| p.to_string()).or(st.path.clone());
            let replaced = target.as_ref().filter(|p| std::path::Path::new(p).exists()).map(|p| format!("; replaced the world saved in {}", p)).unwrap_or_default();
            st.world = match args.i64_of("flat") {
                Some(g) => World::new_flat(g as i32, mode),
                None => World::new(args.i64_of("seed").unwrap_or(1) as u64, mode),
            };
            if let Some(p) = args.str_of("path") {
                st.path = Some(p.to_string());
            }
            let note = autosave(st);
            text(format!("new {} world, seed {}, {}{}{}\n\n{}", st.world.mode.name(), st.world.seed, if st.world.flat.is_some() { "flat" } else { "hills" }, replaced, note, observe::observe_text(&st.world, 0, 5)), false)
        }
        "load_world" => {
            let p = args.str_of("path").ok_or("path is required")?;
            st.world = crate::read_world(p)?;
            st.path = Some(p.to_string());
            text(format!("loaded {} ({} steps, {} agents; {})", p, st.world.log.len(), st.world.agents.len(), status(&st.world, 0)), false)
        }
        "save_world" => {
            let p = args.str_of("path").map(|s| s.to_string()).or(st.path.clone()).ok_or("no path: give 'path'")?;
            write_world(&p, &st.world)?;
            match &st.path {
                Some(cur) if *cur != p => text(format!("saved a copy to {}; later changes keep saving to {}", p, cur), false),
                _ => {
                    st.path = Some(p.clone());
                    text(format!("saved {}", p), false)
                }
            }
        }
        "observe" => {
            let ai = existing_agent(&st.world, args)?;
            let r = args.i64_of("radius").unwrap_or(5) as i32;
            if args.str_of("format") == Some("json") {
                text(observe::observe_json(&st.world, ai, r).to_string(), false)
            } else {
                let cap = if r > 16 { "(radius is capped at 16; survey maps up to 256x256 blocks)\n" } else { "" };
                text(format!("{}{}", observe::observe_text(&st.world, ai, r), cap), false)
            }
        }
        "act" => {
            let script = args.str_of("actions").ok_or("actions is required")?;
            let (ai, joined) = acting_agent(&mut st.world, args)?;
            let res = run_script(&mut st.world, ai, script, &mut load_blueprint);
            let okall = res.iter().all(|(_, o)| o.ok);
            let note = autosave(st);
            text(format!("{}{}{}{}", joined, format_results(&res), status(&st.world, ai), note), !okall)
        }
        "survey" => {
            let ai = existing_agent(&st.world, args)?;
            let pair = |k: &str| -> Result<Option<[i32; 2]>, String> {
                match args.get(k) {
                    None | Some(Json::Null) => Ok(None),
                    Some(Json::Arr(v)) if v.len() == 2 => Ok(Some([v[0].as_i64().ok_or(format!("{} must be two integers", k))? as i32, v[1].as_i64().ok_or(format!("{} must be two integers", k))? as i32])),
                    Some(Json::Str(t)) if k == "site" => survey::parse_site(t).map(Some),
                    Some(Json::Num(n)) if k == "site" => Ok(Some([*n as i32, *n as i32])),
                    _ => Err(format!("{} must be [{}]", k, if k == "site" { "width, depth" } else { "x, z" })),
                }
            };
            let site = pair("site")?;
            if let Some(d) = site {
                if d.iter().any(|v| !(1..=survey::MAX_SITE).contains(v)) {
                    return Err(format!("site sides must be 1..{}", survey::MAX_SITE));
                }
            }
            let o = SurveyOpts { center: pair("center")?, size: args.i64_of("size").unwrap_or(128) as i32, cell: args.i64_of("cell").unwrap_or(4) as i32, site };
            let sv = survey::survey(&mut st.world, ai, &o)?;
            if args.str_of("format") == Some("json") {
                text(sv.json().to_string(), false)
            } else {
                text(sv.text(), false)
            }
        }
        "build" => {
            let bp = bp_arg(args.get("blueprint").ok_or("blueprint is required")?)?;
            let at = arr3(args.get("at"))?.ok_or("at [x,y,z] is required")?;
            let rot = args.i64_of("rotate").unwrap_or(0) as i32;
            if rot.rem_euclid(90) != 0 {
                return Err("rotate must be 0, 90, 180 or 270".into());
            }
            let (ai, joined) = acting_agent(&mut st.world, args)?;
            let label = format!("build {}", bp.name);
            let act = voxyard_core::actions::Action::Build { bp: Box::new(bp), at, rot: rot.rem_euclid(360) };
            let o = voxyard_core::actions::exec(&mut st.world, ai, &act, &label);
            let note = autosave(st);
            text(format!("{}{}{}", joined, o.msg, note), !o.ok)
        }
        "fill" => {
            let a = arr3(args.get("from"))?.ok_or("from is required")?;
            let b = arr3(args.get("to"))?.ok_or("to is required")?;
            let blk = args.str_of("block").ok_or("block is required")?;
            let mode = args.str_of("mode").unwrap_or("solid");
            let line = if mode == "replace" {
                format!("fill {} {} {} {} {} {} {} replace {}", a[0], a[1], a[2], b[0], b[1], b[2], blk, args.str_of("replace").ok_or("mode replace needs 'replace'")?)
            } else {
                format!("fill {} {} {} {} {} {} {} {}", a[0], a[1], a[2], b[0], b[1], b[2], blk, mode)
            };
            let (ai, joined) = acting_agent(&mut st.world, args)?;
            let res = run_script(&mut st.world, ai, &line, &mut load_blueprint);
            let okall = res.iter().all(|(_, o)| o.ok);
            let note = autosave(st);
            text(format!("{}{}{}", joined, format_results(&res), note), !okall)
        }
        "check" => {
            let rot = args.i64_of("rotate").unwrap_or(0) as i32;
            let mut o = check_opts(region(args)?, None, None, rot, args.i64_of("max_span").unwrap_or(8) as i32)?;
            if let Some(b) = args.get("blueprint") {
                let at = arr3(args.get("at"))?.ok_or("a blueprint check needs 'at'")?;
                o.blueprint = Some((bp_arg(b)?, at, rot.rem_euclid(360)));
            }
            let mut r = check(&st.world, &o);
            let mut log = String::new();
            if args.get("apply_fixes").and_then(|v| v.as_bool()) == Some(true) {
                let before = r.text();
                let (l, _) = voxyard_core::check::apply_fixes(&mut st.world, &r, 0, &mut load_blueprint);
                log = format!("{}\n{}{}\n", before, l, autosave(st));
                r = check(&st.world, &o);
            }
            if args.str_of("format") == Some("json") {
                text(r.json().to_string(), false)
            } else {
                text(format!("{}{}", log, r.text()), false)
            }
        }
        "render" => {
            let opts = pic::PicOpts {
                region: region(args)?,
                width: args.i64_of("width").unwrap_or(800).clamp(64, 2048) as u32,
                height: args.i64_of("height").unwrap_or(600).clamp(64, 2048) as u32,
                yaw: args.get("yaw").and_then(|v| v.as_f64()).unwrap_or(45.0) as f32,
                pitch: args.get("pitch").and_then(|v| v.as_f64()).unwrap_or(30.0) as f32,
                perspective: false,
                checks: args.get("show_issues").and_then(|v| v.as_bool()).unwrap_or(true),
                agents: true,
                caption: None,
                style: pic::Style::default(),
            };
            let (png, summary) = pic::render(&st.world, &opts);
            let mut note = String::new();
            if let Some(p) = args.str_of("path") {
                std::fs::write(p, &png).map_err(|e| format!("cannot write {}: {}", p, e))?;
                note = format!("wrote {}; ", p);
            }
            Json::obj()
                .set(
                    "content",
                    vec![
                        Json::obj().set("type", "image").set("data", b64(&png)).set("mimeType", "image/png"),
                        Json::obj().set("type", "text").set("text", format!("{}{}", note, summary)),
                    ],
                )
                .set("isError", false)
        }
        "reference" => {
            let mut s = String::from("blocks (char name):\n");
            for bi in block::BLOCKS.iter() {
                s.push_str(&format!("  {} {}\n", bi.ch, bi.name));
            }
            s.push_str("\nrecipes:\n");
            s.push_str(&craft::list());
            s.push_str("\n\n");
            s.push_str(HELP);
            text(s, false)
        }
        _ => return Err(format!("unknown tool '{}'", name)),
    })
}

fn tools() -> Json {
    let chars: Vec<String> = block::BLOCKS.iter().map(|b| format!("{}={}", b.ch, b.name)).collect();
    let src = TOOLS.replace("ACTIONS_HELP", &HELP.replace('\n', " ").replace('"', "'")).replace("BLOCK_CHARS", &chars.join(" "));
    Json::parse(&src).expect("tool list")
}

const INSTRUCTIONS: &str = "voxyard is a small voxel world for building. Typical loop: observe (survey for a wide map and flat build sites), act or build, then check; apply each issue's 'fix' line with act; check again until it passes; render to see it. Several agents can share the world: pass 'agent' to observe, act, build, fill and survey. Coordinates: x east, y up, z south.";

fn reply(out: &mut impl Write, id: &Json, result: Result<Json, (i64, String)>) {
    let mut m = Json::obj().set("jsonrpc", "2.0").set("id", id.clone());
    match result {
        Ok(r) => m.push("result", r),
        Err((code, msg)) => m.push("error", Json::obj().set("code", code).set("message", msg)),
    }
    let mut s = String::new();
    m.write(&mut s);
    s.push('\n');
    let _ = out.write_all(s.as_bytes());
    let _ = out.flush();
}

pub fn serve(path: Option<String>) -> Result<(), String> {
    let world = match &path {
        Some(p) if std::path::Path::new(p).exists() => crate::read_world(p)?,
        _ => World::new(1, Mode::Creative),
    };
    let mut st = State { world, path };
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    let tool_list = tools();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        if line.trim().is_empty() {
            continue;
        }
        let msg = match Json::parse(&line) {
            Ok(m) => m,
            Err(e) => {
                reply(&mut out, &Json::Null, Err((-32700, format!("parse error: {}", e))));
                continue;
            }
        };
        let id = match msg.get("id") {
            Some(i) => i.clone(),
            None => continue,
        };
        let method = msg.str_of("method").unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(Json::obj());
        let res = match method {
            "initialize" => {
                let want = params.str_of("protocolVersion").unwrap_or("2025-06-18");
                let ver = if ["2025-06-18", "2025-03-26", "2024-11-05"].contains(&want) { want } else { "2025-06-18" };
                Ok(Json::obj()
                    .set("protocolVersion", ver)
                    .set("capabilities", Json::obj().set("tools", Json::obj().set("listChanged", false)))
                    .set("serverInfo", Json::obj().set("name", "voxyard").set("version", VERSION))
                    .set("instructions", INSTRUCTIONS))
            }
            "ping" => Ok(Json::obj()),
            "tools/list" => Ok(Json::obj().set("tools", tool_list.clone())),
            "tools/call" => {
                let name = params.str_of("name").unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(Json::obj());
                match call(&mut st, name, &args) {
                    Ok(r) => Ok(r),
                    Err(e) => Ok(text(e, true)),
                }
            }
            "resources/list" => Ok(Json::obj().set("resources", Json::Arr(vec![]))),
            "prompts/list" => Ok(Json::obj().set("prompts", Json::Arr(vec![]))),
            _ => Err((-32601, format!("method not found: {}", method))),
        };
        reply(&mut out, &id, res);
    }
    Ok(())
}
