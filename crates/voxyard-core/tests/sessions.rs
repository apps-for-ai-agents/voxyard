use voxyard_core::block::block_named;
use voxyard_core::check::{check, Opts, Report};
use voxyard_core::{Mode, World};

fn load(name: &str) -> World {
    let p = format!("{}/tests/worlds/{}.txt", env!("CARGO_MANIFEST_DIR"), name);
    let s = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {}", p, e));
    let mut lines = s.lines();
    let head: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
    let seed: u64 = head[1].parse().unwrap();
    let mut w = match head[2].strip_prefix("flat:") {
        Some(y) => World::new_flat(y.parse().unwrap(), Mode::Creative),
        None => World::new(seed, Mode::Creative),
    };
    let rows: Vec<(i32, i32, i32, i32, u8, bool)> = lines
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let b = block_named(f[4]).unwrap_or_else(|| panic!("unknown block {}", f[4]));
            (f[0].parse().unwrap(), f[1].parse().unwrap(), f[2].parse().unwrap(), f[3].parse().unwrap(), b, f[5] == "1")
        })
        .collect();
    let (x0, x1) = (rows.iter().map(|r| r.0).min().unwrap(), rows.iter().map(|r| r.1).max().unwrap());
    let (z0, z1) = (rows.iter().map(|r| r.3).min().unwrap(), rows.iter().map(|r| r.3).max().unwrap());
    w.ensure_area(x0 - 40, z0 - 40, x1 + 40, z1 + 40);
    w.begin_step(0, "replay");
    for (a, b, y, z, blk, placed) in rows {
        for x in a..=b {
            w.set(x, y, z, blk, placed);
        }
    }
    w.end_step();
    assert!(w.placed_bounds().is_some(), "{}: nothing placed", name);
    w
}

fn errors(r: &Report) -> Vec<&'static str> {
    r.issues.iter().filter(|i| i.severity == voxyard_core::check::Severity::Error).map(|i| i.kind).collect()
}

fn assert_errors(name: &str, want: &[&str]) {
    let w = load(name);
    let r = check(&w, &Opts::default());
    let mut got = errors(&r);
    got.sort();
    let mut want: Vec<&str> = want.to_vec();
    want.sort();
    assert_eq!(got, want, "{}:\n{}", name, r.text());
}

#[test]
fn castle_tower_tops_with_merlons_are_not_roof_holes() {
    assert_errors("a1-castle-sonnet", &[]);
}

#[test]
fn castle_courtyard_and_wall_walks_pass() {
    assert_errors("a2-castle-opus", &[]);
}

#[test]
fn village_of_twenty_buildings_passes() {
    assert_errors("b1-village-sonnet", &[]);
    assert_errors("b2-village-opus", &[]);
}

#[test]
fn lighthouses_pass() {
    assert_errors("c1-lighthouse-sonnet", &[]);
    assert_errors("c2-lighthouse-opus", &[]);
}

#[test]
fn towns_joined_by_streets_pass() {
    assert_errors("d1-town-sonnet", &[]);
    assert_errors("d2-town-opus", &[]);
}

#[test]
fn ring_courtyard_under_keep_overhang_is_a_yard() {
    assert_errors("d3-town-opus-xhigh", &["top_unreachable"]);
}

#[test]
fn harbor_passes() {
    assert_errors("e2-harbor-opus", &[]);
}

#[test]
fn harbor_over_deep_water_checks_without_panic() {
    assert_errors("g2-harbor-opus", &[]);
}

#[test]
fn town_with_market_and_castle_passes() {
    assert_errors("g1-town-opus", &[]);
}

#[test]
fn town_midway_reports_its_dark_room_once() {
    let w = load("g1-town-midway");
    let r = check(&w, &Opts::default());
    assert_eq!(errors(&r), vec!["room_dark"], "{}", r.text());
}
