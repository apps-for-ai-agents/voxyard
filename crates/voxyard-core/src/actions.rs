use crate::agent::*;
use crate::block::*;
use crate::blueprint::Blueprint;
use crate::craft;
use crate::nav;
use crate::terrain::HEIGHT;
use crate::world::{Mode, World};

#[derive(Clone, Debug)]
pub enum FillMode {
    Solid,
    Hollow,
    Outline,
    Keep,
    Replace(Block),
}

#[derive(Clone, Debug)]
pub enum Action {
    Move { dir: [i32; 3], n: i32 },
    Goto { x: i32, y: Option<i32>, z: i32 },
    Jump,
    Mine([i32; 3]),
    Place(Block, [i32; 3]),
    Craft(Item, u32),
    Fill { lo: [i32; 3], hi: [i32; 3], b: Block, mode: FillMode },
    Build { bp: Box<Blueprint>, at: [i32; 3], rot: i32 },
    Wait(u32),
    Give(Item, u32),
    Tp([i32; 3]),
}

#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub ok: bool,
    pub msg: String,
    pub ticks: u64,
    pub changed: usize,
}

fn ok(msg: String) -> Outcome {
    Outcome { ok: true, msg, ticks: 0, changed: 0 }
}
fn fail(msg: String) -> Outcome {
    Outcome { ok: false, msg, ticks: 0, changed: 0 }
}

pub const MAX_FILL: i64 = 32768;
pub const HELP: &str = "actions (one per line or separated by ';'; coordinates are block x y z, y is up, north is -z):
  move <north|south|east|west|up|down> [n]     walk n blocks (auto-jumps 1-block steps; up/down climbs ladders or swims)
  goto <x> <y> <z>  |  goto <x> <z>             walk a found path to a block; says why if it ends elsewhere
  jump
  mine <x> <y> <z>
  place <block> <x> <y> <z>                     door takes 2 cells (x y z and above)
  craft <item> [count]                          see `recipes`
  fill <x1> <y1> <z1> <x2> <y2> <z2> <block> [hollow|outline|keep|replace <block>]
  build <blueprint> at <x> <y> <z> [rotate 0|90|180|270]
  wait <ticks>
  give <item> [count]                           creative only
  tp <x> <y> <z>                                creative only; lands on the nearest place to stand and says where
  setblock <x> <y> <z> <block>                  same as place
block names: ours (see `blocks`) or Minecraft ids such as oak_planks, cobblestone, glass_pane, stone_stairs";

fn num(t: &[&str], i: usize, what: &str) -> Result<i32, String> {
    let s = t.get(i).ok_or_else(|| format!("missing {}", what))?;
    s.parse::<i32>().map_err(|_| format!("'{}' is not a whole number ({})", s, what))
}

fn xyz(t: &[&str], i: usize) -> Result<[i32; 3], String> {
    Ok([num(t, i, "x")?, num(t, i + 1, "y")?, num(t, i + 2, "z")?])
}

pub fn dir_of(s: &str) -> Option<[i32; 3]> {
    Some(match s {
        "north" | "n" => [0, 0, -1],
        "south" | "s" => [0, 0, 1],
        "east" | "e" => [1, 0, 0],
        "west" | "w" => [-1, 0, 0],
        "up" | "u" => [0, 1, 0],
        "down" | "d" => [0, -1, 0],
        _ => return None,
    })
}

pub fn dir_name(d: [i32; 3]) -> &'static str {
    match d {
        [0, 0, -1] => "north",
        [0, 0, 1] => "south",
        [1, 0, 0] => "east",
        [-1, 0, 0] => "west",
        [0, 1, 0] => "up",
        _ => "down",
    }
}

fn clean_line(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut depth = 0;
    let mut prev = ' ';
    for c in line.chars() {
        if depth > 0 {
            match c {
                '[' | '{' => depth += 1,
                ']' | '}' => depth -= 1,
                _ => {}
            }
            continue;
        }
        if matches!(c, '[' | '{') && (prev.is_ascii_alphanumeric() || prev == '_') {
            depth = 1;
            continue;
        }
        let c = if matches!(c, '(' | ')' | ',' | '[' | ']') { ' ' } else { c };
        out.push(c);
        prev = c;
    }
    out
}

