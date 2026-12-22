use voxyard_core::actions::{format_results, run_script};
use voxyard_core::block::*;
use voxyard_core::blueprint::{self, Blueprint};
use voxyard_core::check::{check, Opts, Report};
use voxyard_core::{Mode, World};

const G: i32 = 50;

fn load(name: &str) -> Result<Blueprint, String> {
    let p = format!("{}/tests/golden/{}.json", env!("CARGO_MANIFEST_DIR"), name.trim_end_matches(".json"));
    let s = std::fs::read_to_string(&p).map_err(|e| format!("{}: {}", p, e))?;
    blueprint::parse(&s)
}

fn flat() -> World {
    World::new_flat(G, Mode::Creative)
}

fn run(w: &mut World, script: &str) {
    let r = run_script(w, 0, script, &mut load);
    let t = format_results(&r);
    assert!(r.iter().all(|(_, o)| o.ok), "{}", t);
}

fn checked(w: &World) -> Report {
    let r = check(w, &Opts::default());
    println!("{}", r.text());
    r
}

fn kinds(r: &Report) -> Vec<&'static str> {
    r.issues.iter().map(|i| i.kind).collect()
}

#[test]
fn good_cottage_passes() {
    let mut w = flat();
    run(&mut w, "build cottage at 4 51 4");
    let r = checked(&w);
    assert!(r.ok(), "{}", r.text());
    assert_eq!(r.issues.len(), 0, "{}", r.text());
    assert_eq!(r.structures.len(), 1);
    assert_eq!(r.structures[0].kind, "house");
    assert_eq!(r.structures[0].rooms, 1);
    assert_eq!(r.structures[0].doors, 1);
}

#[test]
fn roof_holes_found_and_fixed() {
    let mut w = flat();
    run(&mut w, "build cottage_roof_holes at 4 51 4");
    let r = checked(&w);
    assert_eq!(kinds(&r), vec!["roof_hole"]);
    let mut cells = r.issues[0].cells.clone();
    cells.sort();
    assert_eq!(cells, vec![[6, 55, 6], [8, 55, 8], [9, 55, 9]]);
    assert!(r.issues[0].message.starts_with("house has 3 holes in the roof at (6,55,6)"), "{}", r.issues[0].message);
    let fix = r.issues[0].fix.clone();
    run(&mut w, &fix);
    assert!(checked(&w).ok());
}

#[test]
fn ragged_llm_row_makes_a_hole() {
    let bp = load("cottage_ragged").unwrap();
    assert_eq!(bp.warnings.len(), 1, "{:?}", bp.warnings);
    let mut w = flat();
    run(&mut w, "build cottage_ragged at 4 51 4");
    let r = checked(&w);
    assert_eq!(kinds(&r), vec!["roof_hole"]);
    assert_eq!(r.issues[0].cells, vec![[9, 55, 6]]);
}

#[test]
fn raised_door_unreachable_then_stairs_fix_it() {
    let mut w = flat();
    run(&mut w, "build cottage_raised at 4 51 4");
    let r = checked(&w);
    assert_eq!(kinds(&r), vec!["door_unreachable"], "{}", r.text());
    let i = &r.issues[0];
    assert_eq!(i.at, [7, 54, 10]);
    assert!(i.message.contains("threshold is 3 blocks above the ground at (7,50,11)"), "{}", i.message);
    run(&mut w, &i.fix.clone());
    let r2 = checked(&w);
    assert!(r2.ok(), "{}", r2.text());
}

#[test]
fn dark_room() {
    let mut w = flat();
    run(&mut w, "build cottage_dark at 4 51 4");
    let r = checked(&w);
    assert_eq!(kinds(&r), vec!["room_dark"]);
    assert!(r.issues[0].message.starts_with("room has no light"));
    run(&mut w, &r.issues[0].fix.clone());
    assert!(checked(&w).ok());
}

#[test]
fn bridge_span_unsupported() {
    let mut w = flat();
    run(&mut w, "build bridge_span12 at 20 51 0");
    let r = checked(&w);
    assert_eq!(kinds(&r), vec!["span_unsupported"], "{}", r.text());
    assert!(r.issues[0].message.starts_with("bridge span unsupported over 12 blocks from (20,54,1) to (20,54,12), 3 wide"), "{}", r.issues[0].message);
    assert_eq!(r.structures[0].kind, "bridge");
    run(&mut w, &r.issues[0].fix.clone());
    let r2 = checked(&w);
    assert!(r2.ok(), "{}", r2.text());
    let mut w2 = flat();
    run(&mut w2, "build bridge_ok at 20 51 0");
    assert!(checked(&w2).ok());
}

#[test]
fn stairs_too_steep() {
    let mut w = flat();
    run(&mut w, "build stairs_ok at 0 51 6");
    assert!(checked(&w).ok());
    let mut w = flat();
    run(&mut w, "build stairs_steep at 0 51 6");
    let r = checked(&w);
    assert_eq!(kinds(&r), vec!["stairs_steep"], "{}", r.text());
    assert_eq!(r.issues[0].message, "stairs too steep at (2,54,6): rises 2 blocks in one step (max 1)");
}

#[test]
fn floating_platform() {
    let mut w = flat();
    run(&mut w, "build platform at 5 55 5");
    let r = checked(&w);
    assert_eq!(kinds(&r), vec!["floats"]);
    assert!(r.issues[0].message.contains("lowest block (5,55,5) is 4 blocks above the turf at (5,50,5)"), "{}", r.issues[0].message);
    run(&mut w, &r.issues[0].fix.clone());
    assert!(checked(&w).ok());
}

#[test]
fn blueprint_diff_reports_missing_and_wrong() {
    let mut w = flat();
    run(&mut w, "build cottage at 4 51 4");
    w.set(6, 55, 6, AIR, false);
    w.set(7, 55, 7, AIR, false);
    w.set(4, 52, 6, BRICK, true);
    let bp = load("cottage").unwrap();
    let r = check(&w, &Opts { blueprint: Some((bp, [4, 51, 4], 0)), ..Opts::default() });
    println!("{}", r.text());
    let d = r.diff.as_ref().unwrap();
    assert_eq!(d.missing.len(), 2);
    assert_eq!(d.wrong.len(), 1);
    assert_eq!(d.wrong[0], ([4, 52, 6], PLANKS, BRICK));
    assert!(kinds(&r).contains(&"blueprint_missing"));
    assert!(kinds(&r).contains(&"blueprint_wrong"));
    assert!(kinds(&r).contains(&"roof_hole"));
    let j = r.json().to_string();
    assert!(j.contains("\"want\":\"planks\",\"got\":\"brick\""));
}

#[test]
fn rotated_build_still_passes() {
    for rot in [90, 180, 270] {
        let mut w = flat();
        run(&mut w, &format!("build cottage at 4 51 4 rotate {}", rot));
        let r = checked(&w);
        assert!(r.ok(), "rot {}: {}", rot, r.text());
        let bp = load("cottage").unwrap();
        let r = check(&w, &Opts { blueprint: Some((bp, [4, 51, 4], rot)), ..Opts::default() });
        assert_eq!(r.diff.unwrap().missing.len(), 0);
    }
}
