use voxyard_core::actions::run_script;
use voxyard_core::block::*;
use voxyard_core::blueprint;
use voxyard_core::craft;
use voxyard_core::{save, Mode, World};

const NEW: [Block; 7] = [ASHLAR, DARK_PLANKS, TILES, MOSSY_RUBBLE, TIMBER, HAY, PATH];

fn nobp(_: &str) -> Result<blueprint::Blueprint, String> {
    Err("none".into())
}

#[test]
fn old_world_files_load_and_resave_identically() {
    let src = include_str!("../../../web/demo.vxy");
    let w = save::load(src).unwrap();
    assert_eq!(save::save(&w), src);
}

#[test]
fn new_blocks_are_appended_full_cubes() {
    assert_eq!(STAIRS, 30);
    assert_eq!(ASHLAR, 31);
    assert_eq!(PATH as usize, BLOCK_COUNT - 1);
    assert!(BLOCK_COUNT < ITEM_STICK as usize);
    for b in NEW {
        assert!(solid(b) && opaque(b) && !has(b, THIN | NATURAL), "{}", name(b));
        assert_eq!(by_name(name(b)), Some(b));
        assert_eq!(by_char(info(b).ch), Some(b));
        assert_eq!(info(b).drop, b as Item);
    }
}

#[test]
fn new_blocks_place_save_and_load() {
    let mut w = World::new_flat(50, Mode::Creative);
    let script: Vec<String> = NEW.iter().enumerate().map(|(i, b)| format!("place {} {} 51 3", name(*b), i as i32 + 2)).collect();
    for (line, o) in run_script(&mut w, 0, &script.join("\n"), &mut nobp) {
        assert!(o.ok, "{} -> {}", line, o.msg);
    }
    let back = save::load(&save::save(&w)).unwrap();
    for (i, b) in NEW.iter().enumerate() {
        assert_eq!(back.get(i as i32 + 2, 51, 3), *b);
        assert!(back.is_placed(i as i32 + 2, 51, 3));
    }
}

#[test]
fn building_blocks_can_be_crafted() {
    for b in [ASHLAR, DARK_PLANKS, TILES, TIMBER, PATH] {
        let r = craft::find(b).unwrap_or_else(|| panic!("no recipe for {}", name(b)));
        assert!(r.n > 0 && !r.ins.is_empty());
    }
}