pub fn parse(line: &str, load_bp: &mut dyn FnMut(&str) -> Result<Blueprint, String>) -> Result<Action, String> {
    let clean = clean_line(line);
    let t: Vec<&str> = clean.split_whitespace().collect();
    let verb = t.first().map(|s| s.trim_start_matches('/').to_ascii_lowercase()).ok_or("empty action")?;
    let block_arg = |i: usize| -> Result<Block, String> { block_or_err(t.get(i).ok_or("missing block name")?) };
    Ok(match verb.as_str() {
        "move" | "walk" => {
            let d = t.get(1).ok_or("move needs a direction: north, south, east, west, up or down")?;
            let dir = dir_of(&d.to_ascii_lowercase()).ok_or_else(|| format!("unknown direction '{}'", d))?;
            let n = if t.len() > 2 { num(&t, 2, "distance")? } else { 1 };
            if !(1..=64).contains(&n) {
                return Err("move distance must be 1..64".into());
            }
            Action::Move { dir, n }
        }
        "goto" | "go" | "walk_to" => {
            if t.len() >= 4 {
                Action::Goto { x: num(&t, 1, "x")?, y: Some(num(&t, 2, "y")?), z: num(&t, 3, "z")? }
            } else {
                Action::Goto { x: num(&t, 1, "x")?, y: None, z: num(&t, 2, "z")? }
            }
        }
        "jump" => Action::Jump,
        "mine" | "dig" | "break" => Action::Mine(xyz(&t, 1)?),
        "place" | "put" => Action::Place(block_arg(1)?, xyz(&t, 2)?),
        "setblock" => {
            let p = xyz(&t, 1)?;
            Action::Place(block_arg(4)?, p)
        }
        "craft" => {
            let s = t.get(1).ok_or("craft needs an item")?;
            let it = item_or_err(s, " (see `recipes`)")?;
            let n = if t.len() > 2 { num(&t, 2, "count")?.max(1) as u32 } else { 1 };
            Action::Craft(it, n)
        }
        "fill" => {
            let lo = xyz(&t, 1)?;
            let hi = xyz(&t, 4)?;
            let b = block_arg(7)?;
            let mode = match t.get(8).map(|s| s.to_ascii_lowercase()) {
                None => FillMode::Solid,
                Some(m) => match m.as_str() {
                    "hollow" => FillMode::Hollow,
                    "outline" => FillMode::Outline,
                    "keep" => FillMode::Keep,
                    "replace" => FillMode::Replace(block_arg(9)?),
                    "solid" => FillMode::Solid,
                    o => return Err(format!("unknown fill mode '{}' (hollow, outline, keep, replace <block>)", o)),
                },
            };
            Action::Fill { lo, hi, b, mode }
        }
        "build" => {
            let src = t.get(1).ok_or("build needs a blueprint")?;
            let ai = t.iter().position(|s| s.eq_ignore_ascii_case("at")).ok_or("build needs `at <x> <y> <z>`")?;
            let at = xyz(&t, ai + 1)?;
            let rot = match t.iter().position(|s| s.eq_ignore_ascii_case("rotate")) {
                Some(ri) => num(&t, ri + 1, "rotation")?.rem_euclid(360),
                None => 0,
            };
            if rot % 90 != 0 {
                return Err("rotate must be 0, 90, 180 or 270".into());
            }
            Action::Build { bp: Box::new(load_bp(src)?), at, rot }
        }
        "wait" => Action::Wait(num(&t, 1, "ticks")?.clamp(0, 100000) as u32),
        "give" => {
            let s = t.get(1).ok_or("give needs an item")?;
            let it = item_or_err(s, "")?;
            let n = if t.len() > 2 { num(&t, 2, "count")?.max(1) as u32 } else { 64 };
            Action::Give(it, n)
        }
        "tp" | "teleport" => Action::Tp(xyz(&t, 1)?),
        o => return Err(format!("unknown action '{}'\n{}", o, HELP)),
    })
}

fn reach(w: &World) -> i64 {
    if w.mode == Mode::Creative {
        16
    } else {
        5
    }
}

fn dist_eye(a: &Agent, p: [i32; 3]) -> f64 {
    let e = [a.pos[0] as f64, (a.pos[1] + EYE) as f64, a.pos[2] as f64];
    let c = [(p[0] * U + U / 2) as f64, (p[1] * U + U / 2) as f64, (p[2] * U + U / 2) as f64];
    let d2: f64 = (0..3).map(|k| (e[k] - c[k]) * (e[k] - c[k])).sum();
    d2.sqrt() / U as f64
}

fn in_reach(w: &World, ai: usize, p: [i32; 3]) -> Result<(), String> {
    let a = &w.agents[ai];
    let e = [a.pos[0] as i64, (a.pos[1] + EYE) as i64, a.pos[2] as i64];
    let c = [(p[0] * U + U / 2) as i64, (p[1] * U + U / 2) as i64, (p[2] * U + U / 2) as i64];
    let d2: i64 = (0..3).map(|k| (e[k] - c[k]) * (e[k] - c[k])).sum();
    let r = reach(w) * U as i64;
    if d2 <= r * r {
        return Ok(());
    }
    let hint = nav::nearest_standable(w, p[0], p[1] - 1, p[2], 3).map(|s| format!("; goto {} {} {} first", s[0], s[1], s[2])).unwrap_or_default();
    Err(format!("out of reach: ({},{},{}) is {:.1} blocks from your eyes (max {}){}", p[0], p[1], p[2], dist_eye(a, p), reach(w), hint))
}

