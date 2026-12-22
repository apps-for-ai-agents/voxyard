use voxyard_core::actions::{format_results, parse, run_script, Action};
use voxyard_core::block::*;
use voxyard_core::blueprint;
use voxyard_core::observe;
use voxyard_core::save;
use voxyard_core::survey::{survey, SurveyOpts};
use voxyard_core::{Mode, World};

const G: i32 = 50;

fn nobp(_: &str) -> Result<blueprint::Blueprint, String> {
    Err("none".into())
}

fn act(w: &mut World, ai: usize, script: &str) -> String {
    format_results(&run_script(w, ai, script, &mut nobp))
}

fn all_ok(w: &mut World, ai: usize, script: &str) -> String {
    let r = run_script(w, ai, script, &mut nobp);
    let t = format_results(&r);
    assert!(r.iter().all(|(_, o)| o.ok), "{}", t);
    t
}

#[test]
fn loaded_agent_knows_it_stands_on_the_ground() {
    let w = World::new(19, Mode::Creative);
    let l = save::load(&save::save(&w)).unwrap();
    assert!(l.agents[0].on_ground);
    let t = observe::observe_text(&l, 0, 5);
    assert!(t.lines().nth(1).unwrap().ends_with("standing on turf"), "{}", t);
    let mut l = l;
    all_ok(&mut l, 0, "move north 2");
    let l2 = save::load(&save::save(&l)).unwrap();
    assert!(l2.agents[0].on_ground);
    assert_eq!(observe::observe_json(&l2, 0, 5).get("agent").unwrap().get("on_ground").and_then(|v| v.as_bool()), Some(true));
}

#[test]
fn sixteen_agents_join_act_save_and_replay() {
    let drive = || {
        let mut w = World::new(1, Mode::Creative);
        for i in 1..16 {
            let (ai, joined) = w.act_as(Some(&format!("a{}", i))).unwrap();
            assert_eq!(ai, i);
            assert!(joined.unwrap().contains(&format!("new agent a{} joined at", i)));
        }
        assert_eq!(w.act_as(Some("a7")).unwrap(), (7, None));
        assert_eq!(w.act_as(Some("a")).unwrap(), (0, None));
        let mut cells: Vec<[i32; 3]> = w.agents.iter().map(|a| a.block()).collect();
        cells.sort();
        cells.dedup();
        assert_eq!(cells.len(), 16, "agents share a cell");
        for i in 0..16 {
            let dir = ["north", "south", "east", "west"][i % 4];
            act(&mut w, i, &format!("move {} 2", dir));
        }
        let p = w.agents[5].block();
        all_ok(&mut w, 5, &format!("fill {} {} {} {} {} {} planks", p[0], p[1] + 3, p[2], p[0], p[1] + 3, p[2]));
        w
    };
    let a = drive();
    let b = drive();
    let text = save::save(&a);
    assert_eq!(text, save::save(&b));
    let l = save::load(&text).unwrap();
    assert_eq!(l.agents.len(), 16);
    assert_eq!(save::save(&l), text);
    assert_eq!(l.state_hash(), a.state_hash());
    assert_eq!(l.log.iter().filter(|s| s.action.starts_with("join ")).count(), 15);
    assert_eq!(l.log.last().unwrap().agent, 5);
    let t = observe::observe_text(&l, 9, 5);
    let line = t.lines().find(|l| l.starts_with("other agents: ")).expect("observe lists other agents");
    assert_eq!(line.matches(" (").count(), 15, "{}", line);
    assert!(!line.contains("a9 ("), "{}", line);
    let j = observe::observe_json(&l, 9, 5);
    assert_eq!(j.get("other_agents").and_then(|v| v.as_arr()).map(|v| v.len()), Some(15));
}

#[test]
fn bad_agent_names_are_refused() {
    let mut w = World::new_flat(G, Mode::Creative);
    assert!(w.act_as(Some("two words")).is_err());
    assert!(w.act_as(Some("")).is_err());
    assert!(w.no_agent("zed").contains("agents: a"));
    assert_eq!(w.agents.len(), 1);
}

