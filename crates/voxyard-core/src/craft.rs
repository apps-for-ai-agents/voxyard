use crate::block::*;

pub struct Recipe {
    pub out: Item,
    pub n: u32,
    pub ins: &'static [(Item, u32)],
    pub bench: bool,
}

pub static RECIPES: &[Recipe] = &[
    Recipe { out: PLANKS, n: 4, ins: &[(TRUNK, 1)], bench: false },
    Recipe { out: ITEM_STICK, n: 4, ins: &[(PLANKS, 2)], bench: false },
    Recipe { out: WORKBENCH, n: 1, ins: &[(PLANKS, 4)], bench: false },
    Recipe { out: TORCH, n: 4, ins: &[(ITEM_COAL, 1), (ITEM_STICK, 1)], bench: false },
    Recipe { out: ITEM_WOOD_PICK, n: 1, ins: &[(PLANKS, 3), (ITEM_STICK, 2)], bench: true },
    Recipe { out: ITEM_STONE_PICK, n: 1, ins: &[(RUBBLE, 3), (ITEM_STICK, 2)], bench: true },
    Recipe { out: ITEM_WOOD_AXE, n: 1, ins: &[(PLANKS, 3), (ITEM_STICK, 2)], bench: true },
    Recipe { out: ITEM_STONE_AXE, n: 1, ins: &[(RUBBLE, 3), (ITEM_STICK, 2)], bench: true },
    Recipe { out: ITEM_WOOD_SHOVEL, n: 1, ins: &[(PLANKS, 1), (ITEM_STICK, 2)], bench: true },
    Recipe { out: ITEM_STONE_SHOVEL, n: 1, ins: &[(RUBBLE, 1), (ITEM_STICK, 2)], bench: true },
    Recipe { out: DOOR, n: 3, ins: &[(PLANKS, 6)], bench: true },
    Recipe { out: LADDER, n: 3, ins: &[(ITEM_STICK, 7)], bench: true },
    Recipe { out: STAIRS, n: 4, ins: &[(PLANKS, 6)], bench: true },
    Recipe { out: ASHLAR, n: 4, ins: &[(RUBBLE, 4)], bench: true },
    Recipe { out: DARK_PLANKS, n: 4, ins: &[(PLANKS, 4), (ITEM_COAL, 1)], bench: true },
    Recipe { out: TILES, n: 4, ins: &[(CLAY, 4)], bench: true },
    Recipe { out: TIMBER, n: 4, ins: &[(CLAY, 2), (ITEM_STICK, 4)], bench: true },
    Recipe { out: PATH, n: 2, ins: &[(SOIL, 1), (GRAVEL, 1)], bench: false },
];

pub fn find(it: Item) -> Option<&'static Recipe> {
    RECIPES.iter().find(|r| r.out == it)
}

pub fn describe(r: &Recipe) -> String {
    let ins: Vec<String> = r.ins.iter().map(|(i, n)| format!("{} {}", n, item_name(*i))).collect();
    format!("{} {} <- {}{}", r.n, item_name(r.out), ins.join(" + "), if r.bench { " (needs a workbench within 4 blocks)" } else { "" })
}

pub fn list() -> String {
    RECIPES.iter().map(describe).collect::<Vec<_>>().join("\n")
}

pub fn tool_tier(inv: &[u32], kind: &str) -> u8 {
    let (wood, stone) = match kind {
        "pick" => (ITEM_WOOD_PICK, ITEM_STONE_PICK),
        "axe" => (ITEM_WOOD_AXE, ITEM_STONE_AXE),
        _ => (ITEM_WOOD_SHOVEL, ITEM_STONE_SHOVEL),
    };
    if inv[stone as usize] > 0 {
        2
    } else if inv[wood as usize] > 0 {
        1
    } else {
        0
    }
}

pub fn tool_kind(b: Block) -> &'static str {
    match b {
        TRUNK | PLANKS | WORKBENCH | DOOR | LADDER | STAIRS | THATCH | DARK_PLANKS | TIMBER | HAY => "axe",
        TURF | SOIL | SAND | GRAVEL | CLAY | SNOW | PATH => "shovel",
        _ => "pick",
    }
}
