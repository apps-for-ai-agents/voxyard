pub type Block = u8;

pub const AIR: Block = 0;
pub const TURF: Block = 1;
pub const SOIL: Block = 2;
pub const STONE: Block = 3;
pub const RUBBLE: Block = 4;
pub const SAND: Block = 5;
pub const GRAVEL: Block = 6;
pub const WATER: Block = 7;
pub const TRUNK: Block = 8;
pub const FOLIAGE: Block = 9;
pub const PLANKS: Block = 10;
pub const GLASS: Block = 11;
pub const BRICK: Block = 12;
pub const COAL_ORE: Block = 13;
pub const IRON_ORE: Block = 14;
pub const CLAY: Block = 15;
pub const SNOW: Block = 16;
pub const ICE: Block = 17;
pub const BEDROCK: Block = 18;
pub const THATCH: Block = 19;
pub const SLATE: Block = 20;
pub const MARBLE: Block = 21;
pub const CLOTH_WHITE: Block = 22;
pub const CLOTH_RED: Block = 23;
pub const CLOTH_BLUE: Block = 24;
pub const DOOR: Block = 25;
pub const LADDER: Block = 26;
pub const TORCH: Block = 27;
pub const LAMP: Block = 28;
pub const WORKBENCH: Block = 29;
pub const STAIRS: Block = 30;
pub const ASHLAR: Block = 31;
pub const DARK_PLANKS: Block = 32;
pub const TILES: Block = 33;
pub const MOSSY_RUBBLE: Block = 34;
pub const TIMBER: Block = 35;
pub const HAY: Block = 36;
pub const PATH: Block = 37;
pub const BLOCK_COUNT: usize = 38;

pub const SOLID: u16 = 1;
pub const OPAQUE: u16 = 2;
pub const LIQUID: u16 = 4;
pub const CLIMB: u16 = 8;
pub const FALLS: u16 = 16;
pub const PICK: u16 = 32;
pub const STONE_PICK: u16 = 64;
pub const TRANSLUCENT: u16 = 128;
pub const THIN: u16 = 256;
pub const NATURAL: u16 = 512;
pub const UNBREAKABLE: u16 = 1024;

pub struct BlockInfo {
    pub name: &'static str,
    pub ch: char,
    pub color: [u8; 3],
    pub flags: u16,
    pub hardness: u8,
    pub light: u8,
    pub drop: Item,
}

const fn b(name: &'static str, ch: char, color: [u8; 3], flags: u16, hardness: u8, light: u8, drop: Item) -> BlockInfo {
    BlockInfo { name, ch, color, flags, hardness, light, drop }
}

const S: u16 = SOLID | OPAQUE;

