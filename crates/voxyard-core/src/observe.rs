use crate::block::*;
use crate::json::Json;
use crate::terrain::HEIGHT;
use crate::world::World;

struct Near {
    what: &'static str,
    at: [i32; 3],
    dist: i32,
}

fn compass(dx: i32, dz: i32) -> String {
    let mut s = String::new();
    if dz < 0 && (-dz) * 2 >= dx.abs() {
        s.push('N');
    }
    if dz > 0 && dz * 2 >= dx.abs() {
        s.push('S');
    }
    if dx > 0 && dx * 2 >= dz.abs() {
        s.push('E');
    }
    if dx < 0 && (-dx) * 2 >= dz.abs() {
        s.push('W');
    }
    if s.is_empty() {
        s.push_str("here");
    }
    s
}

fn nearby(w: &World, c: [i32; 3], r: i32) -> Vec<Near> {
    let wanted: &[(Block, &'static str)] = &[
        (WATER, "water"),
        (TRUNK, "tree"),
        (COAL_ORE, "coal_ore"),
        (IRON_ORE, "iron_ore"),
        (STONE, "stone"),
        (SAND, "sand"),
        (WORKBENCH, "workbench"),
        (DOOR, "door"),
    ];
    let mut best: Vec<Option<Near>> = wanted.iter().map(|_| None).collect();
    let mut placed_best: Option<Near> = None;
    for dy in -6..=8 {
        let y = c[1] + dy;
        if !(0..HEIGHT).contains(&y) {
            continue;
        }
        for dz in -r..=r {
            for dx in -r..=r {
                let (x, z) = (c[0] + dx, c[2] + dz);
                let b = w.get(x, y, z);
                if b == AIR {
                    continue;
                }
                let d = dx.abs().max(dz.abs()).max(dy.abs());
                let exposed = b != STONE && b != COAL_ORE && b != IRON_ORE || [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, 0, 1], [0, 0, -1]].iter().any(|o| !opaque(w.get(x + o[0], y + o[1], z + o[2])));
                if !exposed {
                    continue;
                }
                if let Some(i) = wanted.iter().position(|(wb, _)| *wb == b) {
                    if best[i].as_ref().map(|n| d < n.dist).unwrap_or(true) {
                        best[i] = Some(Near { what: wanted[i].1, at: [x, y, z], dist: d });
                    }
                }
                if w.is_placed(x, y, z) && placed_best.as_ref().map(|n| d < n.dist).unwrap_or(true) {
                    placed_best = Some(Near { what: "built block", at: [x, y, z], dist: d });
                }
            }
        }
    }
    let mut v: Vec<Near> = best.into_iter().flatten().collect();
    if let Some(p) = placed_best {
        v.push(p);
    }
    v.sort_by_key(|n| n.dist);
    v
}

pub fn others(w: &World, ai: usize) -> Vec<(String, [i32; 3], i32, String)> {
    let b = w.agents[ai].block();
    let mut v: Vec<(String, [i32; 3], i32, String)> = Vec::new();
    for (i, a) in w.agents.iter().enumerate() {
        if i == ai {
            continue;
        }
        let p = a.block();
        let d = (p[0] - b[0]).abs().max((p[2] - b[2]).abs()).max((p[1] - b[1]).abs());
        let at = v.iter().position(|e| e.2 > d).unwrap_or(v.len());
        v.insert(at, (a.name.clone(), p, d, compass(p[0] - b[0], p[2] - b[2])));
    }
    v
}

pub fn others_line(w: &World, ai: usize, max: usize) -> Option<String> {
    let o = others(w, ai);
    if o.is_empty() {
        return None;
    }
    let mut items: Vec<String> = o.iter().take(max).map(|(n, p, d, dir)| format!("{} ({},{},{}) {} {}", n, p[0], p[1], p[2], d, dir)).collect();
    if o.len() > max {
        items.push(format!("and {} more", o.len() - max));
    }
    Some(format!("other agents: {}", items.join("; ")))
}

fn height_char(d: i32) -> char {
    match d {
        0 => '0',
        1..=9 => (b'0' + d as u8) as char,
        -9..=-1 => (b'a' + (-d - 1) as u8) as char,
        d if d > 9 => '+',
        _ => '-',
    }
}

