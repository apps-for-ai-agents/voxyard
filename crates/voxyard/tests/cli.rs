use std::path::{Path, PathBuf};
use std::process::Command;
use voxyard_core::json::Json;

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("voxyard-cli-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn vx(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_voxyard")).args(args).current_dir(dir).output().expect("run voxyard");
    let mut t = String::from_utf8_lossy(&out.stdout).to_string();
    t.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.code().unwrap_or(-1), t)
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let (code, t) = vx(dir, args);
    assert_eq!(code, 0, "voxyard {:?}:\n{}", args, t);
    t
}

fn agents_in(path: &Path) -> Vec<String> {
    let j = Json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    j.get("agents").and_then(|a| a.as_arr()).unwrap().iter().map(|a| a.str_of("name").unwrap().to_string()).collect()
}

fn sixteen(dir: &Path) -> Vec<u8> {
    ok(dir, &["new", "w.vxy", "--seed", "1"]);
    for i in 1..16 {
        let name = format!("a{}", i);
        let t = ok(dir, &["act", "w.vxy", "--agent", &name, "move east 1"]);
        assert!(t.starts_with(&format!("new agent {} joined at (", name)), "{}", t);
        assert!(t.contains("ok   move east 1"), "{}", t);
    }
    let t = ok(dir, &["act", "w.vxy", "--agent", "a3", "move north 2"]);
    assert!(!t.contains("joined"), "{}", t);
    ok(dir, &["act", "w.vxy", "--agent", "a12", "tp 20 90 20"]);
    let t = ok(dir, &["act", "w.vxy", "--agent", "a12", "--json", "fill 20 95 20 22 95 22 planks"]);
    let j = Json::parse(&t).unwrap();
    assert_eq!(j.str_of("agent"), Some("a12"));
    assert_eq!(agents_in(&dir.join("w.vxy")).len(), 16);
    std::fs::read(dir.join("w.vxy")).unwrap()
}

#[test]
fn new_refuses_to_overwrite_without_force() {
    let d = scratch("new");
    ok(&d, &["new", "w.vxy", "--flat", "50"]);
    ok(&d, &["act", "w.vxy", "place planks 2 51 2"]);
    let (code, t) = vx(&d, &["new", "w.vxy"]);
    assert_eq!(code, 2, "{}", t);
    assert!(t.contains("w.vxy already exists; pass --force to replace it"), "{}", t);
    assert!(ok(&d, &["steps", "w.vxy"]).contains("place planks 2 51 2"));
    ok(&d, &["new", "w.vxy", "--force"]);
    assert_eq!(ok(&d, &["steps", "w.vxy"]), "");
}

#[test]
fn fresh_and_moved_agents_stand_on_the_ground() {
    let d = scratch("ground");
    ok(&d, &["new", "w.vxy", "--seed", "19"]);
    let t = ok(&d, &["observe", "w.vxy"]);
    assert!(t.lines().nth(1).unwrap().ends_with("standing on turf"), "{}", t);
    ok(&d, &["act", "w.vxy", "move north 2"]);
    let j = Json::parse(&ok(&d, &["observe", "w.vxy", "--json"])).unwrap();
    assert_eq!(j.get("agent").and_then(|a| a.get("on_ground")).and_then(|v| v.as_bool()), Some(true));
}

#[test]
fn sixteen_agents_from_the_cli() {
    let a = scratch("sixteen-a");
    let b = scratch("sixteen-b");
    let first = sixteen(&a);
    assert_eq!(first, sixteen(&b), "the same CLI session gave different worlds");

    let t = ok(&a, &["observe", "w.vxy", "--agent", "a9"]);
    assert!(t.starts_with("tick "), "{}", t);
    assert!(t.lines().next().unwrap().ends_with("agent a9"), "{}", t);
    let others = t.lines().find(|l| l.starts_with("other agents: ")).expect("other agents line");
    assert_eq!(others.matches(" (").count(), 15, "{}", others);

    let list = ok(&a, &["agents", "w.vxy"]);
    assert_eq!(list.lines().count(), 16, "{}", list);
    assert!(list.lines().any(|l| l.starts_with("a12 ") && l.contains("fill 20 95 20 22 95 22 planks")), "{}", list);

    let steps = ok(&a, &["steps", "w.vxy"]);
    assert_eq!(steps.lines().filter(|l| l.contains("join a")).count(), 15, "{}", steps);

    let (code, t) = vx(&a, &["observe", "w.vxy", "--agent", "zed"]);
    assert_eq!(code, 2);
    assert!(t.contains("no agent 'zed'"), "{}", t);
    assert_eq!(agents_in(&a.join("w.vxy")).len(), 16);

    ok(&a, &["act", "w.vxy", "--agent", "a5", "wait 1"]);
    let again = std::fs::read_to_string(a.join("w.vxy")).unwrap();
    assert!(again.contains("\"action\":\"wait 1\""));
}

#[test]
fn survey_and_minecraft_names_from_the_cli() {
    let d = scratch("survey");
    ok(&d, &["new", "w.vxy", "--seed", "19"]);
    let t = ok(&d, &["survey", "w.vxy", "--site", "9x9"]);
    assert!(t.starts_with("survey of 128x128 blocks around you"), "{}", t);
    assert!(t.contains("flat sites for 9x9 (x by z)"), "{}", t);
    assert!(t.contains("\n  A. at "), "{}", t);
    let j = Json::parse(&ok(&d, &["survey", "w.vxy", "--json", "--size", "64", "--center", "10", "-20"])).unwrap();
    assert_eq!(j.get("heights").and_then(|h| h.as_arr()).map(|h| h.len()), Some(16));
    assert_eq!(j.i64_of("x0"), Some(-22));
    let t = ok(&d, &["observe", "w.vxy", "--radius", "40"]);
    assert!(t.contains("radius is capped at 16; `voxyard survey`"), "{}", t);

    let t = ok(&d, &["act", "w.vxy", "setblock 1 53 1 oak_planks", "place cobblestone 2 53 1", "place stone_brick_stairs 3 53 1"]);
    assert!(t.contains("placed planks at (1,53,1)") && t.contains("placed rubble at (2,53,1)") && t.contains("placed stairs at (3,53,1)"), "{}", t);
    let (code, t) = vx(&d, &["act", "w.vxy", "place plnks 4 53 1"]);
    assert_eq!(code, 1);
    assert!(t.contains("unknown block 'plnks'; did you mean planks?"), "{}", t);
}