#[test]
fn tp_lands_on_the_nearest_place_and_says_where() {
    let mut w = World::new_flat(G, Mode::Creative);
    assert!(all_ok(&mut w, 0, "tp 3 51 3").contains("teleported to (3,51,3)\n"));
    let t = all_ok(&mut w, 0, "tp 3 60 3");
    assert!(t.contains("teleported to (3,51,3), the nearest place to stand: (3,60,3) is in the air: turf is 10 below"), "{}", t);
    assert!(w.agents[0].on_ground);
    let t = all_ok(&mut w, 0, "tp 0 300 0");
    assert!(t.contains("teleported to (0,51,0)") && t.contains("(0,300,0) is above the world"), "{}", t);
    let t = all_ok(&mut w, 0, "tp 2 48 2");
    assert!(t.contains("teleported to (2,51,2)") && t.contains("(2,48,2) is inside soil"), "{}", t);
    let mut h = World::new(1, Mode::Creative);
    for probe in ["tp 0 110 -32", "tp 0 80 32", "tp -16 84 -34", "tp 0 300 0"] {
        let t = all_ok(&mut h, 0, probe);
        assert!(t.contains("the nearest place to stand"), "{}", t);
    }
    let t = all_ok(&mut h, 0, "tp -16 84 -34");
    assert!(t.contains("teleported to (-12,82,-30), the nearest place to stand: (-16,84,-34) is in the air: turf is 16 below"), "{}", t);
    let t = all_ok(&mut h, 0, "tp 0 110 -32");
    let b = h.agents[0].block();
    assert!(t.contains(&format!("teleported to ({},{},{})", b[0], b[1], b[2])), "{}", t);
    assert_eq!((b[0], b[2]), (0, -32), "{}", t);
    let mut s = World::new_flat(G, Mode::Survival);
    assert!(act(&mut s, 0, "tp 3 51 3").contains("FAIL tp 3 51 3: tp works only in creative mode"));
}

#[test]
fn goto_says_when_it_ends_somewhere_else() {
    let mut w = World::new_flat(G, Mode::Creative);
    all_ok(&mut w, 0, "place stone 5 51 0; place stone 7 51 0; place stone 8 52 0");
    let t = all_ok(&mut w, 0, "goto 5 51 0");
    assert!(t.contains("(5,51,0) is inside stone, so it went to (5,52,0), 1 higher"), "{}", t);
    all_ok(&mut w, 0, "goto 0 51 0");
    let t = all_ok(&mut w, 0, "goto 8 51 0");
    assert!(t.contains("(8,51,0) has no headroom: stone at (8,52,0) and (8,52,0) is inside stone, so it went to (8,53,0), 2 higher"), "{}", t);
    assert_eq!(w.agents[0].block(), [8, 53, 0]);
    let t = all_ok(&mut w, 0, "goto 0 51 3");
    assert!(!t.contains(';'), "{}", t);
}

#[test]
fn setblock_states_and_slashes_parse() {
    let p = |s: &str| parse(s, &mut nobp).unwrap();
    assert!(matches!(p("setblock 1 2 3 oak_planks"), Action::Place(PLANKS, [1, 2, 3])));
    assert!(matches!(p("/setblock 1 2 3 minecraft:stone_bricks replace"), Action::Place(_, [1, 2, 3])));
    assert!(matches!(p("place oak_stairs[facing=north,half=bottom] 1 2 3"), Action::Place(STAIRS, [1, 2, 3])));
    assert!(matches!(p("place planks [4, 5, 6]"), Action::Place(PLANKS, [4, 5, 6])));
    assert!(matches!(p("/tp 1 2 3"), Action::Tp([1, 2, 3])));
    assert!(matches!(p("fill 0 0 0 1 1 1 grass_block replace dirt"), Action::Fill { b: TURF, .. }));
    let e = parse("place plnks 1 2 3", &mut nobp).unwrap_err();
    assert_eq!(e, "unknown block 'plnks'; did you mean planks? (see `blocks`)");
    let mut w = World::new_flat(G, Mode::Creative);
    all_ok(&mut w, 0, "setblock 2 51 2 oak_planks; place cobblestone 3 51 2; fill 4 51 2 5 51 2 glass_pane");
    assert_eq!(w.get(2, 51, 2), PLANKS);
    assert_eq!(w.get(3, 51, 2), RUBBLE);
    assert_eq!(w.get(5, 51, 2), GLASS);
}

