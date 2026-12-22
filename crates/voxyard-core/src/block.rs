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
pub const BLOCK_COUNT: usize = 31;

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
    b("turf", 'g', [104, 166, 74], S | NATURAL, 12, 0, SOIL as Item),
    b("soil", 'd', [134, 96, 67], S | NATURAL, 10, 0, SOIL as Item),
    b("stone", 's', [128, 129, 134], S | PICK | NATURAL, 30, 0, RUBBLE as Item),
    b("rubble", 'c', [112, 110, 114], S | PICK, 32, 0, RUBBLE as Item),
    b("sand", 'a', [222, 207, 152], S | FALLS | NATURAL, 10, 0, SAND as Item),
    b("gravel", 'v', [138, 130, 126], S | FALLS | NATURAL, 12, 0, GRAVEL as Item),
    b("water", '~', [52, 112, 196], LIQUID | TRANSLUCENT | NATURAL, 0, 0, 0),
    b("trunk", 'L', [106, 80, 52], S | NATURAL, 40, 0, TRUNK as Item),
    b("foliage", '*', [62, 128, 56], SOLID | NATURAL, 4, 0, 0),
    b("planks", 'p', [184, 146, 92], S, 40, 0, PLANKS as Item),
    b("glass", 'G', [196, 228, 238], SOLID | TRANSLUCENT, 6, 0, 0),
    b("brick", 'b', [168, 76, 62], S | PICK, 40, 0, BRICK as Item),
    b("coal_ore", 'o', [70, 70, 76], S | PICK | NATURAL, 34, 0, ITEM_COAL),
    b("iron_ore", 'i', [196, 158, 128], S | STONE_PICK | NATURAL, 40, 0, IRON_ORE as Item),
    b("clay", 'y', [158, 164, 178], S | NATURAL, 12, 0, CLAY as Item),
    b("snow", 'n', [240, 244, 250], S | NATURAL, 4, 0, SNOW as Item),
    b("ice", 'I', [150, 196, 242], SOLID | TRANSLUCENT, 10, 0, 0),
    b("bedrock", 'B', [52, 52, 58], S | UNBREAKABLE | NATURAL, 255, 0, 0),
    b("thatch", 'h', [206, 172, 74], S, 8, 0, THATCH as Item),
    b("slate", 'k', [72, 80, 96], S | PICK, 36, 0, SLATE as Item),
    b("marble", 'm', [234, 232, 226], S | PICK, 36, 0, MARBLE as Item),
    b("cloth_white", 'W', [236, 236, 236], S, 16, 0, CLOTH_WHITE as Item),
    b("cloth_red", 'R', [184, 52, 46], S, 16, 0, CLOTH_RED as Item),
    b("cloth_blue", 'U', [52, 84, 174], S, 16, 0, CLOTH_BLUE as Item),
    b("door", 'D', [142, 100, 58], THIN, 20, 0, DOOR as Item),
    b("ladder", 'H', [156, 118, 70], CLIMB | THIN, 8, 0, LADDER as Item),
    b("torch", 't', [255, 204, 84], THIN, 1, 14, TORCH as Item),
    b("lamp", 'l', [255, 232, 156], S, 6, 15, LAMP as Item),
    b("workbench", 'x', [152, 112, 70], S, 40, 0, WORKBENCH as Item),
    b("stairs", '^', [170, 134, 84], S, 30, 0, STAIRS as Item),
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

fn norm(s: &str) -> String {
    s.trim().to_ascii_lowercase().replace([' ', '-'], "_")
}

pub fn by_name(s: &str) -> Option<Block> {
    let n = norm(s);
    let alias = match n.as_str() {
        "grass" => "turf",
        "dirt" => "soil",
        "cobble" | "cobblestone" => "rubble",
        "log" | "wood" => "trunk",
        "leaves" => "foliage",
        "plank" | "wood_planks" => "planks",
        "stair" | "steps" | "step" => "stairs",
        "light" | "lantern" => "lamp",
        "crafting_table" | "bench" => "workbench",
        "wool" | "cloth" => "cloth_white",
        o => o,
    };
    BLOCKS.iter().position(|bi| bi.name == alias).map(|i| i as Block)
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

pub fn item_by_name(s: &str) -> Option<Item> {
    let n = norm(s);
    let alias = match n.as_str() {
        "sticks" => "stick",
        "wooden_pickaxe" | "wood_pickaxe" | "wooden_pick" => "wood_pick",
        "stone_pickaxe" => "stone_pick",
        "wooden_axe" => "wood_axe",
        "wooden_shovel" => "wood_shovel",
        "torches" => "torch",
        "doors" => "door",
        "ladders" => "ladder",
        o => o,
    };
    if let Some((i, _)) = ITEMS.iter().find(|(_, nm)| *nm == alias) {
        return Some(*i);
    }
    by_name(alias)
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
}
