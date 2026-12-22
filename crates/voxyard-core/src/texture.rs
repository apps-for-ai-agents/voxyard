use crate::block::*;

pub const TILE: usize = 16;
pub const PAD: usize = 2;
pub const CELL: usize = TILE + 2 * PAD;
pub const COLS: usize = 8;
pub const ROWS: usize = 6;
pub const ATLAS_W: usize = CELL * COLS;
pub const ATLAS_H: usize = CELL * ROWS;

pub const T_TURF_TOP: u16 = 0;
pub const T_TURF_SIDE: u16 = 1;
pub const T_SOIL: u16 = 2;
pub const T_STONE: u16 = 3;
pub const T_RUBBLE: u16 = 4;
pub const T_SAND: u16 = 5;
pub const T_GRAVEL: u16 = 6;
pub const T_WATER: u16 = 7;
pub const T_TRUNK_SIDE: u16 = 8;
pub const T_TRUNK_TOP: u16 = 9;
pub const T_FOLIAGE: u16 = 10;
pub const T_PLANKS: u16 = 11;
pub const T_GLASS: u16 = 12;
pub const T_BRICK: u16 = 13;
pub const T_COAL: u16 = 14;
pub const T_IRON: u16 = 15;
pub const T_CLAY: u16 = 16;
pub const T_SNOW: u16 = 17;
pub const T_ICE: u16 = 18;
pub const T_BEDROCK: u16 = 19;
pub const T_THATCH_SIDE: u16 = 20;
pub const T_THATCH_TOP: u16 = 21;
pub const T_SLATE: u16 = 22;
pub const T_MARBLE: u16 = 23;
pub const T_CLOTH_W: u16 = 24;
pub const T_CLOTH_R: u16 = 25;
pub const T_CLOTH_B: u16 = 26;
pub const T_DOOR_LO: u16 = 27;
pub const T_DOOR_HI: u16 = 28;
pub const T_LADDER: u16 = 29;
pub const T_TORCH: u16 = 30;
pub const T_FLAME: u16 = 31;
pub const T_LAMP: u16 = 32;
pub const T_BENCH_TOP: u16 = 33;
pub const T_BENCH_SIDE: u16 = 34;
pub const T_STAIRS_SIDE: u16 = 35;
pub const T_STAIRS_TOP: u16 = 36;
pub const T_WHITE: u16 = 37;
pub const T_AGENT_HEAD: u16 = 38;
pub const T_AGENT_BODY: u16 = 39;
pub const T_AGENT_TOP: u16 = 40;
pub const TILE_COUNT: u16 = 41;

pub fn tile_for(b: Block, face: usize) -> u16 {
    let top = face == 2;
    let bottom = face == 3;
    match b {
        TURF => {
            if top {
                T_TURF_TOP
            } else if bottom {
                T_SOIL
            } else {
                T_TURF_SIDE
            }
        }
        SOIL => T_SOIL,
        STONE => T_STONE,
        RUBBLE => T_RUBBLE,
        SAND => T_SAND,
        GRAVEL => T_GRAVEL,
        WATER => T_WATER,
        TRUNK => {
            if top || bottom {
                T_TRUNK_TOP
            } else {
                T_TRUNK_SIDE
            }
        }
        FOLIAGE => T_FOLIAGE,
        PLANKS => T_PLANKS,
        GLASS => T_GLASS,
        BRICK => T_BRICK,
        COAL_ORE => T_COAL,
        IRON_ORE => T_IRON,
        CLAY => T_CLAY,
        SNOW => T_SNOW,
        ICE => T_ICE,
        BEDROCK => T_BEDROCK,
        THATCH => {
            if top || bottom {
                T_THATCH_TOP
            } else {
                T_THATCH_SIDE
            }
        }
        SLATE => T_SLATE,
        MARBLE => T_MARBLE,
        CLOTH_WHITE => T_CLOTH_W,
        CLOTH_RED => T_CLOTH_R,
        CLOTH_BLUE => T_CLOTH_B,
        DOOR => T_DOOR_LO,
        LADDER => T_LADDER,
        TORCH => T_TORCH,
        LAMP => T_LAMP,
        WORKBENCH => {
            if top {
                T_BENCH_TOP
            } else if bottom {
                T_PLANKS
            } else {
                T_BENCH_SIDE
            }
        }
        STAIRS => {
            if top {
                T_STAIRS_TOP
            } else if bottom {
                T_PLANKS
            } else {
                T_STAIRS_SIDE
            }
        }
        _ => T_WHITE,
    }
}