pub static BLOCKS: [BlockInfo; BLOCK_COUNT] = [
    b("air", '.', [0, 0, 0], 0, 0, 0, 0),
    b("turf", 'g', [110, 162, 70], S | NATURAL, 12, 0, SOIL as Item),
    b("soil", 'd', [138, 98, 66], S | NATURAL, 10, 0, SOIL as Item),
    b("stone", 's', [132, 132, 134], S | PICK | NATURAL, 30, 0, RUBBLE as Item),
    b("rubble", 'c', [124, 122, 120], S | PICK, 32, 0, RUBBLE as Item),
    b("sand", 'a', [220, 204, 150], S | FALLS | NATURAL, 10, 0, SAND as Item),
    b("gravel", 'v', [138, 130, 126], S | FALLS | NATURAL, 12, 0, GRAVEL as Item),
    b("water", '~', [48, 108, 182], LIQUID | TRANSLUCENT | NATURAL, 0, 0, 0),
    b("trunk", 'L', [104, 78, 52], S | NATURAL, 40, 0, TRUNK as Item),
    b("foliage", '*', [74, 132, 56], SOLID | NATURAL, 4, 0, 0),
    b("planks", 'p', [184, 144, 90], S, 40, 0, PLANKS as Item),
    b("glass", 'G', [196, 228, 238], SOLID | TRANSLUCENT, 6, 0, 0),
    b("brick", 'b', [166, 80, 62], S | PICK, 40, 0, BRICK as Item),
    b("coal_ore", 'o', [70, 70, 76], S | PICK | NATURAL, 34, 0, ITEM_COAL),
    b("iron_ore", 'i', [196, 158, 128], S | STONE_PICK | NATURAL, 40, 0, IRON_ORE as Item),
    b("clay", 'y', [158, 164, 178], S | NATURAL, 12, 0, CLAY as Item),
    b("snow", 'n', [240, 244, 250], S | NATURAL, 4, 0, SNOW as Item),
    b("ice", 'I', [150, 196, 242], SOLID | TRANSLUCENT, 10, 0, 0),
    b("bedrock", 'B', [52, 52, 58], S | UNBREAKABLE | NATURAL, 255, 0, 0),
    b("thatch", 'h', [198, 164, 82], S, 8, 0, THATCH as Item),
    b("slate", 'k', [72, 80, 96], S | PICK, 36, 0, SLATE as Item),
    b("marble", 'm', [234, 232, 226], S | PICK, 36, 0, MARBLE as Item),
    b("cloth_white", 'W', [234, 232, 226], S, 16, 0, CLOTH_WHITE as Item),
    b("cloth_red", 'R', [184, 52, 46], S, 16, 0, CLOTH_RED as Item),
    b("cloth_blue", 'U', [52, 84, 174], S, 16, 0, CLOTH_BLUE as Item),
    b("door", 'D', [142, 100, 58], THIN, 20, 0, DOOR as Item),
    b("ladder", 'H', [156, 118, 70], CLIMB | THIN, 8, 0, LADDER as Item),
    b("torch", 't', [255, 204, 84], THIN, 1, 14, TORCH as Item),
    b("lamp", 'l', [255, 232, 156], S, 6, 15, LAMP as Item),
    b("workbench", 'x', [152, 112, 70], S, 40, 0, WORKBENCH as Item),
    b("stairs", '^', [170, 134, 84], S, 30, 0, STAIRS as Item),
    b("ashlar", 'A', [150, 146, 138], S | PICK, 36, 0, ASHLAR as Item),
    b("dark_planks", 'P', [100, 70, 46], S, 40, 0, DARK_PLANKS as Item),
    b("tiles", 'T', [174, 92, 60], S | PICK, 30, 0, TILES as Item),
    b("mossy_rubble", 'M', [112, 116, 98], S | PICK, 32, 0, MOSSY_RUBBLE as Item),
    b("timber", 'F', [224, 212, 184], S, 30, 0, TIMBER as Item),
    b("hay", 'Y', [214, 178, 72], S, 6, 0, HAY as Item),
    b("path", 'r', [166, 134, 92], S, 10, 0, PATH as Item),
];

pub type Item = u8;
pub const ITEM_STICK: Item = 64;
pub const ITEM_COAL: Item = 65;
pub const ITEM_WOOD_PICK: Item = 66;
pub const ITEM_STONE_PICK: Item = 67;
pub const ITEM_WOOD_AXE: Item = 68;
pub const ITEM_STONE_AXE: Item = 69;
pub const ITEM_WOOD_SHOVEL: Item = 70;
pub const ITEM_STONE_SHOVEL: Item = 71;

pub static ITEMS: [(Item, &str); 8] = [
    (ITEM_STICK, "stick"),
    (ITEM_COAL, "coal"),
    (ITEM_WOOD_PICK, "wood_pick"),
    (ITEM_STONE_PICK, "stone_pick"),
    (ITEM_WOOD_AXE, "wood_axe"),
    (ITEM_STONE_AXE, "stone_axe"),
    (ITEM_WOOD_SHOVEL, "wood_shovel"),
    (ITEM_STONE_SHOVEL, "stone_shovel"),
];

