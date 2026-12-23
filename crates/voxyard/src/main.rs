mod bench;
mod mcp;
mod pic;

use std::process::ExitCode;
use voxyard_core::actions::{format_results, run_script, HELP};
use voxyard_core::block;
use voxyard_core::blueprint::{self, Blueprint};
use voxyard_core::check::{check, Opts};
use voxyard_core::craft;
use voxyard_core::json::Json;
use voxyard_core::observe;
use voxyard_core::save;
use voxyard_core::survey::{self, SurveyOpts};
use voxyard_core::{Mode, World};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const USAGE: &str = "voxyard: a small headless voxel world that AI agents build in, with build checks

usage:
  voxyard new <world.vxy> [--seed N] [--mode creative|survival] [--flat Y] [--force]
  voxyard observe <world.vxy> [--agent NAME] [--radius R] [--json]
  voxyard act <world.vxy> [--agent NAME] <action> [<action>...] [--json]
  voxyard survey <world.vxy> [--agent NAME] [--center X Z] [--size N] [--cell N] [--site WxD] [--json]
  voxyard agents <world.vxy>                                        list agents, where they stand and what they did last
  voxyard check <world.vxy> [--region x1 y1 z1 x2 y2 z2] [--blueprint bp.json --at x y z [--rotate R]] [--max-span N] [--fix] [--json]
  voxyard render <world.vxy> <out.png> [--region x1 y1 z1 x2 y2 z2] [--size WxH] [--yaw D] [--pitch D] [--perspective] [--no-checks] [--agents] [--step N] [--caption TEXT] [--no-banner]
                 [--view diorama|landscape] [--time noon|golden|night] [--quality fast|high] [--samples N] [--threads N] [--sun D]
                 [--fit content|region] [--center x y z] [--scale PX_PER_BLOCK] [--camera x y z] [--look x y z] [--fov D]
  voxyard export <world.vxy> <x1 y1 z1 x2 y2 z2> [--name NAME]    print placed blocks as a blueprint
  voxyard steps <world.vxy>                                         list recorded build steps
  voxyard mcp [<world.vxy>]                                         MCP server over stdio
  voxyard bench [--agents N] [--ticks N] [--actions N] [--json]
  voxyard blocks | recipes | actions | version

--agent NAME acts as that agent; the first act as a new name adds it next to the spawn point
survey maps up to 256x256 blocks (heights, water, trees, builds) and, with --site 9x9, the best flat sites
world files are JSON (seed + every recorded change), so they diff and replay";

pub fn die(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("voxyard: {}", msg);
    ExitCode::from(2)
}

pub fn read_world(path: &str) -> Result<World, String> {
    let s = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {}", path, e))?;
    save::load(&s).map_err(|e| format!("{}: {}", path, e))
}

pub fn write_world(path: &str, w: &World) -> Result<(), String> {
    let tmp = format!("{}.tmp", path);
    std::fs::write(&tmp, save::save(w)).map_err(|e| format!("cannot write {}: {}", tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("cannot write {}: {}", path, e))
}

pub fn load_blueprint(src: &str) -> Result<Blueprint, String> {
    let t = src.trim();
    if t.starts_with('{') {
        return blueprint::parse(t);
    }
    let mut cands = vec![t.to_string()];
    if !t.ends_with(".json") {
        cands.push(format!("{}.json", t));
    }
    for c in &cands {
        if let Ok(s) = std::fs::read_to_string(c) {
            return blueprint::parse(&s).map_err(|e| format!("{}: {}", c, e));
        }
    }
    Err(format!("blueprint '{}' not found (pass a path to a .json blueprint)", t))
}

struct Args {
    pos: Vec<String>,
    flags: Vec<(String, Vec<String>)>,
}

fn takes(flag: &str) -> usize {
    match flag {
        "--region" => 6,
        "--at" | "--camera" | "--look" => 3,
        "--center" => 2,
        "--cell" | "--site" => 1,
        "--seed" | "--mode" | "--flat" | "--radius" | "--blueprint" | "--rotate" | "--max-span" | "--size" | "--yaw" | "--pitch" | "--agents-n" | "--ticks" | "--actions" | "--name" | "--agent" | "--step" | "--caption" | "--fit" | "--scale" | "--fov" | "--view" | "--time" | "--quality" | "--samples" | "--threads" | "--sun" => 1,
        "--agents" => 0,
        _ => 0,
    }
}

fn parse_args(raw: &[String]) -> Result<Args, String> {
    let mut pos = Vec::new();
    let mut flags = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        let a = &raw[i];
        if a.starts_with("--") && a.len() > 2 && !a[2..].starts_with(|c: char| c.is_ascii_digit()) {
            let mut n = takes(a);
            if a == "--agents" && raw.get(i + 1).map(|v| v.parse::<u32>().is_ok()).unwrap_or(false) {
                n = 1;
            }
            if a == "--center" && raw.get(i + 3).map(|v| v.parse::<f64>().is_ok()).unwrap_or(false) {
                n = 3;
            }
            if n > 0 && i + n >= raw.len() {
                return Err(format!("{} needs {} value(s)", a, n));
            }
            flags.push((a.clone(), raw[i + 1..i + 1 + n].to_vec()));
            i += 1 + n;
        } else {
            pos.push(a.clone());
            i += 1;
        }
    }
    Ok(Args { pos, flags })
}