fn fmt_pos(a: &Agent) -> String {
    let p = a.posf();
    format!("({:.1}, {:.1}, {:.1})", p[0], p[1], p[2])
}

fn stop_and_settle(w: &mut World, ai: usize) {
    w.agents[ai].input = Input::default();
    for _ in 0..60 {
        let a = &w.agents[ai];
        if a.on_ground || a.on_ladder {
            break;
        }
        w.tick();
    }
    w.agents[ai].input = Input::default();
}

enum Walk {
    Reached,
    Stuck,
    Timeout,
}

fn steer(w: &mut World, ai: usize, tx: i32, tz: i32, ty: Option<i32>, tol: i32, max_ticks: u32) -> Walk {
    let mut best = i64::MAX;
    let mut since = 0;
    for _ in 0..max_ticks {
        let a = &w.agents[ai];
        let dx = (tx - a.pos[0]) as i64;
        let dz = (tz - a.pos[2]) as i64;
        let d2 = dx * dx + dz * dz;
        let level = ty.map(|y| a.block()[1] == y).unwrap_or(true);
        if d2 <= (tol as i64) * (tol as i64) && level && (a.on_ground || a.on_ladder || a.in_water) {
            return Walk::Reached;
        }
        let score = d2 * 4 + ty.map(|y| ((a.pos[1] - y * U) as i64).abs().pow(2)).unwrap_or(0);
        if score + 64 < best {
            best = score;
            since = 0;
        } else {
            since += 1;
            if since > 24 {
                return Walk::Stuck;
            }
        }
        let (ux, uz) = if d2 <= (tol as i64) * (tol as i64) { (0, 0) } else { unit_dir(dx, dz) };
        let climb = match ty {
            Some(y) if a.on_ladder && a.block()[1] < y => 1,
            Some(y) if a.on_ladder && a.block()[1] > y => -1,
            _ => 0,
        };
        let jump = a.in_water && ty.map(|y| a.block()[1] <= y).unwrap_or(true);
        w.agents[ai].input = Input { dx: ux, dz: uz, jump, climb };
        w.tick();
    }
    Walk::Timeout
}

fn blocker(w: &World, ai: usize, dir: [i32; 3]) -> String {
    let b = w.agents[ai].block();
    let f = [b[0] + dir[0], b[1], b[2] + dir[2]];
    let mut h = 0;
    while h < 4 && solid(w.get(f[0], f[1] + h, f[2])) {
        h += 1;
    }
    if h == 0 {
        if solid(w.get(b[0], b[1] + 2, b[2])) {
            return format!("no headroom at ({},{},{})", b[0], b[1] + 2, b[2]);
        }
        return "something in the way".into();
    }
    let what = name(w.get(f[0], f[1], f[2]));
    if h >= 2 {
        format!("{} wall {} high at ({},{},{}); jumps clear 1 block", what, if h >= 4 { "4+".to_string() } else { h.to_string() }, f[0], f[1], f[2])
    } else if solid(w.get(b[0], b[1] + 2, b[2])) {
        format!("{} at ({},{},{}) and no headroom to jump", what, f[0], f[1], f[2])
    } else {
        format!("{} at ({},{},{})", what, f[0], f[1], f[2])
    }
}

fn do_move(w: &mut World, ai: usize, dir: [i32; 3], n: i32) -> Outcome {
    let start = w.agents[ai].block();
    if dir[1] != 0 {
        let a = &w.agents[ai];
        let here = w.get(start[0], start[1], start[2]);
        let usable = a.on_ladder || a.in_water || here == LADDER || here == WATER || (dir[1] < 0 && w.get(start[0], start[1] - 1, start[2]) == LADDER);
        if !usable {
            return fail(format!("move {} needs a ladder or water here; use `jump`, stairs or `goto`", dir_name(dir)));
        }
        let ty = start[1] + dir[1] * n;
        let r = steer(w, ai, start[0] * U + U / 2, start[2] * U + U / 2, Some(ty), 200, (n as u32) * 30 + 40);
        stop_and_settle(w, ai);
        let got = (w.agents[ai].block()[1] - start[1]).abs();
        return match r {
            Walk::Reached => ok(format!("climbed {} {} to {}", n, dir_name(dir), fmt_pos(&w.agents[ai]))),
            _ => fail(format!("stopped after {} of {} blocks {} at {}", got, n, dir_name(dir), fmt_pos(&w.agents[ai]))),
        };
    }
    let tx = (start[0] + dir[0] * n) * U + U / 2;
    let tz = (start[2] + dir[2] * n) * U + U / 2;
    let r = steer(w, ai, tx, tz, None, 120, (n as u32) * 30 + 40);
    let why = blocker(w, ai, dir);
    stop_and_settle(w, ai);
    let now = w.agents[ai].block();
    let got = ((now[0] - start[0]) * dir[0] + (now[2] - start[2]) * dir[2]).max(0);
    let fall_note = if now[1] < start[1] - 3 { format!("; dropped {} blocks", start[1] - now[1]) } else { String::new() };
    match r {
        Walk::Reached => ok(format!("moved {} {} to {}{}", n, dir_name(dir), fmt_pos(&w.agents[ai]), fall_note)),
        _ => fail(format!("stopped after {} of {} blocks {} at {}: blocked by {}", got, n, dir_name(dir), fmt_pos(&w.agents[ai]), why)),
    }
}