pub fn tile_origin(t: u16) -> (usize, usize) {
    ((t as usize % COLS) * CELL + PAD, (t as usize / COLS) * CELL + PAD)
}

pub fn tile_uv(t: u16, u: f32, v: f32) -> [f32; 2] {
    let (x0, y0) = tile_origin(t);
    let e = 0.01;
    let span = TILE as f32 - 2.0 * e;
    [(x0 as f32 + e + u.clamp(0.0, 1.0) * span) / ATLAS_W as f32, (y0 as f32 + e + v.clamp(0.0, 1.0) * span) / ATLAS_H as f32]
}

pub fn atlas() -> Vec<u8> {
    let mut out = vec![0u8; ATLAS_W * ATLAS_H * 4];
    for t in 0..TILE_COUNT {
        let (x0, y0) = tile_origin(t);
        let (cx, cy) = (x0 - PAD, y0 - PAD);
        for y in 0..CELL {
            for x in 0..CELL {
                let tx = (x as i32 - PAD as i32).clamp(0, TILE as i32 - 1);
                let ty = (y as i32 - PAD as i32).clamp(0, TILE as i32 - 1);
                let p = texel(t, tx, ty);
                let i = ((cy + y) * ATLAS_W + cx + x) * 4;
                out[i..i + 4].copy_from_slice(&p);
            }
        }
    }
    out
}

#[inline]
fn hsh(x: i32, y: i32, s: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ s.wrapping_mul(0xcb1a_b31f) ^ 0x9e37_79b9;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    h
}

#[inline]
fn rnd(x: i32, y: i32, s: u32) -> f32 {
    (hsh(x, y, s) & 0xffff) as f32 / 32767.5 - 1.0
}

fn vn(x: i32, y: i32, cell: i32, s: u32) -> f32 {
    let n = 16 / cell;
    let fx = (x as f32 + 0.5) / cell as f32 - 0.5;
    let fy = (y as f32 + 0.5) / cell as f32 - 0.5;
    let gx = fx.floor();
    let gy = fy.floor();
    let tx = fx - gx;
    let ty = fy - gy;
    let sx = tx * tx * (3.0 - 2.0 * tx);
    let sy = ty * ty * (3.0 - 2.0 * ty);
    let w = |i: i32| i.rem_euclid(n);
    let (ix, iy) = (gx as i32, gy as i32);
    let a = rnd(w(ix), w(iy), s);
    let b = rnd(w(ix + 1), w(iy), s);
    let c = rnd(w(ix), w(iy + 1), s);
    let d = rnd(w(ix + 1), w(iy + 1), s);
    let top = a + (b - a) * sx;
    let bot = c + (d - c) * sx;
    top + (bot - top) * sy
}

#[inline]
fn cl(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

#[inline]
fn sc(c: [u8; 3], f: f32) -> [u8; 4] {
    [cl(c[0] as f32 * f), cl(c[1] as f32 * f), cl(c[2] as f32 * f), 255]
}

#[inline]
fn sca(c: [u8; 3], f: f32, a: u8) -> [u8; 4] {
    let mut p = sc(c, f);
    p[3] = a;
    p
}

#[inline]
fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [cl(a[0] as f32 + (b[0] as f32 - a[0] as f32) * t), cl(a[1] as f32 + (b[1] as f32 - a[1] as f32) * t), cl(a[2] as f32 + (b[2] as f32 - a[2] as f32) * t)]
}

#[inline]
fn col(b: Block) -> [u8; 3] {
    BLOCKS[b as usize].color
}