#[inline]
pub fn info(b: Block) -> &'static BlockInfo {
    &BLOCKS[(b as usize).min(BLOCK_COUNT - 1)]
}
#[inline]
pub fn has(b: Block, f: u16) -> bool {
    (b as usize) < BLOCK_COUNT && BLOCKS[b as usize].flags & f != 0
}
#[inline]
pub fn solid(b: Block) -> bool {
    has(b, SOLID)
}
#[inline]
pub fn opaque(b: Block) -> bool {
    has(b, OPAQUE)
}
#[inline]
pub fn passable(b: Block) -> bool {
    !has(b, SOLID)
}
#[inline]
pub fn emits(b: Block) -> u8 {
    info(b).light
}
pub fn light_passes(b: Block) -> bool {
    !has(b, OPAQUE) && b != FOLIAGE
}

pub fn name(b: Block) -> &'static str {
    info(b).name
}

pub static ALIASES: &[(&str, &str)] = &[
    ("grass", "turf"),
    ("grass_block", "turf"),
    ("moss_block", "turf"),
    ("dirt", "soil"),
    ("coarse_dirt", "soil"),
    ("rooted_dirt", "soil"),
    ("dirt_path", "soil"),
    ("grass_path", "soil"),
    ("podzol", "soil"),
    ("mud", "soil"),
    ("farmland", "soil"),
    ("rock", "stone"),
    ("smooth_stone", "stone"),
    ("andesite", "stone"),
    ("granite", "stone"),
    ("tuff", "stone"),
    ("cobble", "rubble"),
    ("cobblestone", "rubble"),
    ("cobblestone_wall", "rubble"),
    ("mossy_cobblestone", "mossy_rubble"),
    ("mossy_cobble", "mossy_rubble"),
    ("mossy_stone", "mossy_rubble"),
    ("mossy_cobblestone", "rubble"),
    ("mossy_cobble", "rubble"),
    ("*stone_bricks", "ashlar"),
    ("stone_brick", "ashlar"),
    ("stonebrick", "ashlar"),
    ("cut_stone", "ashlar"),
    ("polished_andesite", "ashlar"),
    ("*stone_bricks", "stone"),
    ("stone_brick", "stone"),
    ("stonebrick", "stone"),
    ("red_sand", "sand"),
    ("log", "trunk"),
    ("logs", "trunk"),
    ("wood", "trunk"),
    ("tree", "trunk"),
    ("leaves", "foliage"),
    ("leaf", "foliage"),
    ("dark_oak_planks", "dark_planks"),
    ("spruce_planks", "dark_planks"),
    ("dark_oak", "dark_planks"),
    ("spruce", "dark_planks"),
    ("dark_wood", "dark_planks"),
    ("dark_plank", "dark_planks"),
    ("dark_oak", "planks"),
    ("spruce", "planks"),
    ("plank", "planks"),
    ("wood_planks", "planks"),
    ("wooden_planks", "planks"),
    ("oak", "planks"),
    ("birch", "planks"),
    ("jungle", "planks"),
    ("acacia", "planks"),
    ("cherry", "planks"),
    ("glass_pane", "glass"),
    ("glass_panes", "glass"),
    ("pane", "glass"),
    ("window", "glass"),
    ("bricks", "brick"),
    ("brick_block", "brick"),
    ("red_bricks", "brick"),
    ("deepslate_bricks", "slate"),
    ("quartz_bricks", "marble"),
    ("clay_block", "clay"),
    ("snow_block", "snow"),
    ("powder_snow", "snow"),
    ("packed_ice", "ice"),
    ("blue_ice", "ice"),
    ("hay", "thatch"),
    ("hay_block", "thatch"),
    ("hay_bale", "thatch"),
    ("straw", "thatch"),
    ("roof_tiles", "tiles"),
    ("roof_tile", "tiles"),
    ("roof", "tiles"),
    ("shingles", "tiles"),
    ("tile", "tiles"),
    ("terracotta", "tiles"),
    ("*_terracotta", "tiles"),
    ("terracotta", "brick"),
    ("deepslate", "slate"),
    ("cobbled_deepslate", "slate"),
    ("polished_deepslate", "slate"),
    ("deepslate_tiles", "slate"),
    ("blackstone", "slate"),
    ("polished_blackstone", "slate"),
    ("quartz", "marble"),
    ("quartz_block", "marble"),
    ("smooth_quartz", "marble"),
    ("quartz_pillar", "marble"),
    ("chiseled_quartz_block", "marble"),
    ("calcite", "marble"),
    ("diorite", "marble"),
    ("polished_diorite", "marble"),
    ("wool", "cloth_white"),
    ("cloth", "cloth_white"),
    ("white_wool", "cloth_white"),
    ("red_wool", "cloth_red"),
    ("blue_wool", "cloth_blue"),
    ("light_blue_wool", "cloth_blue"),
    ("wooden_door", "door"),
    ("doors", "door"),
    ("ladders", "ladder"),
    ("torches", "torch"),
    ("wall_torch", "torch"),
    ("light", "lamp"),
    ("lantern", "lamp"),
    ("lamps", "lamp"),
    ("glowstone", "lamp"),
    ("sea_lantern", "lamp"),
    ("redstone_lamp", "lamp"),
    ("shroomlight", "lamp"),
    ("crafting_table", "workbench"),
    ("bench", "workbench"),
    ("table", "workbench"),
    ("stair", "stairs"),
    ("steps", "stairs"),
    ("step", "stairs"),
    ("*_coal_ore", "coal_ore"),
    ("*_iron_ore", "iron_ore"),
    ("*_log", "trunk"),
    ("*_wood", "trunk"),
    ("*_stem", "trunk"),
    ("*_leaves", "foliage"),
    ("*_planks", "planks"),
    ("*_bricks", "brick"),
    ("*_glass", "glass"),
    ("*_glass_pane", "glass"),
    ("*_door", "door"),
    ("*_torch", "torch"),
    ("*_lantern", "lamp"),
    ("*_froglight", "lamp"),
    ("*_stairs", "stairs"),
];