fn do_goto(w: &mut World, ai: usize, x: i32, y: Option<i32>, z: i32) -> Outcome {
    let here = w.agents[ai].block();
    if (x - here[0]).abs() > 96 || (z - here[2]).abs() > 96 {
        return fail(format!("goto target is more than 96 blocks away; go in hops (you are at {},{},{})", here[0], here[1], here[2]));
    }
    w.ensure_area(here[0].min(x) - 8, here[2].min(z) - 8, here[0].max(x) + 8, here[2].max(z) + 8);
    let start = if nav::standable(w, here[0], here[1], here[2]) { here } else { nav::nearest_standable(w, here[0], here[1], here[2], 2).unwrap_or(here) };
    let mut notes: Vec<String> = Vec::new();
    let target = match y {
        Some(y) if nav::standable(w, x, y, z) => [x, y, z],
        Some(y) => match nav::column_stand(w, x, z, y) {
            Some(t) if (t[1] - y).abs() <= 2 => {
                let step = if t[1] > y { 1 } else { -1 };
                let mut why = Vec::new();
                let mut k = y;
                while k != t[1] {
                    why.push(format!("({},{},{}) {}", x, k, z, nav::why_not_standable(w, x, k, z)));
                    k += step;
                }
                notes.push(format!("{}, so it went to ({},{},{}), {} {}", why.join(" and "), t[0], t[1], t[2], (t[1] - y).abs(), if step > 0 { "higher" } else { "lower" }));
                t
            }
            Some(t) => return fail(format!("({},{},{}) is not a place to stand (needs 2 free cells and a solid block below); the nearest standing spot in that column is ({},{},{})", x, y, z, t[0], t[1], t[2])),
            None => return fail(format!("({},{},{}) is not a place to stand and that column has none", x, y, z)),
        },
        None => match nav::column_stand(w, x, z, here[1]) {
            Some(t) => t,
            None => return fail(format!("no place to stand in column {} {}", x, z)),
        },
    };
    let path = match nav::find_path(w, start, target, 60000) {
        Some(p) => p,
        None => return fail(format!("no walkable path from ({},{},{}) to ({},{},{}): blocked, too high to climb, or more than 3 blocks to drop", start[0], start[1], start[2], target[0], target[1], target[2])),
    };
    let mut i = 1;
    while i < path.len() {
        let p = path[i];
        let a = w.agents[ai].block();
        let vertical = p[0] == a[0] && p[2] == a[2] && p[1] != a[1];
        let r = steer(w, ai, p[0] * U + U / 2, p[2] * U + U / 2, if vertical { Some(p[1]) } else { None }, if i + 1 == path.len() { 150 } else { 260 }, 80);
        match r {
            Walk::Reached => i += 1,
            _ => {
                stop_and_settle(w, ai);
                let a = w.agents[ai].block();
                if let Some(j) = path.iter().position(|q| *q == a) {
                    if j >= i {
                        i = j + 1;
                        continue;
                    }
                }
                return fail(format!("got stuck at {} on the way to ({},{},{}) (step {} of {})", fmt_pos(&w.agents[ai]), target[0], target[1], target[2], i, path.len() - 1));
            }
        }
    }
    stop_and_settle(w, ai);
    let end = w.agents[ai].block();
    if end != target {
        notes.push(format!("ended at ({},{},{}), not at ({},{},{})", end[0], end[1], end[2], target[0], target[1], target[2]));
    }
    let steps = path.len() - 1;
    let straight: i32 = (0..3).map(|k| (target[k] - start[k]).abs()).sum();
    if steps as i32 > 3 * straight + 8 {
        notes.push(format!("the path took {} steps for {} blocks in a straight line: the direct way is blocked", steps, straight));
    }
    let mut msg = format!("walked {} steps to {}", steps, fmt_pos(&w.agents[ai]));
    for n in notes {
        msg.push_str("; ");
        msg.push_str(&n);
    }
    ok(msg)
}