impl Args {
    fn has(&self, f: &str) -> bool {
        self.flags.iter().any(|(k, _)| k == f)
    }
    fn val(&self, f: &str) -> Option<&str> {
        self.flags.iter().find(|(k, _)| k == f).and_then(|(_, v)| v.first().map(|s| s.as_str()))
    }
    fn nums(&self, f: &str) -> Result<Option<Vec<i32>>, String> {
        match self.flags.iter().find(|(k, _)| k == f) {
            None => Ok(None),
            Some((_, v)) => v.iter().map(|s| s.trim_matches(|c| c == '(' || c == ')' || c == ',').parse::<i32>().map_err(|_| format!("{}: '{}' is not a number", f, s))).collect::<Result<Vec<_>, _>>().map(Some),
        }
    }
    fn int(&self, f: &str, d: i64) -> Result<i64, String> {
        match self.val(f) {
            None => Ok(d),
            Some(s) => s.parse().map_err(|_| format!("{}: '{}' is not a number", f, s)),
        }
    }
    fn float(&self, f: &str, d: f32) -> Result<f32, String> {
        match self.val(f) {
            None => Ok(d),
            Some(s) => s.parse().map_err(|_| format!("{}: '{}' is not a number", f, s)),
        }
    }
    fn vec3(&self, f: &str) -> Result<Option<[f32; 3]>, String> {
        match self.flags.iter().find(|(k, _)| k == f) {
            None => Ok(None),
            Some((_, v)) => {
                let n: Vec<f32> = v.iter().map(|s| s.trim_matches(|c| c == '(' || c == ')' || c == ',').parse::<f32>().map_err(|_| format!("{}: '{}' is not a number", f, s))).collect::<Result<_, _>>()?;
                Ok(Some([n[0], n[1], n[2]]))
            }
        }
    }
        fn region(&self) -> Result<Option<([i32; 3], [i32; 3])>, String> {
        Ok(self.nums("--region")?.map(|v| ([v[0].min(v[3]), v[1].min(v[4]), v[2].min(v[5])], [v[0].max(v[3]), v[1].max(v[4]), v[2].max(v[5])])))
    }
}

pub fn agent_of(w: &World, name: Option<&str>) -> Result<usize, String> {
    match name {
        None => Ok(0),
        Some(n) => w.agent_index(n.trim()).ok_or_else(|| w.no_agent(n.trim())),
    }
}

pub fn check_opts(a_region: Option<([i32; 3], [i32; 3])>, bp: Option<&str>, at: Option<[i32; 3]>, rot: i32, max_span: i32) -> Result<Opts, String> {
    let mut o = Opts { region: a_region, max_span, ..Opts::default() };
    if let Some(b) = bp {
        let at = at.ok_or("--blueprint needs --at x y z")?;
        o.blueprint = Some((load_blueprint(b)?, at, rot.rem_euclid(360)));
    }
    Ok(o)
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if raw.is_empty() || raw[0] == "-h" || raw[0] == "--help" || raw[0] == "help" {
        println!("{}", USAGE);
        return ExitCode::SUCCESS;
    }
    let cmd = raw[0].as_str();
    let args = match parse_args(&raw[1..]) {
        Ok(a) => a,
        Err(e) => return die(e),
    };
    match run(cmd, &args) {
        Ok(code) => code,
        Err(e) => die(e),
    }
}