fn norm(s: &str) -> String {
    let mut t = s.trim().to_ascii_lowercase().replace([' ', '-'], "_");
    if let Some(r) = t.strip_prefix("minecraft:") {
        t = r.to_string();
    }
    if let Some(i) = t.find(['[', '{']) {
        t.truncate(i);
    }
    t
}

fn exact(n: &str) -> Option<Block> {
    BLOCKS.iter().position(|bi| bi.name == n).map(|i| i as Block)
}

pub fn block_named(n: &str) -> Option<Block> {
    exact(n)
}

pub fn item_named(n: &str) -> Option<Item> {
    ITEMS.iter().find(|(_, nm)| *nm == n).map(|(i, _)| *i).or_else(|| exact(n))
}

fn alias_matches(pat: &str, n: &str) -> bool {
    match pat.strip_prefix('*') {
        Some(suffix) => n.ends_with(suffix),
        None => pat == n,
    }
}

fn alias_of(n: &str) -> Option<Block> {
    ALIASES.iter().filter(|(pat, _)| alias_matches(pat, n)).find_map(|(_, target)| exact(target))
}

pub fn by_name(s: &str) -> Option<Block> {
    let n = norm(s);
    exact(&n).or_else(|| alias_of(&n))
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=b.len() {
        d[0][j] = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = (a[i - 1] != b[j - 1]) as usize;
            let mut v = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
        }
    }
    d[a.len()][b.len()]
}