fn do_tp(w: &mut World, ai: usize, p: [i32; 3]) -> Outcome {
    if w.mode != Mode::Creative {
        return fail("tp works only in creative mode".into());
    }
    w.ensure_around(p[0], p[2], 1);
    let y = p[1].clamp(1, HEIGHT - 2);
    let spot = if y == p[1] && nav::standable(w, p[0], y, p[2]) {
        Some(p)
    } else {
        let col = nav::column_stand(w, p[0], p[2], y);
        match col {
            Some(c) if (c[1] - y).abs() <= 8 => Some(c),
            _ => nav::nearest_standable(w, p[0], y, p[2], 4).or(col).or_else(|| nav::nearest_standable(w, p[0], y, p[2], 8)),
        }
    };
    let s = match spot {
        Some(s) => s,
        None => return fail(format!("no place to stand in column {} {} or within 8 blocks of ({},{},{})", p[0], p[2], p[0], p[1], p[2])),
    };
    let why = if s == p { String::new() } else { nav::why_not_standable(w, p[0], p[1], p[2]) };
    w.agents[ai].teleport(s);
    crate::agent::refresh_contacts(w, ai);
    if s == p {
        ok(format!("teleported to ({},{},{})", s[0], s[1], s[2]))
    } else {
        ok(format!("teleported to ({},{},{}), the nearest place to stand: ({},{},{}) {}", s[0], s[1], s[2], p[0], p[1], p[2], why))
    }
}

fn do_jump(w: &mut World, ai: usize) -> Outcome {
    if !w.agents[ai].on_ground {
        w.tick();
    }
    let y0 = w.agents[ai].pos[1];
    w.agents[ai].input = Input { jump: true, ..Input::default() };
    w.tick();
    w.agents[ai].input = Input::default();
    let mut top = w.agents[ai].pos[1];
    for _ in 0..60 {
        w.tick();
        top = top.max(w.agents[ai].pos[1]);
        if w.agents[ai].on_ground {
            break;
        }
    }
    ok(format!("jumped {:.2} blocks, landed at {}", (top - y0) as f64 / U as f64, fmt_pos(&w.agents[ai])))
}

fn do_mine(w: &mut World, ai: usize, p: [i32; 3]) -> Outcome {
    let b = w.getp(p);
    if b == AIR || b == WATER {
        return fail(format!("nothing to mine at ({},{},{}): {}", p[0], p[1], p[2], name(b)));
    }
    if has(b, UNBREAKABLE) {
        return fail(format!("{} at ({},{},{}) cannot be mined", name(b), p[0], p[1], p[2]));
    }
    let survival = w.mode == Mode::Survival;
    if survival {
        if let Err(e) = in_reach(w, ai, p) {
            return fail(e);
        }
    }
    let kind = craft::tool_kind(b);
    let tier = craft::tool_tier(&w.agents[ai].inv, kind);
    if survival {
        if has(b, STONE_PICK) && tier < 2 {
            return fail(format!("{} needs a stone_pick (craft: {})", name(b), craft::describe(craft::find(ITEM_STONE_PICK).unwrap())));
        }
        if has(b, PICK) && tier < 1 {
            return fail(format!("{} needs a pickaxe (craft wood_pick: {})", name(b), craft::describe(craft::find(ITEM_WOOD_PICK).unwrap())));
        }
    }
    let ticks = if survival { ((b_hard(b) as u32) >> tier).max(1) } else { 1 };
    w.agents[ai].input = Input::default();
    for _ in 0..ticks {
        w.tick();
    }
    let mut cells = vec![p];
    if b == DOOR {
        for dy in [-1, 1] {
            if w.get(p[0], p[1] + dy, p[2]) == DOOR {
                cells.push([p[0], p[1] + dy, p[2]]);
            }
        }
    }
    for c in &cells {
        w.setp(*c, AIR, false);
    }
    settle(w);
    let mut msg = format!("mined {} at ({},{},{}) in {} ticks", name(b), p[0], p[1], p[2], ticks);
    if survival {
        let d = info(b).drop;
        if d != 0 {
            w.agents[ai].add(d, 1);
            msg.push_str(&format!("; got 1 {} (now {})", item_name(d), w.agents[ai].count(d)));
        }
    }
    ok(msg)
}

fn b_hard(b: Block) -> u8 {
    info(b).hardness
}

fn settle(w: &mut World) {
    let mut n = 0;
    while !w.falling.is_empty() && n < 128 {
        w.tick();
        n += 1;
    }
}

fn agent_overlaps(w: &World, p: [i32; 3]) -> Option<String> {
    for a in &w.agents {
        let (mn, mx) = a.aabb();
        if box_hits_block(mn, mx, p) {
            return Some(a.name.clone());
        }
    }
    None
}

fn solid_neighbor(w: &World, p: [i32; 3]) -> bool {
    [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, -1, 0], [0, 1, 0]].iter().any(|d| solid(w.get(p[0] + d[0], p[1] + d[1], p[2] + d[2])))
}

fn replaceable(b: Block) -> bool {
    b == AIR || b == WATER
}

fn has_neighbor(w: &World, p: [i32; 3]) -> bool {
    [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]].iter().any(|d| {
        let b = w.get(p[0] + d[0], p[1] + d[1], p[2] + d[2]);
        b != AIR && b != WATER
    })
}

