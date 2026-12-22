use voxyard_core::actions::run_script;
use voxyard_core::agent::{unit_dir, Agent, Input};
use voxyard_core::block::*;
use voxyard_core::blueprint;
use voxyard_core::nav;
use voxyard_core::save;
use voxyard_core::terrain::mix;
use voxyard_core::{Mode, World};

const TERRAIN: [(u64, u64); 4] = [(1, 0x464257b3a0cb75ac), (7, 0x99285d1019a13b56), (35, 0xea2ae85c794a22f3), (42, 0xf724a6e2de7ccbea)];
const SCRIPT_HASH: u64 = 0xfe614968411db3bb;
const CROWD_HASH: u64 = 0xe69df6b2b16a68b0;

fn nobp(_: &str) -> Result<blueprint::Blueprint, String> {
    Err("none".into())
}

const SCRIPT: &str = "move east 4; move north 3; jump; place planks 3 0 0; give trunk 8; craft planks 16; craft workbench; move south 6; move west 2; wait 15; jump; move east 1";

fn scripted(seed: u64) -> World {
    let mut w = World::new(seed, Mode::Creative);
    let b = w.agents[0].block();
    let script = SCRIPT.replace("place planks 3 0 0", &format!("place planks {} {} {}", b[0] + 2, w.surface_y(b[0] + 2, b[2]) + 1, b[2]));
    let r = run_script(&mut w, 0, &script, &mut nobp);
    for (l, o) in &r {
        println!("{} -> {} {}", l, o.ok, o.msg);
    }
    w
}

fn crowd() -> World {
    let mut w = World::new(3, Mode::Creative);
    let c = w.agents[0].block();
    w.ensure_around(c[0], c[2], 3);
    let mut s = 9u64;
    let mut rnd = |n: i64| {
        s = mix(s);
        (s % n as u64) as i64
    };
    while w.agents.len() < 12 {
        let x = c[0] + rnd(41) as i32 - 20;
        let z = c[2] + rnd(41) as i32 - 20;
        if let Some(p) = nav::column_stand(&w, x, z, c[1]) {
            w.agents.push(Agent::new("x", p));
        }
    }
    for t in 0..3000 {
        if t % 25 == 0 {
            for a in w.agents.iter_mut() {
                let (dx, dz) = unit_dir(rnd(2001) - 1000, rnd(2001) - 1000);
                a.input = Input { dx, dz, jump: rnd(4) == 0, climb: 0 };
            }
        }
        w.tick();
    }
    w
}

#[test]
fn terrain_is_bit_identical() {
    let got: Vec<(u64, u64)> = TERRAIN
        .iter()
        .map(|(seed, _)| {
            let mut w = World::empty(*seed, Mode::Creative);
            w.ensure_area(-24, -24, 23, 23);
            (*seed, w.region_hash([-24, 0, -24], [23, 127, 23]))
        })
        .collect();
    println!("terrain {:x?}", got);
    assert_eq!(got.to_vec(), TERRAIN.to_vec());
}

#[test]
fn same_script_same_world() {
    let a = scripted(7);
    let b = scripted(7);
    assert_eq!(save::save(&a), save::save(&b));
    println!("script hash = {:016x}", a.state_hash());
    assert_eq!(a.state_hash(), SCRIPT_HASH);
}

#[test]
fn save_load_replays_exactly() {
    let a = scripted(7);
    let text = save::save(&a);
    let b = save::load(&text).unwrap();
    assert_eq!(save::save(&b), text);
    assert_eq!(a.state_hash(), b.state_hash());
    let (lo, hi) = a.edit_bounds().unwrap();
    assert_eq!(a.region_hash(lo, hi), b.region_hash(lo, hi));
    let p = a.agents[0].block();
    assert_eq!(a.get(p[0], p[1] - 1, p[2]), b.get(p[0], p[1] - 1, p[2]));
    assert!(solid(b.get(p[0], p[1] - 1, p[2])) || b.agents[0].in_water);
}

#[test]
fn crowd_physics_is_deterministic() {
    let a = crowd();
    let b = crowd();
    assert_eq!(a.state_hash(), b.state_hash());
    println!("crowd hash = {:016x}", a.state_hash());
    assert_eq!(a.state_hash(), CROWD_HASH);
}

#[test]
fn rewind_matches_history() {
    let a = scripted(7);
    let full = save::save(&a);
    let mut b = save::load(&full).unwrap();
    let n = b.log.len();
    let (lo, hi) = a.edit_bounds().unwrap();
    b.rewind_to(0);
    let fresh = World::new(7, Mode::Creative);
    assert_eq!(b.region_hash(lo, hi), fresh.region_hash(lo, hi));
    assert!(n > 0);
}