fn run(cmd: &str, a: &Args) -> Result<ExitCode, String> {
    let json = a.has("--json");
    let path = || a.pos.first().map(|s| s.as_str()).ok_or("missing world file".to_string());
    match cmd {
        "version" | "--version" | "-V" => println!("voxyard {}", VERSION),
        "blocks" => {
            for (i, bi) in block::BLOCKS.iter().enumerate() {
                println!("{:>2} {} {:<12} #{:02x}{:02x}{:02x}{}{}", i, bi.ch, bi.name, bi.color[0], bi.color[1], bi.color[2], if bi.light > 0 { format!("  light {}", bi.light) } else { String::new() }, if block::solid(i as u8) { "" } else { "  passable" });
            }
        }
        "recipes" => println!("{}", craft::list()),
        "actions" => println!("{}", HELP),
        "new" => {
            let p = path()?;
            if std::path::Path::new(p).exists() && !a.has("--force") {
                return Err(format!("{} already exists; pass --force to replace it with a new world", p));
            }
            let mode = Mode::parse(a.val("--mode").unwrap_or("creative")).ok_or("--mode must be creative or survival")?;
            let w = match a.val("--flat") {
                Some(g) => World::new_flat(g.parse().map_err(|_| "--flat needs a ground height")?, mode),
                None => World::new(a.int("--seed", 1)? as u64, mode),
            };
            write_world(p, &w)?;
            let b = w.agents[0].block();
            println!("created {} (seed {}, {}, {}); agent a stands at ({},{},{})", p, w.seed, if w.flat.is_some() { "flat" } else { "hills" }, w.mode.name(), b[0], b[1], b[2]);
        }
        "observe" | "look" => {
            let w = read_world(path()?)?;
            let ai = agent_of(&w, a.val("--agent"))?;
            let r = a.int("--radius", 5)? as i32;
            if json {
                println!("{}", observe::observe_json(&w, ai, r).pretty());
            } else {
                print!("{}", observe::observe_text(&w, ai, r));
                if r > 16 {
                    println!("(radius is capped at 16; `voxyard survey` maps up to 256x256 blocks)");
                }
            }
        }
        "act" => {
            let p = path()?;
            let mut w = read_world(p)?;
            let (ai, joined) = w.act_as(a.val("--agent"))?;
            let script = a.pos[1..].join("\n");
            if script.trim().is_empty() && joined.is_none() {
                return Err(format!("no actions given\n{}", HELP));
            }
            let res = run_script(&mut w, ai, &script, &mut load_blueprint);
            write_world(p, &w)?;
            let okall = res.iter().all(|(_, o)| o.ok);
            if json {
                let arr: Vec<Json> = res.iter().map(|(l, o)| Json::obj().set("action", l.as_str()).set("ok", o.ok).set("message", o.msg.as_str()).set("ticks", o.ticks).set("changed", o.changed)).collect();
                let mut j = Json::obj().set("ok", okall).set("agent", w.agents[ai].name.as_str());
                if let Some(n) = &joined {
                    j = j.set("joined", n.as_str());
                }
                println!("{}", j.set("results", arr).set("tick", w.tick).pretty());
            } else {
                if let Some(n) = &joined {
                    println!("{}", n);
                }
                print!("{}", format_results(&res));
            }
            return Ok(if okall { ExitCode::SUCCESS } else { ExitCode::from(1) });
        }
        "survey" => {
            let mut w = read_world(path()?)?;
            let ai = agent_of(&w, a.val("--agent"))?;
            let center = a.nums("--center")?.map(|v| [v[0], v[1]]);
            let site = a.val("--site").map(survey::parse_site).transpose()?;
            let o = SurveyOpts { center, size: a.int("--size", 128)? as i32, cell: a.int("--cell", 4)? as i32, site };
            let sv = survey::survey(&mut w, ai, &o)?;
            if json {
                println!("{}", sv.json().pretty());
            } else {
                print!("{}", sv.text());
            }
        }
        "agents" => {
            let w = read_world(path()?)?;
            if json {
                let arr: Vec<Json> = w.agents.iter().enumerate().map(|(i, ag)| Json::obj().set("name", ag.name.as_str()).set("block", ag.block()).set("on_ground", ag.on_ground).set("last", w.log.iter().rev().find(|s| s.agent == i).map(|s| Json::from(s.action.as_str())).unwrap_or(Json::Null))).collect();
                println!("{}", Json::from(arr).pretty());
            } else {
                for (i, ag) in w.agents.iter().enumerate() {
                    let b = ag.block();
                    let last = w.log.iter().enumerate().rev().find(|(_, s)| s.agent == i).map(|(k, s)| format!("step {}: {}", k + 1, s.action)).unwrap_or_else(|| "no steps yet".into());
                    println!("{:<8} ({},{},{})  {}", ag.name, b[0], b[1], b[2], last);
                }
            }
        }
        "check" => {
            let mut w = read_world(path()?)?;
            let at = a.nums("--at")?.map(|v| [v[0], v[1], v[2]]);
            let o = check_opts(a.region()?, a.val("--blueprint"), at, a.int("--rotate", 0)? as i32, a.int("--max-span", 8)? as i32)?;
            let mut r = check(&w, &o);
            if a.has("--fix") {
                let (log, _) = voxyard_core::check::apply_fixes(&mut w, &r, 0, &mut load_blueprint);
                write_world(path()?, &w)?;
                if !json {
                    print!("{}\n{}\n", r.text(), log);
                }
                r = check(&w, &o);
            }
            if json {
                println!("{}", r.json().pretty());
            } else {
                print!("{}", r.text());
            }
            return Ok(if r.ok() { ExitCode::SUCCESS } else { ExitCode::from(1) });
        }
        "render" => {
            let mut w = read_world(path()?)?;
            if let Some(k) = a.val("--step") {
                let k: usize = k.parse().map_err(|_| "--step needs a number")?;
                w.rewind_to(k.min(w.log.len()));
            }
            let out = a.pos.get(1).ok_or("render needs an output .png path")?;
            let (wd, ht) = match a.val("--size") {
                Some(s) => {
                    let mut it = s.split(['x', 'X']);
                    let wd = it.next().and_then(|v| v.parse().ok()).ok_or("--size WxH")?;
                    let ht = it.next().and_then(|v| v.parse().ok()).ok_or("--size WxH")?;
                    (wd, ht)
                }
                None => (960, 720),
            };
            let view = match a.val("--view") {
                None => voxyard_render::View::Diorama,
                Some(v) => voxyard_render::View::parse(v).ok_or(format!("--view must be diorama or landscape, not '{}'", v))?,
            };
            let landscape = view == voxyard_render::View::Landscape;
            let opts = pic::PicOpts {
                region: a.region()?,
                width: wd,
                height: ht,
                yaw: a.float("--yaw", 45.0)?,
                pitch: a.float("--pitch", if landscape { 16.0 } else { 30.0 })?,
                perspective: a.has("--perspective"),
                checks: !a.has("--no-checks"),
                agents: a.has("--agents"),
                caption: a.val("--caption").map(|s| s.to_string()),
                style: pic::Style {
                    fit_region: match a.val("--fit") {
                        None | Some("content") => false,
                        Some("region") => true,
                        Some(o) => return Err(format!("--fit must be content or region, not '{}'", o)),
                    },
                    center: a.vec3("--center")?,
                    scale: a.val("--scale").map(|v| v.parse::<f32>().map_err(|_| format!("--scale: '{}' is not a number", v))).transpose()?,
                    eye: a.vec3("--camera")?,
                    look: a.vec3("--look")?,
                    fov: a.float("--fov", 50.0)?,
                    banner: !a.has("--no-banner"),
                    view,
                    time: match a.val("--time") {
                        None => voxyard_render::Time::Noon,
                        Some(t) => voxyard_render::Time::parse(t).ok_or(format!("--time must be noon, golden or night, not '{}'", t))?,
                    },
                    quality: match a.val("--quality") {
                        None => voxyard_render::Quality::Fast,
                        Some(q) => voxyard_render::Quality::parse(q).ok_or(format!("--quality must be fast or high, not '{}'", q))?,
                    },
                    samples: a.int("--samples", 0)?.clamp(0, 256) as u32,
                    threads: a.int("--threads", 0)?.clamp(0, 256) as usize,
                    sun: a.val("--sun").map(|v| v.parse::<f32>().map_err(|_| format!("--sun: '{}' is not a number", v))).transpose()?,
                },
            };
            let (png, summary) = pic::render(&w, &opts);
            std::fs::write(out, &png).map_err(|e| format!("cannot write {}: {}", out, e))?;
            println!("wrote {} ({} bytes, {}x{}); {}", out, png.len(), wd, ht, summary);
        }
        "export" => {
            let w = read_world(path()?)?;
            let v: Vec<i32> = a.pos[1..].iter().map(|s| s.parse::<i32>().map_err(|_| format!("'{}' is not a number", s))).collect::<Result<_, _>>()?;
            if v.len() != 6 {
                return Err("export needs x1 y1 z1 x2 y2 z2".into());
            }
            let lo = [v[0].min(v[3]), v[1].min(v[4]), v[2].min(v[5])];
            let hi = [v[0].max(v[3]), v[1].max(v[4]), v[2].max(v[5])];
            print!("{}", Blueprint::from_world(&w, lo, hi, a.val("--name").unwrap_or("exported")).to_json());
        }
        "steps" => {
            let w = read_world(path()?)?;
            for (i, s) in w.log.iter().enumerate() {
                println!("{:>4} t={:<6} {:<4} {}", i + 1, s.tick, s.changes.len(), s.action);
            }
        }
        "mcp" => mcp::serve(a.pos.first().cloned())?,
        "bench" => bench::run(a.int("--agents", 16)? as usize, a.int("--ticks", 100_000)? as u64, a.int("--actions", 1000)? as usize, json)?,
        _ => return Err(format!("unknown command '{}'\n\n{}", cmd, USAGE)),
    }
    Ok(ExitCode::SUCCESS)
}