fn push_out(w: &mut World, cells: &[[i32; 3]]) -> String {
    let mut notes = Vec::new();
    for i in 0..w.agents.len() {
        let (mn, mx) = w.agents[i].aabb();
        if !cells.iter().any(|c| box_hits_block(mn, mx, *c) && solid(w.getp(*c))) {
            continue;
        }
        let b = w.agents[i].block();
        match (1..=8).find_map(|r| nav::nearest_standable(w, b[0], b[1], b[2], r)) {
            Some(s) => {
                w.agents[i].teleport(s);
                w.agents[i].on_ground = solid(w.get(s[0], s[1] - 1, s[2]));
                notes.push(format!("moved agent {} out of the way to ({},{},{})", w.agents[i].name, s[0], s[1], s[2]));
            }
            None => notes.push(format!("agent {} is now inside a block and found no free spot within 8 blocks", w.agents[i].name)),
        }
    }
    notes.join("; ")
}

fn do_place(w: &mut World, ai: usize, b: Block, p: [i32; 3]) -> Outcome {
    if b == AIR {
        return fail("place air: use mine".into());
    }
    if !(0..HEIGHT).contains(&p[1]) {
        return fail(format!("y must be 0..{}", HEIGHT - 1));
    }
    let creative = w.mode == Mode::Creative;
    let free = |c: Block| replaceable(c) || creative && !has(c, UNBREAKABLE);
    let cur = w.getp(p);
    if !free(cur) {
        return fail(format!("({},{},{}) is occupied by {}; {}", p[0], p[1], p[2], name(cur), if creative { "it cannot be replaced" } else { "mine it first" }));
    }
    if !creative {
        if let Err(e) = in_reach(w, ai, p) {
            return fail(e);
        }
    }
    let mut cells = vec![p];
    if b == DOOR {
        let up = [p[0], p[1] + 1, p[2]];
        if !free(w.getp(up)) {
            return fail(format!("a door needs 2 free cells; ({},{},{}) is {}", up[0], up[1], up[2], name(w.getp(up))));
        }
        cells.push(up);
    }
    if solid(b) && !creative {
        if let Some(n) = agent_overlaps(w, p) {
            return fail(format!("agent {} is standing in ({},{},{})", n, p[0], p[1], p[2]));
        }
    }
    let below_solid = solid(w.get(p[0], p[1] - 1, p[2]));
    if b == DOOR && !below_solid {
        return fail(format!("a door needs a solid block below ({},{},{})", p[0], p[1] - 1, p[2]));
    }
    if (b == TORCH || b == LADDER) && !below_solid && !solid_neighbor(w, p) {
        return fail(format!("{} needs a solid block to attach to next to ({},{},{})", name(b), p[0], p[1], p[2]));
    }
    if w.mode == Mode::Survival {
        if !has_neighbor(w, p) {
            return fail(format!("({},{},{}) has no neighbouring block to place against", p[0], p[1], p[2]));
        }
        if !w.agents[ai].take(b, 1) {
            return fail(format!("no {} in inventory", name(b)));
        }
    }
    let mut replaced = None;
    for c in &cells {
        let old = w.getp(*c);
        if old == DOOR {
            for dy in [-1, 1] {
                let q = [c[0], c[1] + dy, c[2]];
                if w.getp(q) == DOOR && !cells.contains(&q) {
                    w.setp(q, AIR, false);
                }
            }
        }
        if !replaceable(old) && old != b && replaced.is_none() {
            replaced = Some(old);
        }
        w.setp(*c, b, true);
    }
    settle(w);
    let mut msg = format!("placed {} at ({},{},{})", name(b), p[0], p[1], p[2]);
    if let Some(old) = replaced {
        msg.push_str(&format!(", replacing {}", name(old)));
    }
    if creative && solid(b) {
        let note = push_out(w, &cells);
        if !note.is_empty() {
            msg.push_str("; ");
            msg.push_str(&note);
        }
    }
    ok(msg)
}

fn bench_near(w: &World, ai: usize) -> bool {
    let b = w.agents[ai].block();
    for dy in -4..=4 {
        for dz in -4..=4 {
            for dx in -4..=4 {
                if w.get(b[0] + dx, b[1] + dy, b[2] + dz) == WORKBENCH {
                    return true;
                }
            }
        }
    }
    false
}

fn do_craft(w: &mut World, ai: usize, it: Item, n: u32) -> Outcome {
    let r = match craft::find(it) {
        Some(r) => r,
        None => return fail(format!("no recipe makes {}; recipes:\n{}", item_name(it), craft::list())),
    };
    if r.bench && !bench_near(w, ai) {
        return fail(format!("{} needs a workbench within 4 blocks (craft workbench: {})", item_name(it), craft::describe(craft::find(WORKBENCH).unwrap())));
    }
    let times = n.div_ceil(r.n);
    let a = &w.agents[ai];
    let missing: Vec<String> = r.ins.iter().filter(|(i, k)| a.count(*i) < k * times).map(|(i, k)| format!("{} {} (have {})", k * times, item_name(*i), a.count(*i))).collect();
    if !missing.is_empty() {
        return fail(format!("cannot craft {} {}: need {}", times * r.n, item_name(it), missing.join(", ")));
    }
    let a = &mut w.agents[ai];
    for (i, k) in r.ins {
        a.take(*i, k * times);
    }
    a.add(it, r.n * times);
    let now = a.count(it);
    w.tick();
    ok(format!("crafted {} {} (now {})", r.n * times, item_name(it), now))
}