fn closest(n: &str, cands: &[(&str, &'static str)]) -> Vec<&'static str> {
    let limit = (n.chars().count() / 3).clamp(1, 3);
    let dists: Vec<usize> = cands.iter().map(|(key, _)| edit_distance(n, key)).collect();
    let toks: Vec<&str> = n.split('_').filter(|t| t.len() >= 3 && *t != "block").collect();
    let mut out: Vec<&'static str> = Vec::new();
    let mut add = |c: &'static str| {
        if !out.contains(&c) && out.len() < 3 {
            out.push(c);
        }
    };
    for d in 0..=limit {
        for (i, (_, canon)) in cands.iter().enumerate() {
            if dists[i] == d {
                add(canon);
            }
        }
    }
    for (key, canon) in cands.iter() {
        if key.split('_').any(|k| toks.contains(&k)) {
            add(canon);
        }
    }
    out
}

fn did_you_mean(v: &[&str]) -> String {
    match v {
        [] => String::new(),
        [a] => format!("; did you mean {}?", a),
        [rest @ .., last] => format!("; did you mean {} or {}?", rest.join(", "), last),
    }
}

pub fn suggest_blocks(s: &str) -> Vec<&'static str> {
    let mut cands: Vec<(&str, &'static str)> = BLOCKS.iter().skip(1).map(|bi| (bi.name, bi.name)).collect();
    for &(pat, target) in ALIASES.iter() {
        if !pat.starts_with('*') {
            if let Some(b) = exact(target) {
                cands.push((pat, name(b)));
            }
        }
    }
    closest(&norm(s), &cands)
}

pub fn block_or_err(s: &str) -> Result<Block, String> {
    by_name(s).ok_or_else(|| format!("unknown block '{}'{} (see `blocks`)", s, did_you_mean(&suggest_blocks(s))))
}

pub fn by_char(c: char) -> Option<Block> {
    BLOCKS.iter().position(|bi| bi.ch == c).map(|i| i as Block)
}

pub fn item_name(it: Item) -> &'static str {
    if (it as usize) < BLOCK_COUNT {
        return BLOCKS[it as usize].name;
    }
    ITEMS.iter().find(|(i, _)| *i == it).map(|(_, n)| *n).unwrap_or("unknown")
}

static ITEM_ALIASES: &[(&str, &str)] = &[
    ("sticks", "stick"),
    ("wooden_pickaxe", "wood_pick"),
    ("wood_pickaxe", "wood_pick"),
    ("wooden_pick", "wood_pick"),
    ("stone_pickaxe", "stone_pick"),
    ("wooden_axe", "wood_axe"),
    ("wooden_shovel", "wood_shovel"),
    ("coal_lump", "coal"),
    ("charcoal", "coal"),
];

pub fn item_by_name(s: &str) -> Option<Item> {
    let n = norm(s);
    let n = ITEM_ALIASES.iter().find(|(k, _)| *k == n).map(|(_, v)| v.to_string()).unwrap_or(n);
    if let Some((i, _)) = ITEMS.iter().find(|(_, nm)| *nm == n) {
        return Some(*i);
    }
    by_name(&n)
}

pub fn item_or_err(s: &str, hint: &str) -> Result<Item, String> {
    item_by_name(s).ok_or_else(|| {
        let mut cands: Vec<(&str, &'static str)> = ITEMS.iter().map(|(_, n)| (*n, *n)).collect();
        for &(k, v) in ITEM_ALIASES.iter() {
            if let Some(&(_, n)) = ITEMS.iter().find(|(_, nm)| *nm == v) {
                cands.push((k, n));
            }
        }
        for bi in BLOCKS.iter().skip(1) {
            cands.push((bi.name, bi.name));
        }
        format!("unknown item '{}'{}{}", s, did_you_mean(&closest(&norm(s), &cands)), hint)
    })
}

pub fn is_block_item(it: Item) -> bool {
    (it as usize) < BLOCK_COUNT && it != AIR
}

pub fn legend() -> String {
    let mut s = String::new();
    for bi in BLOCKS.iter() {
        if !s.is_empty() {
            s.push(' ');
        }
        s.push(bi.ch);
        s.push('=');
        s.push_str(bi.name);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unique_chars_and_names() {
        for (i, a) in BLOCKS.iter().enumerate() {
            for b in BLOCKS.iter().skip(i + 1) {
                assert_ne!(a.ch, b.ch, "{} {}", a.name, b.name);
                assert_ne!(a.name, b.name);
            }
        }
        assert_eq!(by_name("Cobblestone"), Some(RUBBLE));
        assert_eq!(item_by_name("stick"), Some(ITEM_STICK));
        assert_eq!(by_char('^'), Some(STAIRS));
    }

    #[test]
    fn minecraft_ids_resolve() {
        let want: &[(&str, Block)] = &[
            ("oak_planks", PLANKS),
            ("birch_planks", PLANKS),
            ("minecraft:oak_planks", PLANKS),
            ("oak_log", TRUNK),
            ("stripped_spruce_log", TRUNK),
            ("log", TRUNK),
            ("grass_block", TURF),
            ("dirt", SOIL),
            ("cobblestone", RUBBLE),
            ("oak_stairs", STAIRS),
            ("stone_stairs", STAIRS),
            ("stone_brick_stairs", STAIRS),
            ("oak_stairs[facing=north,half=bottom]", STAIRS),
            ("oak_door", DOOR),
            ("glass_pane", GLASS),
            ("white_stained_glass", GLASS),
            ("glowstone", LAMP),
            ("bricks", BRICK),
            ("crafting_table", WORKBENCH),
            ("hay_block", THATCH),
            ("quartz_block", MARBLE),
            ("deepslate", SLATE),
            ("red_wool", CLOTH_RED),
            ("oak_leaves", FOLIAGE),
            ("Oak Planks", PLANKS),
        ];
        for (id, b) in want {
            assert_eq!(by_name(id), Some(*b), "{}", id);
        }
    }

    #[test]
    fn alias_rows_skip_missing_targets() {
        for (pat, target) in ALIASES.iter() {
            assert!(pat.starts_with('*') || !pat.contains('*'), "{}", pat);
            if exact(target).is_none() {
                assert!(["ashlar", "dark_planks", "tiles", "mossy_rubble"].contains(target), "alias {} -> {} names no block", pat, target);
            }
        }
        let expect = |id: &str, first: &str, fallback: Block| match exact(first) {
            Some(b) => assert_eq!(by_name(id), Some(b), "{}", id),
            None => assert_eq!(by_name(id), Some(fallback), "{}", id),
        };
        expect("stone_bricks", "ashlar", STONE);
        expect("cracked_stone_bricks", "ashlar", STONE);
        expect("spruce_planks", "dark_planks", PLANKS);
        expect("dark_oak_planks", "dark_planks", PLANKS);
        expect("mossy_cobblestone", "mossy_rubble", RUBBLE);
        if exact("tiles").is_none() {
            assert_eq!(by_name("roof_tiles"), None);
            assert_eq!(by_name("terracotta"), Some(BRICK));
        }
    }

    #[test]
    fn unknown_names_suggest_the_closest() {
        let e = block_or_err("plnks").unwrap_err();
        assert_eq!(e, "unknown block 'plnks'; did you mean planks? (see `blocks`)");
        assert!(block_or_err("brcik").unwrap_err().contains("did you mean brick?"));
        assert!(block_or_err("stone_slab").unwrap_err().contains("did you mean stone"));
        assert!(block_or_err("oak_slab").unwrap_err().contains("planks"));
        let e = block_or_err("diamond_block").unwrap_err();
        assert_eq!(e, "unknown block 'diamond_block' (see `blocks`)");
        assert!(item_or_err("diamond_pickaxe", "").unwrap_err().contains("stone_pick"), "{}", item_or_err("diamond_pickaxe", "").unwrap_err());
        assert_eq!(item_by_name("wooden_pickaxe"), Some(ITEM_WOOD_PICK));
        assert_eq!(item_by_name("torches"), Some(TORCH));
    }
}
