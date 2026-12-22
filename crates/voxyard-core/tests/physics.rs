use voxyard_core::actions::{exec, parse, run_script, format_results};
use voxyard_core::block::*;
use voxyard_core::blueprint;
use voxyard_core::observe;
use voxyard_core::{Mode, World};

fn nobp(_: &str) -> Result<blueprint::Blueprint, String> {
    Err("no blueprints".into())
}

#[test]
fn spawn_and_walk() {
    let mut w = World::new(7, Mode::Creative);
    for _ in 0..40 {
        w.tick();
    }
    assert!(w.agents[0].on_ground, "agent should land");
    let b0 = w.agents[0].block();
    let r = run_script(&mut w, 0, "move east 3; move north 2; jump", &mut nobp);
    println!("{}", format_results(&r));
    println!("{}", observe::observe_text(&w, 0, 5));
    let b1 = w.agents[0].block();
    assert!(b1 != b0);
}

#[test]
fn place_mine_craft_survival() {
    let mut w = World::new(11, Mode::Survival);
    for _ in 0..40 {
        w.tick();
    }
    let b = w.agents[0].block();
    w.agents[0].add(TRUNK, 3);
    let wy = w.surface_y(b[0] + 2, b[2]) + 1;
    let my = w.surface_y(b[0] + 1, b[2]);
    let r = run_script(&mut w, 0, &format!("craft planks 12; craft workbench; place workbench {} {} {}; craft stick 4; craft wood_pick; mine {} {} {}", b[0] + 2, wy, b[2], b[0] + 1, my, b[2]), &mut nobp);
    println!("{}", format_results(&r));
    assert!(r.iter().all(|(_, o)| o.ok));
    assert_eq!(w.agents[0].count(ITEM_WOOD_PICK), 1);
    let _ = parse("place planks (1, 2, 3)", &mut nobp).unwrap();
    let a = parse("fill 0 60 0 2 62 2 planks hollow", &mut nobp).unwrap();
    let o = exec(&mut w, 0, &a, "fill");
    println!("{}", o.msg);
}