fn stone_px(x: i32, y: i32, s: u32) -> f32 {
    let mut f = 1.0 + 0.03 * rnd(x, y, s) + 0.07 * vn(x, y, 4, s + 1) + 0.03 * vn(x, y, 8, s + 2);
    let h = hsh(x, y, s + 3) % 41;
    if h == 0 {
        f -= 0.1;
    } else if h == 1 {
        f += 0.07;
    }
    f
}

fn voronoi(x: i32, y: i32, n: i32, s: u32) -> (usize, f32) {
    let mut best = (0usize, 1e9f32);
    let mut second = 1e9f32;
    for i in 0..n {
        let h = hsh(i, 0, s);
        let px = (h % 1600) as f32 / 100.0;
        let py = ((h >> 12) % 1600) as f32 / 100.0;
        for oy in -1..=1 {
            for ox in -1..=1 {
                let dx = x as f32 + 0.5 - (px + ox as f32 * 16.0);
                let dy = y as f32 + 0.5 - (py + oy as f32 * 16.0);
                let d = (dx * dx + dy * dy).sqrt();
                if d < best.1 {
                    second = best.1;
                    best = (i as usize, d);
                } else if d < second {
                    second = d;
                }
            }
        }
    }
    (best.0, second - best.1)
}

fn ore(x: i32, y: i32, salt: u32, speck: [u8; 3]) -> [u8; 4] {
    let base = col(STONE);
    let spots = [(3, 3), (11, 2), (7, 8), (2, 12), (12, 11)];
    for (i, &(cx, cy)) in spots.iter().enumerate() {
        let h = hsh(i as i32, 7, salt);
        let cx = cx + (h % 3) as i32 - 1;
        let cy = cy + ((h >> 4) % 3) as i32 - 1;
        let dx = x as f32 + 0.5 - cx as f32;
        let dy = y as f32 + 0.5 - cy as f32;
        let r = 1.25 + ((h >> 8) % 3) as f32 * 0.3;
        let d = (dx * dx + dy * dy).sqrt();
        if d < r {
            let hl = if dx < 0.0 && dy < 0.0 { 1.18 } else if dx > 0.4 && dy > 0.4 { 0.85 } else { 1.0 };
            return sc(mix(speck, base, 0.12), hl);
        }
    }
    sc(base, stone_px(x, y, 31))
}

fn cloth(c: [u8; 3], x: i32, y: i32, s: u32) -> [u8; 4] {
    let weave = if (x + y) % 2 == 0 { 1.025 } else { 0.975 };
    let row = if y % 4 == 0 { 0.97 } else { 1.0 };
    let edge = if x == 0 || y == 0 || x == 15 || y == 15 { 0.92 } else { 1.0 };
    sc(c, weave * row * edge * (1.0 + 0.025 * rnd(x, y, s)))
}

fn planks(c: [u8; 3], x: i32, y: i32, s: u32) -> [u8; 4] {
    let board = y / 4;
    let tone = 0.94 + 0.1 * (hsh(board, 0, s) % 100) as f32 / 100.0;
    let joint = (hsh(board, 1, s) % 16) as i32;
    let mut f = tone * (1.0 + 0.035 * rnd(x / 2, y, s + 2) + 0.02 * rnd(x, y, s + 3));
    if y % 4 == 3 {
        f *= 0.74;
    } else if y % 4 == 0 {
        f *= 1.05;
    }
    if x == joint && y % 4 != 3 {
        f *= 0.8;
    }
    if (x == (joint + 2) % 16 || x == (joint + 14) % 16) && y % 4 == 1 {
        f *= 0.86;
    }
    sc(c, f)
}