fn short_list(v: &[[i32; 3]], n: usize) -> String {
    let mut s: Vec<String> = v.iter().take(n).map(|p| format!("({},{},{})", p[0], p[1], p[2])).collect();
    if v.len() > n {
        s.push(format!("and {} more", v.len() - n));
    }
    s.join(", ")
}

fn put_cells(w: &mut World, ai: usize, cells: &[([i32; 3], Block)], skipped: &mut Vec<[i32; 3]>, short: &mut Vec<Block>, moved: &mut Vec<String>) -> usize {
    let survival = w.mode == Mode::Survival;
    let mut n = 0;
    let mut hit = Vec::new();
    for &(p, b) in cells {
        if !(0..HEIGHT).contains(&p[1]) {
            skipped.push(p);
            continue;
        }
        if w.getp(p) == b {
            continue;
        }
        if solid(b) && agent_overlaps(w, p).is_some() {
            if survival {
                skipped.push(p);
                continue;
            }
            hit.push(p);
        }
        if survival && b != AIR {
            let lower_door = b == DOOR && w.get(p[0], p[1] - 1, p[2]) == DOOR;
            if !lower_door && !w.agents[ai].take(b, 1) {
                skipped.push(p);
                if !short.contains(&b) {
                    short.push(b);
                }
                continue;
            }
        }
        if w.setp(p, b, b != AIR) {
            n += 1;
        }
    }
    if !hit.is_empty() {
        let note = push_out(w, &hit);
        if !note.is_empty() {
            moved.push(note);
        }
    }
    n
}

fn do_fill(w: &mut World, ai: usize, lo: [i32; 3], hi: [i32; 3], b: Block, mode: &FillMode) -> Outcome {
    let a = [lo[0].min(hi[0]), lo[1].min(hi[1]).max(0), lo[2].min(hi[2])];
    let c = [lo[0].max(hi[0]), lo[1].max(hi[1]).min(HEIGHT - 1), lo[2].max(hi[2])];
    let vol = (c[0] - a[0] + 1) as i64 * (c[1] - a[1] + 1).max(0) as i64 * (c[2] - a[2] + 1) as i64;
    if vol > MAX_FILL {
        return fail(format!("fill volume {} exceeds {} cells; split it", vol, MAX_FILL));
    }
    if b == DOOR {
        return fail("fill cannot place doors; use `place door x y z`".into());
    }
    w.ensure_area(a[0], a[2], c[0], c[2]);
    let mut cells = Vec::new();
    for y in a[1]..=c[1] {
        for z in a[2]..=c[2] {
            for x in a[0]..=c[0] {
                let edge = x == a[0] || x == c[0] || y == a[1] || y == c[1] || z == a[2] || z == c[2];
                let cur = w.get(x, y, z);
                let v = match mode {
                    FillMode::Solid => Some(b),
                    FillMode::Hollow => Some(if edge { b } else { AIR }),
                    FillMode::Outline => if edge { Some(b) } else { None },
                    FillMode::Keep => if replaceable(cur) { Some(b) } else { None },
                    FillMode::Replace(r) => if cur == *r { Some(b) } else { None },
                };
                if let Some(v) = v {
                    cells.push(([x, y, z], v));
                }
            }
        }
    }
    let mut skipped = Vec::new();
    let mut short = Vec::new();
    let mut moved = Vec::new();
    let n = put_cells(w, ai, &cells, &mut skipped, &mut short, &mut moved);
    settle(w);
    let mut o = ok(format!("filled {} cells with {} from ({},{},{}) to ({},{},{})", n, name(b), a[0], a[1], a[2], c[0], c[1], c[2]));
    for m in &moved {
        o.msg.push_str(&format!("; {}", m));
    }
    if !skipped.is_empty() {
        o.ok = short.is_empty();
        o.msg.push_str(&format!("; skipped {} cells{}: {}", skipped.len(), if short.is_empty() { String::new() } else { format!(" (ran out of {})", short.iter().map(|b| name(*b)).collect::<Vec<_>>().join(", ")) }, short_list(&skipped, 8)));
    }
    o
}

