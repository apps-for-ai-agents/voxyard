use std::time::Instant;
use voxyard_core::actions::run_script;
use voxyard_core::agent::{unit_dir, Input, U};
use voxyard_core::block::*;
use voxyard_core::check::{check, Opts};
use voxyard_core::json::Json;
use voxyard_core::nav;
use voxyard_core::observe;
use voxyard_core::terrain::mix;
use voxyard_core::{Mode, World};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(1);
        mix(self.0)
    }
    fn range(&mut self, n: i64) -> i64 {
        (self.next() % n as u64) as i64
    }
}

fn tick_world(n_agents: usize, ticks: u64) -> (f64, u64, u64, f64) {
    let mut w = World::new(1, Mode::Creative);
    let c = w.agents[0].block();
    w.ensure_around(c[0], c[2], 4);
    let mut rng = Rng(42);
    while w.agents.len() < n_agents {
        let x = c[0] + rng.range(61) as i32 - 30;
        let z = c[2] + rng.range(61) as i32 - 30;
        if let Some(p) = nav::column_stand(&w, x, z, c[1]) {
            let name = format!("a{}", w.agents.len());
            w.agents.push(voxyard_core::agent::Agent::new(&name, p));
        }
    }
    w.agents.truncate(n_agents);
    let center = [c[0] * U, c[2] * U];
    let steer = |w: &mut World, rng: &mut Rng, only_blocked: bool| {
        for a in w.agents.iter_mut() {
            if only_blocked && !a.blocked {
                continue;
            }
            let away = [(a.pos[0] - center[0]) as i64, (a.pos[2] - center[1]) as i64];
            let (dx, dz) = if away[0].abs() > 40 * U as i64 || away[1].abs() > 40 * U as i64 {
                let (cx, cz) = unit_dir(-away[0], -away[1]);
                let side = rng.range(1601) - 800;
                unit_dir(cx as i64 * 1024 - cz as i64 * side, cz as i64 * 1024 + cx as i64 * side)
            } else {
                unit_dir(rng.range(2001) - 1000, rng.range(2001) - 1000)
            };
            a.input = Input { dx, dz, jump: rng.range(10) == 0 || a.in_water, climb: 0 };
        }
    };
    steer(&mut w, &mut rng, false);
    for _ in 0..200 {
        w.tick();
    }
    let mut walked = vec![0i64; w.agents.len()];
    let mut last: Vec<[i32; 3]> = w.agents.iter().map(|a| a.pos).collect();
    let t0 = Instant::now();
    for i in 0..ticks {
        if i % 10 == 0 {
            steer(&mut w, &mut rng, i % 80 != 0);
        }
        if i % 40 == 0 {
            for (k, a) in w.agents.iter().enumerate() {
                walked[k] += ((a.pos[0] - last[k][0]) as i64).abs() + ((a.pos[2] - last[k][2]) as i64).abs();
                last[k] = a.pos;
            }
        }
        w.tick();
    }
    let secs = t0.elapsed().as_secs_f64();
    let avg = walked.iter().sum::<i64>() as f64 / walked.len() as f64 / U as f64;
    (secs, ticks, w.state_hash(), avg)
}

fn actions_run(n: usize) -> (f64, u64, usize, usize) {
    let mut w = World::new(1, Mode::Creative);
    w.agents[0].add(TRUNK, 100000);
    let mut ok = 0;
    let mut sim = 0u64;
    let t0 = Instant::now();
    for i in 0..n {
        let b = w.agents[0].block();
        let line = match i % 10 {
            0 => "move east 2".to_string(),
            1 => "move south 2".to_string(),
            2 => "move west 2".to_string(),
            3 => "move north 2".to_string(),
            4 => "jump".to_string(),
            5 => format!("place planks {} {} {}", b[0] + 2, b[1], b[2]),
            6 => format!("mine {} {} {}", b[0] + 2, b[1], b[2]),
            7 => "craft planks 4".to_string(),
            8 => {
                let s = observe::observe_text(&w, 0, 5);
                if !s.is_empty() {
                    ok += 1;
                }
                continue;
            }
            _ => {
                let r = check(&w, &Opts::default());
                if r.lo[0] <= r.hi[0] || r.structures.is_empty() {
                    ok += 1;
                }
                continue;
            }
        };
        let t = w.tick;
        let r = run_script(&mut w, 0, &line, &mut |_| Err("none".into()));
        sim += w.tick - t;
        if r.iter().all(|(_, o)| o.ok) {
            ok += 1;
        }
    }
    (t0.elapsed().as_secs_f64(), sim, ok, n)
}

pub fn run(agents: usize, ticks: u64, actions: usize, json: bool) -> Result<(), String> {
    let agents = agents.max(1);
    let (s1, t1, h1, d1) = tick_world(1, ticks);
    let (sn, tn, hn, dn) = tick_world(agents, ticks / 4);
    let (sa, sim, okn, na) = actions_run(actions);
    let tps1 = t1 as f64 / s1;
    let tpsn = tn as f64 / sn;
    if json {
        let j = Json::obj()
            .set("ticks_per_second_1_agent", tps1.round())
            .set("ticks_per_second_n_agents", tpsn.round())
            .set("agents", agents)
            .set("speedup_vs_20tps_1_agent", (tps1 / 20.0).round())
            .set("speedup_vs_20tps_n_agents", (tpsn / 20.0).round())
            .set("blocks_walked_per_agent_1", d1.round())
            .set("blocks_walked_per_agent_n", dn.round())
            .set("actions", na)
            .set("actions_ok", okn)
            .set("actions_seconds", (sa * 1e4).round() / 1e4)
            .set("actions_sim_ticks", sim)
            .set("actions_at_20tps_seconds", sim as f64 / 20.0)
            .set("state_hash_1", format!("{:016x}", h1))
            .set("state_hash_n", format!("{:016x}", hn));
        println!("{}", j.pretty());
    } else {
        println!("voxyard bench (one thread, seed 1, hills, agents walking and jumping at random)");
        println!("  1 agent    : {:>12.0} ticks/s  ({} ticks in {:.3} s, walked {:.0} blocks)  = {:.0}x a 20 TPS server", tps1, t1, s1, d1, tps1 / 20.0);
        println!("  {} agents  : {:>12.0} ticks/s  ({} ticks in {:.3} s, each walked {:.0} blocks)  = {:.0}x a 20 TPS server", agents, tpsn, tn, sn, dn, tpsn / 20.0);
        println!("  {} agent actions (move, jump, place, mine, craft, observe, check): {:.1} ms total, {:.1} us each, {} ok", na, sa * 1000.0, sa * 1e6 / na as f64, okn);
        println!("    they used {} simulated ticks = {:.0} s of game time on a 20 TPS server", sim, sim as f64 / 20.0);
        println!("  determinism hashes: {:016x} {:016x}", h1, hn);
    }
    Ok(())
}