pub fn texel(t: u16, x: i32, y: i32) -> [u8; 4] {
    match t {
        T_TURF_TOP => {
            let c = col(TURF);
            let mut f = 1.0 + 0.05 * rnd(x, y, 1) + 0.06 * vn(x, y, 8, 2) + 0.04 * vn(x, y, 4, 3);
            let h = hsh(x, y, 4) % 23;
            if h < 2 {
                f *= 1.1;
            } else if h < 4 {
                f *= 0.9;
            }
            sc(c, f)
        }
        T_TURF_SIDE => {
            let depth = 3 + (hsh(x, 0, 5) % 3) as i32;
            if y < depth {
                let f = if y == depth - 1 { 0.86 } else { 1.0 + 0.04 * rnd(x, y, 6) };
                sc(col(TURF), f * 0.96)
            } else {
                texel(T_SOIL, x, y)
            }
        }
        T_SOIL => {
            let c = col(SOIL);
            let mut f = 1.0 + 0.05 * rnd(x, y, 7) + 0.07 * vn(x, y, 4, 8);
            let h = hsh(x, y, 9) % 29;
            if h == 0 {
                f *= 0.8;
            } else if h == 1 {
                f *= 1.14;
            }
            sc(c, f)
        }
        T_STONE => sc(col(STONE), stone_px(x, y, 10)),
        T_RUBBLE => {
            let c = col(RUBBLE);
            let (cell, edge) = voronoi(x, y, 7, 11);
            if edge < 1.1 {
                sc(c, 0.7)
            } else {
                let tone = 0.9 + 0.18 * (hsh(cell as i32, 3, 12) % 100) as f32 / 100.0;
                let lift = if edge < 2.2 { 0.95 } else { 1.0 };
                sc(c, tone * lift * (1.0 + 0.03 * rnd(x, y, 13)))
            }
        }
        T_SAND => {
            let c = col(SAND);
            let mut f = 1.0 + 0.035 * rnd(x, y, 14) + 0.03 * vn(x, y, 8, 15);
            if hsh(x, y, 16) % 19 == 0 {
                f *= 0.9;
            }
            sc(c, f)
        }
        T_GRAVEL => {
            let c = col(GRAVEL);
            let (cell, edge) = voronoi(x, y, 14, 17);
            let tones = [0.78, 0.9, 1.0, 1.1, 0.86, 1.04];
            let tone = tones[(hsh(cell as i32, 0, 18) % 6) as usize];
            let warm = if hsh(cell as i32, 1, 18) % 3 == 0 { [146, 128, 112] } else { c };
            let f = if edge < 0.8 { 0.72 } else { tone };
            sc(warm, f * (1.0 + 0.03 * rnd(x, y, 19)))
        }
        T_WATER => {
            let c = col(WATER);
            let mut f = 1.0 + 0.05 * vn(x, y, 8, 20) + 0.02 * rnd(x, y, 21);
            let wave = (y + (vn(x, 0, 8, 22) * 2.0).round() as i32).rem_euclid(6);
            if wave == 0 && hsh(x / 3, y, 23) % 3 != 0 {
                f *= 1.16;
            }
            sc(c, f)
        }
        T_TRUNK_SIDE => {
            let c = col(TRUNK);
            let tone = 0.9 + 0.14 * (hsh(x, 0, 24) % 100) as f32 / 100.0;
            let groove = hsh(x, 1, 24) % 4 == 0;
            let mut f = tone * (1.0 + 0.06 * vn(x, y, 4, 25) + 0.025 * rnd(x, y, 26));
            if groove {
                f *= 0.76;
            }
            if hsh(x, y / 3, 27) % 17 == 0 {
                f *= 0.85;
            }
            sc(c, f)
        }
        T_TRUNK_TOP => {
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let r = (dx * dx + dy * dy).sqrt() + 0.5 * vn(x, y, 4, 28);
            if x == 0 || y == 0 || x == 15 || y == 15 {
                sc(col(TRUNK), 0.82 + 0.05 * rnd(x, y, 29))
            } else {
                let wood = mix(col(PLANKS), col(TRUNK), 0.25);
                let ring = if (r as i32) % 3 == 0 { 0.86 } else { 1.0 };
                sc(wood, ring * (1.0 + 0.03 * rnd(x, y, 30)))
            }
        }
        T_FOLIAGE => {
            let c = col(FOLIAGE);
            let blob = vn(x, y, 4, 32);
            let mut f = 0.95 + 0.17 * blob + 0.04 * rnd(x, y, 33);
            let h = hsh(x, y, 34) % 13;
            if h < 2 {
                f *= 0.74;
            } else if h == 2 {
                f *= 1.18;
            }
            sc(c, f)
        }
        T_PLANKS => planks(col(PLANKS), x, y, 35),
        T_GLASS => {
            let c = col(GLASS);
            if x == 0 || y == 0 || x == 15 || y == 15 {
                sca(c, 0.86, 235)
            } else if (x == 1 || y == 1) && x < 15 && y < 15 {
                sca(c, 1.02, 150)
            } else {
                let d = x - y;
                let streak = (d == 3 || d == 4) && x < 10 || d == -2 && x > 6 && x < 12;
                if streak {
                    sca(mix(c, [255, 255, 255], 0.6), 1.0, 130)
                } else {
                    sca(c, 1.0, 46)
                }
            }
        }
        T_BRICK => {
            let c = col(BRICK);
            let course = y / 4;
            let off = if course % 2 == 0 { 0 } else { 4 };
            let mortar = [204, 196, 184];
            if y % 4 == 3 || (x + off) % 8 == 0 {
                sc(mortar, 0.96 + 0.04 * rnd(x, y, 36))
            } else {
                let id = (x + off) / 8;
                let tone = 0.9 + 0.14 * (hsh(id, course, 37) % 100) as f32 / 100.0;
                let hl = if y % 4 == 0 { 1.06 } else { 1.0 };
                sc(c, tone * hl * (1.0 + 0.04 * rnd(x, y, 38)))
            }
        }
        T_COAL => ore(x, y, 39, col(COAL_ORE)),
        T_IRON => ore(x, y, 40, col(IRON_ORE)),
        T_CLAY => {
            let c = col(CLAY);
            let band = if (y / 3) % 2 == 0 { 1.02 } else { 0.97 };
            sc(c, band * (1.0 + 0.025 * rnd(x, y, 41) + 0.03 * vn(x, y, 8, 42)))
        }
        T_SNOW => {
            let c = col(SNOW);
            let mut f = 1.0 - 0.025 * (hsh(x, y, 43) % 3) as f32 + 0.015 * vn(x, y, 8, 44);
            if hsh(x, y, 45) % 31 == 0 {
                f *= 0.93;
            }
            sc(c, f)
        }
        T_ICE => {
            let c = col(ICE);
            let f = 1.0 + 0.05 * vn(x, y, 8, 47);
            let d = x - y;
            if d == 4 && x < 12 || d == 5 && x < 9 || d == -5 && x > 2 && x < 9 {
                sc(mix(c, [255, 255, 255], 0.5), 1.0)
            } else {
                sc(c, f)
            }
        }
        T_BEDROCK => {
            let c = col(BEDROCK);
            let v = hsh(x / 2, y / 2, 48) % 4;
            let f = [0.7, 1.0, 1.25, 1.5][v as usize];
            sc(c, f * (1.0 + 0.05 * rnd(x, y, 49)))
        }
        T_THATCH_SIDE | T_THATCH_TOP => {
            let c = col(THATCH);
            let salt = if t == T_THATCH_TOP { 50 } else { 51 };
            let band = y / 8;
            let ly = y % 8;
            let end = 6 + (hsh(x, band, salt + 1) % 2) as i32;
            if ly >= end {
                return sc(mix(c, [120, 92, 40], 0.45), 0.86 + 0.06 * rnd(x, y, salt + 4));
            }
            let tone = 0.84 + 0.26 * (hsh(x, band, salt + 2) % 100) as f32 / 100.0;
            let mut f = tone * (1.0 + 0.03 * rnd(x, y, salt + 3));
            if ly == 0 {
                f *= 1.06;
            }
            if hsh(x, y, salt + 5) % 9 == 0 {
                f *= 0.86;
            }
            sc(c, f)
        }
        T_SLATE => {
            let c = col(SLATE);
            let course = y / 4;
            let off = if course % 2 == 0 { 0 } else { 4 };
            let id = (x + off) / 8;
            let tone = 0.92 + 0.14 * (hsh(id, course, 52) % 100) as f32 / 100.0;
            let grad = [1.14, 1.05, 0.97, 0.74][(y % 4) as usize];
            let mut f = tone * grad * (1.0 + 0.025 * rnd(x, y, 53));
            if (x + off) % 8 == 0 && y % 4 != 3 {
                f *= 0.78;
            }
            sc(c, f)
        }
        T_MARBLE => {
            let c = col(MARBLE);
            let mut f = 1.0 + 0.012 * rnd(x, y, 54) + 0.025 * vn(x, y, 8, 55);
            let vein = x as f32 * 0.55 + y as f32 + 3.2 * vn(x, y, 8, 56);
            let d = (vein - 9.0).abs();
            if d < 0.6 {
                f *= 0.9;
            } else if d < 1.3 {
                f *= 0.96;
            }
            sc(c, f)
        }
        T_CLOTH_W => cloth(col(CLOTH_WHITE), x, y, 58),
        T_CLOTH_R => cloth(col(CLOTH_RED), x, y, 59),
        T_CLOTH_B => cloth(col(CLOTH_BLUE), x, y, 60),
        T_DOOR_LO | T_DOOR_HI => {
            let c = col(DOOR);
            let frame = x <= 1 || x >= 14 || (t == T_DOOR_LO && y >= 14) || (t == T_DOOR_HI && y <= 1);
            let mut f = 1.0 + 0.03 * rnd(x / 2, y, 61) + 0.02 * rnd(x, y, 62);
            if frame {
                f *= 0.84;
                if x == 0 || x == 15 {
                    f *= 0.9;
                }
                return sc(c, f);
            }
            if t == T_DOOR_HI && (4..=11).contains(&x) && (3..=9).contains(&y) {
                if x == 4 || x == 11 || y == 3 || y == 9 {
                    return sc(c, 0.72);
                }
                if x == 7 || x == 8 || y == 6 {
                    return sc(c, 0.82);
                }
                let g = mix(col(GLASS), [120, 160, 190], 0.25);
                let hl = if x - y == 2 || x - y == 1 { 1.1 } else { 1.0 };
                return sc(g, hl);
            }
            let (py0, py1) = if t == T_DOOR_LO { (2, 11) } else { (11, 14) };
            let inset = (4..=11).contains(&x) && (py0..=py1).contains(&y);
            if inset {
                if x == 4 || y == py0 {
                    f *= 0.8;
                } else if x == 11 || y == py1 {
                    f *= 1.08;
                } else {
                    f *= 0.94;
                }
            }
            if x % 4 == 2 && !inset {
                f *= 0.9;
            }
            if t == T_DOOR_LO && x >= 12 && x <= 13 && (0..=1).contains(&y) {
                return sc([66, 60, 54], if x == 12 && y == 0 { 1.6 } else { 1.0 });
            }
            sc(c, f)
        }
        T_LADDER => {
            let c = col(LADDER);
            let f = 1.0 + 0.06 * rnd(x, y / 4, 63) + 0.025 * rnd(x, y, 64);
            sc(c, if x % 5 == 0 { f * 0.9 } else { f })
        }
        T_TORCH => {
            let c = [118, 84, 50];
            let f = if x % 4 == 0 { 0.85 } else { 1.0 };
            sc(c, f * (1.0 + 0.05 * rnd(x, y, 65)))
        }
        T_FLAME => {
            let dx = (x as f32 - 7.5).abs() / 8.0;
            let dy = (y as f32 - 7.5).abs() / 8.0;
            let d = dx.max(dy);
            let inner = [255, 246, 196];
            let outer = col(TORCH);
            sc(mix(inner, outer, d), 1.0)
        }
        T_LAMP => {
            let c = col(LAMP);
            let metal = [88, 76, 60];
            if x == 0 || y == 0 || x == 15 || y == 15 {
                sc(metal, 0.9)
            } else if x == 1 || y == 1 || x == 14 || y == 14 {
                sc(metal, 1.2)
            } else if x == 7 || x == 8 || y == 7 || y == 8 {
                sc(mix(metal, c, 0.35), 1.0)
            } else {
                let dx = (x as f32 - 7.5).abs();
                let dy = (y as f32 - 7.5).abs();
                let r = (dx * dx + dy * dy).sqrt() / 9.0;
                sc(mix([255, 250, 226], c, r), 1.0)
            }
        }
        T_BENCH_TOP => {
            let c = col(WORKBENCH);
            if x == 0 || y == 0 || x == 15 || y == 15 {
                sc(c, 0.7)
            } else if x == 5 || x == 10 || y == 5 || y == 10 {
                sc(c, 0.8)
            } else {
                let p = planks(mix(c, col(PLANKS), 0.4), x, y, 66);
                [p[0], p[1], p[2], 255]
            }
        }
        T_BENCH_SIDE => {
            let c = col(WORKBENCH);
            if y <= 2 {
                let f = if y == 2 { 0.72 } else { 1.12 };
                sc(mix(c, col(PLANKS), 0.4), f)
            } else if x <= 2 || x >= 13 {
                let f = if x == 2 || x == 13 { 0.7 } else { 0.92 };
                sc(c, f * (1.0 + 0.03 * rnd(x, y, 67)))
            } else if (4..=11).contains(&y) && (4..=11).contains(&x) {
                if y == 4 || x == 4 {
                    sc(c, 0.72)
                } else if x == 7 && y == 7 || x == 8 && y == 7 {
                    sc([70, 62, 54], 1.0)
                } else {
                    sc(c, 1.02)
                }
            } else {
                sc(c, 0.58 + 0.03 * rnd(x, y, 68))
            }
        }
        T_STAIRS_SIDE => {
            let c = col(STAIRS);
            let solid = x >= 8 || y >= 8;
            if !solid {
                return sc(c, 0.5);
            }
            let mut f = 1.0 + 0.03 * rnd(x / 2, y, 69);
            if (y == 0 && x >= 8) || (y == 8 && x < 8) {
                f *= 1.18;
            } else if x == 8 && y < 8 || x == 0 && y >= 8 {
                f *= 0.78;
            } else if y == 15 {
                f *= 0.8;
            }
            if y % 4 == 3 && y != 15 {
                f *= 0.9;
            }
            sc(c, f)
        }
        T_STAIRS_TOP => {
            let c = col(STAIRS);
            let mut f = 1.0 + 0.03 * rnd(x / 2, y, 70);
            if y == 0 || y == 8 {
                f *= 1.16;
            } else if y == 7 || y == 15 {
                f *= 0.7;
            }
            if y >= 8 {
                f *= 0.88;
            }
            sc(c, f)
        }
        T_WHITE => sc([255, 255, 255], 0.97 + 0.03 * rnd(x, y, 71)),
        T_AGENT_HEAD => {
            let base = [232, 234, 238];
            if (6..=9).contains(&y) && (1..=14).contains(&x) {
                if y >= 7 && y <= 8 && (x == 4 || x == 5 || x == 10 || x == 11) {
                    return [150, 236, 255, 255];
                }
                return [38, 42, 54, 255];
            }
            let f = if y == 0 || y == 15 { 0.9 } else { 1.0 };
            sc(base, f)
        }
        T_AGENT_BODY => {
            let mut f = 1.0 + 0.02 * rnd(x, y, 72);
            if y == 11 || y == 12 {
                f *= 0.72;
            }
            if x == 0 || x == 15 {
                f *= 0.88;
            }
            if (6..=9).contains(&x) && (3..=6).contains(&y) {
                return [255, 255, 255, 255];
            }
            sc([226, 226, 226], f)
        }
        T_AGENT_TOP => {
            let f = if x == 0 || y == 0 || x == 15 || y == 15 { 0.9 } else { 1.0 };
            sc([232, 234, 238], f)
        }
        _ => [255, 0, 255, 255],
    }
}