pub fn observe_text(w: &World, ai: usize, radius: i32) -> String {
    let r = radius.clamp(2, 16);
    let a = &w.agents[ai];
    let b = a.block();
    let p = a.posf();
    let mut s = String::new();
    s.push_str(&format!("tick {} ({:.1} s)  mode {}  agent {}\n", w.tick, w.tick as f64 / 20.0, w.mode.name(), a.name));
    let under = w.get(b[0], b[1] - 1, b[2]);
    let state = if a.on_ladder {
        "on a ladder".to_string()
    } else if a.in_water {
        "swimming".to_string()
    } else if a.on_ground {
        format!("standing on {}", name(under))
    } else {
        "in the air".to_string()
    };
    s.push_str(&format!("position ({:.2}, {:.2}, {:.2})  block ({},{},{})  {}\n", p[0], p[1], p[2], b[0], b[1], b[2], state));
    let inv: Vec<String> = a.inv.iter().enumerate().filter(|(_, n)| **n > 0).map(|(i, n)| format!("{} {}", item_name(i as Item), n)).collect();
    s.push_str(&format!("inventory: {}{}\n", if inv.is_empty() { "empty".to_string() } else { inv.join(", ") }, if w.mode.name() == "creative" { "  (creative: every block is free to place)" } else { "" }));
    if let Some(l) = others_line(w, ai, 20) {
        s.push_str(&l);
        s.push('\n');
    }
    let near = nearby(w, b, r.max(8));
    if !near.is_empty() {
        let items: Vec<String> = near.iter().take(8).map(|n| format!("{} {} {} ({},{},{})", n.what, n.dist, compass(n.at[0] - b[0], n.at[2] - b[2]), n.at[0], n.at[1], n.at[2])).collect();
        s.push_str(&format!("nearby: {}\n", items.join("; ")));
    }
    s.push_str(&format!("grids: rows north->south z {}..{}, columns west->east x {}..{}, @ = you\n", b[2] - r, b[2] + r, b[0] - r, b[0] + r));
    for (label, dy) in [("below feet", -1), ("feet", 0), ("head", 1)] {
        s.push_str(&format!("layer y={} ({}):\n", b[1] + dy, label));
        for z in b[2] - r..=b[2] + r {
            let row: String = (b[0] - r..=b[0] + r)
                .map(|x| if x == b[0] && z == b[2] && dy >= 0 { '@' } else { info(w.get(x, b[1] + dy, z)).ch })
                .collect();
            s.push_str(&row);
            s.push('\n');
        }
    }
    s.push_str("surface (top block | ground height vs your feet: 0 same, 1-9 higher, a-i 1-9 lower):\n");
    for z in b[2] - r..=b[2] + r {
        let mut tops = String::new();
        let mut hs = String::new();
        for x in b[0] - r..=b[0] + r {
            let mut y = HEIGHT - 1;
            while y > 0 && w.get(x, y, z) == AIR {
                y -= 1;
            }
            tops.push(if x == b[0] && z == b[2] { '@' } else { info(w.get(x, y, z)).ch });
            hs.push(height_char(y + 1 - b[1]));
        }
        s.push_str(&tops);
        s.push_str(" | ");
        s.push_str(&hs);
        s.push('\n');
    }
    let mut used: Vec<Block> = Vec::new();
    for z in b[2] - r..=b[2] + r {
        for x in b[0] - r..=b[0] + r {
            for dy in -1..=1 {
                let bb = w.get(x, b[1] + dy, z);
                if !used.contains(&bb) {
                    used.push(bb);
                }
            }
        }
    }
    used.sort();
    let leg: Vec<String> = used.iter().map(|bb| format!("{}={}", info(*bb).ch, name(*bb))).collect();
    s.push_str(&format!("legend: {}\n", leg.join(" ")));
    s
}

pub fn observe_json(w: &World, ai: usize, radius: i32) -> Json {
    let r = radius.clamp(2, 16);
    let a = &w.agents[ai];
    let b = a.block();
    let p = a.posf();
    let inv = Json::Obj(a.inv.iter().enumerate().filter(|(_, n)| **n > 0).map(|(i, n)| (item_name(i as Item).to_string(), Json::from(*n))).collect());
    let near: Vec<Json> = nearby(w, b, r.max(8)).iter().take(8).map(|n| Json::obj().set("what", n.what).set("at", n.at).set("dist", n.dist).set("dir", compass(n.at[0] - b[0], n.at[2] - b[2]))).collect();
    let mut layers = Vec::new();
    for dy in -1..=1 {
        let rows: Vec<Json> = (b[2] - r..=b[2] + r).map(|z| Json::Str((b[0] - r..=b[0] + r).map(|x| info(w.get(x, b[1] + dy, z)).ch).collect())).collect();
        layers.push(Json::obj().set("y", b[1] + dy).set("rows", rows));
    }
    let mut heights = Vec::new();
    let mut tops = Vec::new();
    for z in b[2] - r..=b[2] + r {
        let mut hr = Vec::new();
        let mut tr = String::new();
        for x in b[0] - r..=b[0] + r {
            let mut y = HEIGHT - 1;
            while y > 0 && w.get(x, y, z) == AIR {
                y -= 1;
            }
            hr.push(Json::from(y));
            tr.push(info(w.get(x, y, z)).ch);
        }
        heights.push(Json::Arr(hr));
        tops.push(Json::Str(tr));
    }
    Json::obj()
        .set("tick", w.tick)
        .set("mode", w.mode.name())
        .set(
            "agent",
            Json::obj()
                .set("name", a.name.as_str())
                .set("pos", Json::Arr(p.iter().map(|v| Json::Num((v * 100.0).round() / 100.0)).collect()))
                .set("block", b)
                .set("on_ground", a.on_ground)
                .set("in_water", a.in_water)
                .set("on_ladder", a.on_ladder),
        )
        .set("inventory", inv)
        .set("other_agents", others(w, ai).into_iter().map(|(n, p, d, dir)| Json::obj().set("name", n).set("block", p).set("dist", d).set("dir", dir)).collect::<Vec<Json>>())
        .set("nearby", near)
        .set("grid", Json::obj().set("x0", b[0] - r).set("z0", b[2] - r).set("layers", layers).set("surface_top", tops).set("surface_y", heights))
        .set("legend", Json::Obj(BLOCKS.iter().map(|bi| (bi.ch.to_string(), Json::from(bi.name))).collect()))
}