fn do_build(w: &mut World, ai: usize, bp: &Blueprint, at: [i32; 3], rot: i32, label: &str) -> Outcome {
    let fp = bp.footprint(rot);
    w.ensure_area(at[0] - 1, at[2] - 1, at[0] + fp[0], at[2] + fp[2]);
    let mut skipped = Vec::new();
    let mut short = Vec::new();
    let mut moved = Vec::new();
    let mut total = 0;
    let layers = bp.size[1];
    for y in 0..layers {
        if y > 0 {
            w.end_step();
            w.begin_step(ai, &format!("{} layer {}/{}", label, y + 1, layers));
        }
        let mut cells = Vec::new();
        for z in 0..bp.size[2] {
            for x in 0..bp.size[0] {
                if let Some(b) = bp.cell(x, y, z) {
                    cells.push((bp.world_pos(at, rot, x, y, z), b));
                }
            }
        }
        total += put_cells(w, ai, &cells, &mut skipped, &mut short, &mut moved);
    }
    settle(w);
    let hi = [at[0] + fp[0] - 1, at[1] + fp[1] - 1, at[2] + fp[2] - 1];
    let mut o = ok(format!("built '{}' {}x{}x{} at ({},{},{})-({},{},{}): {} blocks changed", bp.name, fp[0], fp[1], fp[2], at[0], at[1], at[2], hi[0], hi[1], hi[2], total));
    if let Some(m) = moved.last() {
        o.msg.push_str(&format!("; {}", m));
    }
    if !skipped.is_empty() {
        o.ok = short.is_empty();
        o.msg.push_str(&format!("; skipped {} cells{}: {}", skipped.len(), if short.is_empty() { String::new() } else { format!(" (ran out of {})", short.iter().map(|b| name(*b)).collect::<Vec<_>>().join(", ")) }, short_list(&skipped, 8)));
    }
    for wmsg in &bp.warnings {
        o.msg.push_str(&format!("\nblueprint warning: {}", wmsg));
    }
    o
}

pub fn exec(w: &mut World, ai: usize, act: &Action, label: &str) -> Outcome {
    if ai >= w.agents.len() {
        return fail(format!("no agent {}", ai));
    }
    let p = w.agents[ai].block();
    w.ensure_around(p[0], p[2], 1);
    let t0 = w.tick;
    let n0 = w.log.len();
    let first_label = match act {
        Action::Build { bp, .. } if bp.size[1] > 1 => format!("{} layer 1/{}", label, bp.size[1]),
        _ => label.to_string(),
    };
    w.begin_step(ai, &first_label);
    let mut o = match act {
        Action::Move { dir, n } => do_move(w, ai, *dir, *n),
        Action::Goto { x, y, z } => do_goto(w, ai, *x, *y, *z),
        Action::Jump => do_jump(w, ai),
        Action::Mine(p) => do_mine(w, ai, *p),
        Action::Place(b, p) => do_place(w, ai, *b, *p),
        Action::Craft(it, n) => do_craft(w, ai, *it, *n),
        Action::Fill { lo, hi, b, mode } => do_fill(w, ai, *lo, *hi, *b, mode),
        Action::Build { bp, at, rot } => do_build(w, ai, bp, *at, *rot, label),
        Action::Wait(n) => {
            w.agents[ai].input = Input::default();
            for _ in 0..*n {
                w.tick();
            }
            ok(format!("waited {} ticks", n))
        }
        Action::Give(it, n) => {
            if w.mode != Mode::Creative {
                fail("give works only in creative mode".into())
            } else {
                w.agents[ai].add(*it, *n);
                ok(format!("now holding {} {}", w.agents[ai].count(*it), item_name(*it)))
            }
        }
        Action::Tp(p) => do_tp(w, ai, *p),
    };
    w.end_step();
    o.ticks = w.tick - t0;
    o.changed = w.log[n0..].iter().map(|s| s.changes.len()).sum();
    o
}

pub fn run_script(w: &mut World, ai: usize, text: &str, load_bp: &mut dyn FnMut(&str) -> Result<Blueprint, String>) -> Vec<(String, Outcome)> {
    let mut out = Vec::new();
    let lines: Vec<String> = text.split(['\n', ';']).map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && !s.starts_with('#')).collect();
    for (i, line) in lines.iter().enumerate() {
        let o = match parse(line, load_bp) {
            Ok(a) => exec(w, ai, &a, line),
            Err(e) => fail(e),
        };
        let stop = !o.ok;
        out.push((line.clone(), o));
        if stop {
            if i + 1 < lines.len() {
                out.push((String::new(), fail(format!("stopped: {} remaining action(s) not run", lines.len() - i - 1))));
            }
            break;
        }
    }
    out
}

pub fn format_results(r: &[(String, Outcome)]) -> String {
    let mut s = String::new();
    for (line, o) in r {
        if line.is_empty() {
            s.push_str(&format!("{}\n", o.msg));
        } else {
            s.push_str(&format!("{} {}: {}{}\n", if o.ok { "ok  " } else { "FAIL" }, line, o.msg, if o.ticks > 0 { format!(" [{}t]", o.ticks) } else { String::new() }));
        }
    }
    s
}