#[test]
fn survey_maps_far_and_finds_flat_sites() {
    let mut w = World::new(19, Mode::Creative);
    let sv = survey(&mut w, 0, &SurveyOpts { site: Some([9, 9]), ..SurveyOpts::default() }).unwrap();
    assert_eq!((sv.n, sv.cell, sv.size), (32, 4, 128));
    assert_eq!(sv.heights.len(), 32);
    assert!(sv.heights.iter().all(|r| r.len() == 32));
    assert!(sv.map.iter().all(|r| r.chars().count() == 32));
    assert_eq!(sv.map.iter().filter(|r| r.contains('@')).count(), 1);
    assert!(!sv.sites.is_empty());
    for st in &sv.sites {
        assert_eq!(st.hi[0] - st.lo[0], 8);
        assert_eq!(st.hi[2] - st.lo[2], 8);
        assert_eq!(st.at, [st.lo[0], st.high + 1, st.lo[2]]);
        for z in st.lo[2]..=st.hi[2] {
            for x in st.lo[0]..=st.hi[0] {
                let mut y = 127;
                while y > 0 && matches!(w.get(x, y, z), AIR | FOLIAGE | TRUNK) {
                    y -= 1;
                }
                assert!((st.low..=st.high).contains(&y), "column {} {} ground {} outside {}..{}", x, z, y, st.low, st.high);
                assert_ne!(w.get(x, y, z), WATER);
            }
        }
    }
    let best = &sv.sites[0];
    assert!(best.high - best.low <= 2, "{:?}", best);
    let t = sv.text();
    assert!(t.contains("flat sites for 9x9"), "{}", t);
    assert!(t.lines().count() < 60, "{}", t);
    assert!(t.len() < 7000, "{} bytes", t.len());
    let j = sv.json();
    assert_eq!(j.get("sites").and_then(|v| v.as_arr()).map(|v| v.len()), Some(sv.sites.len()));

    let mut f = World::new_flat(G, Mode::Creative);
    let sv = survey(&mut f, 0, &SurveyOpts { site: Some([9, 7]), size: 64, ..SurveyOpts::default() }).unwrap();
    let st = &sv.sites[0];
    assert_eq!((st.low, st.high, st.fill, st.trees), (G, G, 0, 0));
    assert_eq!(st.at[1], G + 1);
    assert!(st.dist <= 2);
    assert!(st.level().is_none());

    let mut big = World::new(1, Mode::Creative);
    let sv = survey(&mut big, 0, &SurveyOpts { size: 256, cell: 2, ..SurveyOpts::default() }).unwrap();
    assert_eq!(sv.n, 64);
    assert_eq!(sv.cell, 4);
    assert_eq!(sv.peaks.len(), 3);
}

#[test]
fn survey_marks_builds_and_other_agents() {
    let mut w = World::new_flat(G, Mode::Creative);
    all_ok(&mut w, 0, "fill 10 51 10 14 53 14 planks hollow");
    w.act_as(Some("b")).unwrap();
    all_ok(&mut w, 1, "tp -20 51 -20");
    let sv = survey(&mut w, 0, &SurveyOpts::default()).unwrap();
    assert!(sv.map.iter().any(|r| r.contains('#')));
    assert!(sv.map.iter().any(|r| r.contains('&')));
    assert_eq!(sv.others.len(), 1);
    let t = sv.text();
    assert!(t.contains("other agents: b (-20,51,-20)"), "{}", t);
    assert!(t.contains("built: "), "{}", t);
}
