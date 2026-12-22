use crate::agent::{Agent, INV_SLOTS};
use crate::block::*;
use crate::json::{write_str, Json};
use crate::world::{Change, Mode, Step, World};
use std::fmt::Write;

pub const FORMAT: &str = "voxyard-world";
pub const VERSION: i64 = 1;

pub fn save(w: &World) -> String {
    let mut s = String::new();
    let terrain = match w.flat {
        Some(g) => format!("flat:{}", g),
        None => "hills".to_string(),
    };
    let _ = write!(s, "{{\"format\":\"{}\",\"version\":{},\"seed\":{},\"terrain\":\"{}\",\"mode\":\"{}\",\"tick\":{},\n\"agents\":[", FORMAT, VERSION, w.seed, terrain, w.mode.name(), w.tick);
    for (i, a) in w.agents.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str("\n{\"name\":");
        write_str(&a.name, &mut s);
        let _ = write!(s, ",\"pos\":[{},{},{}],\"vel\":[{},{},{}],\"inv\":{{", a.pos[0], a.pos[1], a.pos[2], a.vel[0], a.vel[1], a.vel[2]);
        let mut first = true;
        for (it, &n) in a.inv.iter().enumerate() {
            if n > 0 {
                if !first {
                    s.push(',');
                }
                first = false;
                let _ = write!(s, "\"{}\":{}", item_name(it as Item), n);
            }
        }
        s.push_str("}}");
    }
    s.push_str("],\n\"steps\":[");
    for (i, st) in w.log.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        let _ = write!(s, "\n{{\"tick\":{},\"agent\":{},\"action\":", st.tick, st.agent);
        write_str(&st.action, &mut s);
        let _ = write!(s, ",\"pos\":[{},{},{}],\"set\":[", st.pos[0], st.pos[1], st.pos[2]);
        for (j, c) in st.changes.iter().enumerate() {
            if j > 0 {
                s.push(',');
            }
            let _ = write!(s, "[{},{},{},\"{}\",{}]", c.pos[0], c.pos[1], c.pos[2], name(c.new), c.placed as u8);
        }
        s.push_str("]}");
    }
    s.push_str("\n]}\n");
    s
}

fn arr3(v: Option<&Json>) -> Result<[i32; 3], String> {
    let a = v.and_then(|v| v.as_arr()).ok_or("expected [x,y,z]")?;
    if a.len() != 3 {
        return Err("expected 3 numbers".into());
    }
    let mut o = [0; 3];
    for k in 0..3 {
        o[k] = a[k].as_i64().ok_or("expected number")? as i32;
    }
    Ok(o)
}

pub fn parse_steps(j: &Json) -> Result<Vec<(Step, Vec<([i32; 3], Block, bool)>)>, String> {
    let mut out = Vec::new();
    for st in j.get("steps").and_then(|v| v.as_arr()).map(|v| v.as_slice()).unwrap_or(&[]) {
        let tick = st.i64_of("tick").unwrap_or(0) as u64;
        let agent = st.i64_of("agent").unwrap_or(0) as usize;
        let action = st.str_of("action").unwrap_or("").to_string();
        let pos = arr3(st.get("pos")).unwrap_or([0; 3]);
        let mut sets = Vec::new();
        for c in st.get("set").and_then(|v| v.as_arr()).map(|v| v.as_slice()).unwrap_or(&[]) {
            let a = c.as_arr().ok_or("bad change")?;
            if a.len() < 4 {
                return Err("change needs [x,y,z,block,placed]".into());
            }
            let p = [a[0].as_i64().ok_or("bad x")? as i32, a[1].as_i64().ok_or("bad y")? as i32, a[2].as_i64().ok_or("bad z")? as i32];
            let b = match &a[3] {
                Json::Str(n) => block_named(n).ok_or_else(|| format!("unknown block '{}'", n))?,
                v => v.as_i64().ok_or("bad block")? as Block,
            };
            let placed = a.get(4).and_then(|v| v.as_i64()).unwrap_or(0) != 0;
            sets.push((p, b, placed));
        }
        out.push((Step { tick, agent, action, pos, changes: Vec::new() }, sets));
    }
    Ok(out)
}

pub fn load(src: &str) -> Result<World, String> {
    let j = Json::parse(src)?;
    if j.str_of("format") != Some(FORMAT) {
        return Err("not a voxyard world file (format field missing)".into());
    }
    let seed = j.get("seed").and_then(|v| v.as_f64()).ok_or("missing seed")? as u64;
    let mode = j.str_of("mode").and_then(Mode::parse).unwrap_or(Mode::Creative);
    let mut w = World::empty(seed, mode);
    if let Some(t) = j.str_of("terrain") {
        if let Some(g) = t.strip_prefix("flat:") {
            w.flat = Some(g.trim().parse::<i32>().map_err(|_| format!("bad terrain '{}'", t))?);
        } else if t != "hills" {
            return Err(format!("unknown terrain '{}'", t));
        }
    }
    for (step, sets) in parse_steps(&j)? {
        apply_step(&mut w, step, &sets);
    }
    w.tick = j.i64_of("tick").unwrap_or(0) as u64;
    for a in j.get("agents").and_then(|v| v.as_arr()).map(|v| v.as_slice()).unwrap_or(&[]) {
        let mut ag = Agent::new(a.str_of("name").unwrap_or("a"), [0, 0, 0]);
        ag.pos = arr3(a.get("pos"))?;
        ag.vel = arr3(a.get("vel")).unwrap_or([0; 3]);
        ag.fall_top = ag.pos[1];
        if let Some(inv) = a.get("inv").and_then(|v| v.as_obj()) {
            for (k, v) in inv {
                if let Some(it) = item_named(k) {
                    if (it as usize) < INV_SLOTS {
                        ag.inv[it as usize] = v.as_i64().unwrap_or(0).max(0) as u32;
                    }
                }
            }
        }
        w.agents.push(ag);
    }
    if w.agents.is_empty() {
        let sp = match w.flat {
            Some(g) => [0, g + 1, 0],
            None => crate::terrain::spawn_point(seed),
        };
        w.agents.push(Agent::new("a", sp));
    }
    let p = w.agents[0].block();
    w.ensure_around(p[0], p[2], 1);
    for i in 0..w.agents.len() {
        crate::agent::refresh_contacts(&mut w, i);
    }
    Ok(w)
}

pub fn apply_step(w: &mut World, mut step: Step, sets: &[([i32; 3], Block, bool)]) {
    for &(p, b, placed) in sets {
        let old = w.getp(p);
        let old_placed = w.is_placed(p[0], p[1], p[2]);
        w.setp(p, b, placed);
        step.changes.push(Change { pos: p, old, new: b, placed, old_placed });
    }
    w.falling.clear();
    w.log.push(step);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn save_load_roundtrip() {
        let mut w = World::new(9, Mode::Creative);
        let p = w.agents[0].block();
        w.begin_step(0, "place planks");
        w.set(p[0] + 2, p[1], p[2], PLANKS, true);
        w.set(p[0] + 2, p[1] + 1, p[2], GLASS, true);
        w.end_step();
        w.agents[0].add(PLANKS, 5);
        let s = save(&w);
        let w2 = load(&s).unwrap();
        assert_eq!(w2.get(p[0] + 2, p[1] + 1, p[2]), GLASS);
        assert!(w2.is_placed(p[0] + 2, p[1], p[2]));
        assert_eq!(w2.agents[0].count(PLANKS), 5);
        assert_eq!(w.state_hash(), w2.state_hash());
        assert_eq!(save(&w2), s);
    }
}
