use crate::block::*;

pub const TILE: usize = 16;
pub const PAD: usize = 8;
pub const CELL: usize = TILE + 2 * PAD;
pub const COLS: usize = 8;
pub const ROWS: usize = 8;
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
pub const T_ASHLAR: u16 = 41;
pub const T_DARK_PLANKS: u16 = 42;
pub const T_TILES: u16 = 43;
pub const T_MOSSY: u16 = 44;
pub const T_TIMBER: u16 = 45;
pub const T_HAY_SIDE: u16 = 46;
pub const T_HAY_TOP: u16 = 47;
pub const T_PATH_TOP: u16 = 48;
pub const T_PATH_SIDE: u16 = 49;
pub const TILE_COUNT: u16 = 50;

pub fn tile_for(b: Block, face: usize) -> u16 {
    let top = face == 2;
    let bottom = face == 3;
    let cap = top || bottom;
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
            if cap {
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
            if cap {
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
        ASHLAR => T_ASHLAR,
        DARK_PLANKS => T_DARK_PLANKS,
        TILES => T_TILES,
        MOSSY_RUBBLE => T_MOSSY,
        TIMBER => {
            if cap {
                T_DARK_PLANKS
            } else {
                T_TIMBER
            }
        }
        HAY => {
            if cap {
                T_HAY_TOP
            } else {
                T_HAY_SIDE
            }
        }
        PATH => {
            if top {
                T_PATH_TOP
            } else if bottom {
                T_SOIL
            } else {
                T_PATH_SIDE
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

#[inline]
fn w16(v: i32) -> i32 {
    v.rem_euclid(16)
}

#[inline]
fn pick<const N: usize>(v: [f32; N], h: u32) -> f32 {
    v[(h % N as u32) as usize]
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
fn q(t: f32, step: f32) -> f32 {
    (t / step).round() * step
}

#[inline]
fn cl(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

fn tone(c: [u8; 3], t: f32) -> [u8; 4] {
    let t = t.clamp(-1.6, 1.6);
    let f = if t >= 0.0 { 1.0 + 0.3 * t } else { 1.0 + 0.36 * t };
    let lum = (c[0] as f32 + c[1] as f32 + c[2] as f32) / 3.0;
    let k = (0.05 * lum + 4.0) * t;
    [cl(c[0] as f32 * f + k * 0.8), cl(c[1] as f32 * f + k * 0.35), cl(c[2] as f32 * f - k * 0.7), 255]
}

#[inline]
fn tonea(c: [u8; 3], t: f32, a: u8) -> [u8; 4] {
    let mut p = tone(c, t);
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

struct Cell {
    id: i32,
    edge: f32,
    dx: f32,
    dy: f32,
}

fn cells(x: i32, y: i32, g: i32, s: u32) -> Cell {
    let size = 16.0 / g as f32;
    let fx = x as f32 + 0.5;
    let fy = y as f32 + 0.5;
    let mut best = (0i32, 1e9f32, 0f32, 0f32);
    let mut second = 1e9f32;
    for j in 0..g {
        for i in 0..g {
            let h = hsh(i, j, s);
            let px = (i as f32 + 0.2 + 0.6 * (h & 0xff) as f32 / 255.0) * size;
            let py = (j as f32 + 0.2 + 0.6 * ((h >> 8) & 0xff) as f32 / 255.0) * size;
            for oy in -1..=1 {
                for ox in -1..=1 {
                    let dx = fx - (px + ox as f32 * 16.0);
                    let dy = fy - (py + oy as f32 * 16.0);
                    let d = (dx * dx + dy * dy).sqrt();
                    if d < best.1 {
                        second = best.1;
                        best = (j * g + i, d, dx, dy);
                    } else if d < second {
                        second = d;
                    }
                }
            }
        }
    }
    Cell { id: best.0, edge: second - best.1, dx: best.2, dy: best.3 }
}

fn soil_t(x: i32, y: i32) -> f32 {
    let mut t = 0.24 * vn(x, y, 8, 7) + 0.16 * vn(x, y, 4, 8);
    match hsh(x, y, 9) % 15 {
        0 => t += 0.6,
        1 => t -= 0.6,
        2 => t += 0.32,
        3 => t -= 0.32,
        _ => {}
    }
    if hsh(x / 2, y / 2, 10) % 11 == 0 && (x + y) % 2 == 0 {
        t += 0.35;
    }
    t
}

fn stone_t(x: i32, y: i32, s: u32) -> f32 {
    let mut t = q(0.22 * vn(x, y, 8, s) + 0.18 * vn(x, y, 4, s + 1), 0.14);
    for i in 0..4 {
        let cx = (hsh(i, 0, s + 2) % 16) as i32;
        let cy = (hsh(i, 1, s + 2) % 16) as i32;
        let len = 3 + (hsh(i, 2, s + 2) % 3) as i32;
        let k = w16(x - cx);
        if k < len {
            let ly = w16(cy + if k >= len / 2 + 1 { 1 } else { 0 });
            if y == ly {
                t -= 0.42;
            } else if y == w16(ly + 1) {
                t += 0.2;
            }
        }
    }
    match hsh(x, y, s + 3) % 23 {
        0 => t -= 0.3,
        1 => t += 0.25,
        _ => {}
    }
    t
}

fn rubble_t(x: i32, y: i32, s: u32) -> (f32, bool) {
    let c = cells(x, y, 3, s);
    if c.edge < 1.15 {
        return (-1.0 + 0.1 * rnd(x, y, s + 3), true);
    }
    let base = pick([-0.3, -0.12, 0.0, 0.12, 0.24], hsh(c.id, 0, s + 1));
    let mut t = base - (c.dx + c.dy) * 0.07;
    if c.edge < 2.3 {
        if c.dx + c.dy > 0.0 {
            t -= 0.32;
        } else {
            t += 0.24;
        }
    }
    t += 0.1 * rnd(x, y, s + 2);
    (q(t, 0.16), false)
}

fn boards(c: [u8; 3], x: i32, y: i32, s: u32) -> [u8; 4] {
    let b = y / 4;
    let r = y % 4;
    let j = (hsh(b, 1, s) % 16) as i32;
    let mut t = pick([-0.14, 0.04, -0.04, 0.1], hsh(b, 0, s));
    if r == 3 {
        return tone(c, -0.78 + 0.06 * rnd(x, y, s + 5));
    }
    if x == j {
        return tone(c, -0.62);
    }
    if r == 0 {
        t += 0.22;
    }
    if x == w16(j + 1) {
        t += 0.14;
    } else if x == w16(j - 1) {
        t -= 0.14;
    }
    if r != 0 && hsh((x + b * 5) / 3, y, s + 2) % 4 == 0 {
        t -= 0.2;
    }
    if r == 1 && hsh(b, 3, s) % 2 == 0 && (x == w16(j + 2) || x == w16(j - 2)) {
        t -= 0.42;
    }
    t += 0.05 * rnd(x, y, s + 3);
    tone(c, q(t, 0.1))
}

fn ore(x: i32, y: i32, s: u32, oc: [u8; 3]) -> [u8; 4] {
    let mut best = (1e9f32, 0f32, 0f32, 0f32);
    for i in 0..6 {
        let h = hsh(i, 9, s);
        let cx = (i % 3) as f32 * 5.33 + 1.6 + (h % 30) as f32 / 10.0;
        let cy = (i / 3) as f32 * 8.0 + 1.8 + ((h >> 6) % 45) as f32 / 10.0;
        let r = 1.15 + ((h >> 12) % 4) as f32 * 0.22;
        let dx = x as f32 + 0.5 - cx;
        let dy = y as f32 + 0.5 - cy;
        let d = (dx * dx + dy * dy).sqrt() - r;
        if d < best.0 {
            best = (d, dx, dy, r);
        }
    }
    let (d, dx, dy, _) = best;
    if d < 0.0 {
        let mut t = -(dx + dy) * 0.32;
        if dx < -0.2 && dy < -0.2 {
            t += 0.35;
        }
        return tone(oc, q(t, 0.2));
    }
    let mut t = stone_t(x, y, 31);
    if d < 0.9 && dx + dy > 0.0 {
        t -= 0.45;
    }
    tone(col(STONE), t)
}

fn cloth(c: [u8; 3], x: i32, y: i32, s: u32) -> [u8; 4] {
    let mut t = 0.1 * vn(x, y, 4, s) + 0.06 * vn(x, y, 8, s + 2) + 0.04 * rnd(x, y, s + 1);
    let k = (x + (y / 2) % 2 * 2).rem_euclid(4);
    if k == 0 {
        t -= 0.13;
    } else if k == 2 && y % 2 == 0 {
        t += 0.08;
    }
    if x == 15 || y == 15 {
        t -= 0.12;
    } else if x == 0 || y == 0 {
        t += 0.05;
    }
    tone(c, q(t, 0.06))
}

fn thatch(x: i32, y: i32, s: u32) -> [u8; 4] {
    let c = col(THATCH);
    let layer = y / 8;
    let ly = y % 8;
    let end = 6 + (hsh(x, layer, s + 1) % 2) as i32;
    if ly >= end {
        return tone(mix(c, [112, 84, 46], 0.4), -0.4 + 0.1 * rnd(x, y, s + 4));
    }
    let mut t = pick([-0.3, -0.14, 0.0, 0.12, 0.26], hsh(x, layer, s + 2)) + 0.06 * rnd(x, y, s + 3);
    if ly == 0 {
        t += 0.12;
    }
    if ly == end - 1 {
        t -= 0.12;
    }
    if hsh(x, y, s + 5) % 9 == 0 {
        t -= 0.24;
    }
    tone(c, q(t, 0.12))
}

fn turf_blade(x: i32, y: i32) -> f32 {
    let mut t = 0.3 * vn(x, y, 8, 1) + 0.2 * vn(x, y, 4, 2);
    let h = hsh(x, y, 3) % 17;
    let above = hsh(x, w16(y - 1), 3) % 17;
    if h < 2 {
        t += 0.55;
    } else if above < 2 {
        t -= 0.5;
    } else if h == 2 {
        t -= 0.38;
    } else if h == 3 {
        t += 0.28;
    }
    q(t, 0.16)
}

const LEAVES: [&[(i32, i32)]; 4] = [
    &[(0, 0), (1, 0), (0, 1), (1, 1), (2, 1)],
    &[(1, 0), (2, 0), (0, 1), (1, 1), (2, 1), (1, 2)],
    &[(0, 0), (1, 0), (1, 1), (2, 1), (2, 2)],
    &[(1, 0), (0, 1), (1, 1), (2, 1), (1, 2), (2, 2)],
];

fn leaf_at(x: i32, y: i32, layer: i32, g: i32, off: i32) -> Option<(u32, bool, bool)> {
    let step = 16 / g;
    for i in (0..g * g).rev() {
        let h = hsh(i, layer, 200);
        let lx = (i % g) * step + off + (h % step as u32) as i32;
        let ly = (i / g) * step + off + ((h >> 4) % step as u32) as i32;
        let shape = LEAVES[((h >> 8) % 4) as usize];
        for (k, &(ox, oy)) in shape.iter().enumerate() {
            if w16(lx + ox) == x && w16(ly + oy) == y {
                return Some((h >> 12, k == 0, k == shape.len() - 1));
            }
        }
    }
    None
}

fn foliage(x: i32, y: i32) -> [u8; 4] {
    let c = col(FOLIAGE);
    for &(layer, g, off, base) in &[(2, 3, 1, 0.24f32), (1, 4, 2, -0.1), (0, 4, 0, -0.5)] {
        if let Some((h, first, last)) = leaf_at(x, y, layer, g, off) {
            let hue = match h % 5 {
                0 => mix(c, [138, 156, 56], 0.35),
                1 => mix(c, [46, 108, 80], 0.3),
                _ => c,
            };
            let mut v = base + 0.06 * rnd(x, y, 201);
            if first {
                v += 0.3;
            } else if last {
                v -= 0.24;
            }
            return tone(hue, q(v, 0.12));
        }
    }
    tone(mix(c, [30, 64, 56], 0.3), -1.15)
}

fn timber_beam(x: i32, y: i32) -> bool {
    x == 0 || y == 0 || x == 15 || y == 15 || x + y == 15 || x + y == 16
}

pub fn texel(t: u16, x: i32, y: i32) -> [u8; 4] {
    match t {
        T_TURF_TOP => {
            let c = col(TURF);
            let v = turf_blade(x, y);
            if hsh(x, y, 4) % 21 == 0 {
                return tone(mix(c, [172, 168, 72], 0.45), v);
            }
            tone(c, v)
        }
        T_TURF_SIDE => {
            let mut d = 3 + (hsh(x, 0, 5) % 2) as i32;
            if hsh(x, 1, 5) % 5 == 0 {
                d += 2;
            }
            if y < d {
                let mut v = -0.04 + 0.2 * rnd(x, y, 6);
                if y == d - 1 {
                    v -= 0.36;
                }
                if y == 0 {
                    v += 0.14;
                }
                return tone(col(TURF), q(v, 0.16));
            }
            let mut v = soil_t(x, y);
            if y == d {
                v -= 0.4;
            }
            tone(col(SOIL), q(v, 0.16))
        }
        T_SOIL => tone(col(SOIL), q(soil_t(x, y), 0.16)),
        T_STONE => tone(col(STONE), stone_t(x, y, 10)),
        T_RUBBLE => tone(col(RUBBLE), rubble_t(x, y, 11).0),
        T_SAND => {
            let mut v = 0.14 * vn(x, y, 8, 14) + 0.1 * vn(x, y, 4, 15);
            let ripple = w16(y + (vn(x, 0, 8, 13) * 1.6).round() as i32) % 5 == 0;
            if ripple {
                v -= 0.1;
            }
            match hsh(x, y, 16) % 13 {
                0 => v -= 0.34,
                1 => v += 0.26,
                2 => v -= 0.16,
                _ => {}
            }
            tone(col(SAND), q(v, 0.1))
        }
        T_GRAVEL => {
            let c = col(GRAVEL);
            let cc = cells(x, y, 5, 17);
            if cc.edge < 0.8 {
                return tone(c, -0.95);
            }
            let k = hsh(cc.id, 0, 18);
            let base = match (k >> 4) % 4 {
                0 => mix(c, [150, 120, 96], 0.5),
                1 => mix(c, [108, 110, 116], 0.5),
                _ => c,
            };
            let mut v = pick([-0.34, -0.12, 0.0, 0.14, 0.28, -0.2], k) - (cc.dx + cc.dy) * 0.12;
            if cc.edge < 1.6 && cc.dx + cc.dy < 0.0 {
                v += 0.2;
            }
            tone(base, q(v, 0.16))
        }
        T_WATER => {
            let c = col(WATER);
            let mut v = 0.16 * vn(x, y, 8, 20) + 0.1 * vn(x, y, 4, 21);
            let wave = w16(y + (vn(x, 0, 8, 22) * 2.2).round() as i32) % 8;
            let dash = hsh(x / 3, y, 23) % 3 != 0;
            if wave == 0 && dash {
                v += 0.5;
            } else if wave == 1 && hsh(x / 3, w16(y - 1), 23) % 3 != 0 {
                v -= 0.22;
            } else if wave == 4 && hsh(x / 2, y, 24) % 3 == 0 {
                v += 0.24;
            }
            let hue = if vn(x, y, 8, 25) > 0.25 { mix(c, [40, 128, 150], 0.35) } else { c };
            tone(hue, q(v, 0.12))
        }
        T_TRUNK_SIDE => {
            let c = col(TRUNK);
            let wob = (vn(0, y, 8, 24) * 1.4).round() as i32;
            let xx = w16(x + wob);
            let mut v = pick([0.24, 0.08, -0.06, -0.72], (xx % 4) as u32) + pick([-0.1, 0.0, 0.1], hsh(xx / 4, 0, 25));
            if xx % 4 != 3 && hsh(xx / 4, y, 26) % 9 == 0 {
                v -= 0.5;
            }
            v += 0.07 * rnd(x, y, 27);
            tone(c, q(v, 0.12))
        }
        T_TRUNK_TOP => {
            if x == 0 || y == 0 || x == 15 || y == 15 {
                return tone(col(TRUNK), q(-0.1 + 0.3 * rnd(x, y, 29), 0.15));
            }
            let wood = mix(col(PLANKS), col(TRUNK), 0.25);
            if x == 1 || y == 1 || x == 14 || y == 14 {
                return tone(wood, -0.42);
            }
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let r = (dx * dx + dy * dy).sqrt() * 0.7 + dx.abs().max(dy.abs()) * 0.3 + 0.45 * vn(x, y, 4, 28);
            let fr = r - 2.0 * (r / 2.0).floor();
            let mut v = if fr < 0.75 { -0.3 } else { 0.1 };
            if r < 1.2 {
                v = -0.2;
            }
            v += 0.05 * rnd(x, y, 30);
            tone(wood, q(v, 0.1))
        }
        T_FOLIAGE => foliage(x, y),
        T_PLANKS => boards(col(PLANKS), x, y, 35),
        T_GLASS => {
            let frame = [204, 220, 224];
            if x == 0 || y == 0 {
                return tonea(frame, 0.25, 255);
            }
            if x == 15 || y == 15 {
                return tonea(frame, -0.3, 255);
            }
            let c = col(GLASS);
            if x == 1 || y == 1 || x == 14 || y == 14 {
                return tonea(c, -0.2, 110);
            }
            let d = x - y;
            let glint = (d == 4 || d == 5) && x < 11 || d == -3 && x > 5 && x < 11;
            if glint {
                return tonea(mix(c, [255, 255, 255], 0.7), 0.2, 150);
            }
            tonea(c, 0.1 * vn(x, y, 8, 36), 40)
        }
        T_BRICK => {
            let c = col(BRICK);
            let course = y / 4;
            let r = y % 4;
            let off = if course % 2 == 0 { 0 } else { 4 };
            let bx = w16(x + off);
            let cx = bx % 8;
            if r == 3 || cx == 0 {
                let shade = if r == 3 && cx != 0 { -0.08 } else { 0.0 };
                return tone([196, 186, 172], q(shade - 0.1 + 0.12 * rnd(x, y, 36), 0.1));
            }
            let k = hsh(bx / 8, course, 37);
            let hue = match (k >> 4) % 4 {
                0 => mix(c, [196, 110, 66], 0.45),
                1 => mix(c, [112, 50, 48], 0.35),
                _ => c,
            };
            let mut v = pick([-0.2, -0.06, 0.04, 0.14], k);
            if r == 0 {
                v += 0.24;
            } else if r == 2 {
                v -= 0.2;
            }
            if cx == 1 {
                v += 0.1;
            } else if cx == 7 {
                v -= 0.16;
            }
            v += 0.08 * rnd(x, y, 38);
            tone(hue, q(v, 0.1))
        }
        T_COAL => ore(x, y, 39, [46, 46, 52]),
        T_IRON => ore(x, y, 40, [214, 164, 124]),
        T_CLAY => {
            let mut v = 0.12 * vn(x, y, 8, 41) + 0.08 * vn(x, y, 4, 42);
            v += if (y / 3) % 2 == 0 { 0.05 } else { -0.05 };
            if hsh(x, y, 43) % 17 == 0 {
                v -= 0.24;
            }
            tone(col(CLAY), q(v, 0.08))
        }
        T_SNOW => {
            let mut v = 0.12 * vn(x, y, 8, 44) + 0.08 * vn(x, y, 4, 45);
            match hsh(x, y, 46) % 29 {
                0 => v += 0.6,
                1 | 2 => v -= 0.22,
                _ => {}
            }
            tone(col(SNOW), q(v, 0.08))
        }
        T_ICE => {
            let c = col(ICE);
            let mut v = 0.14 * vn(x, y, 8, 47) + 0.06 * vn(x, y, 4, 48);
            let d = x - y;
            if d == 4 && x < 12 || d == 5 && x < 9 || d == -5 && x > 2 && x < 10 {
                return tone(mix(c, [255, 255, 255], 0.55), 0.2);
            }
            let e = x + y;
            if e == 20 && x > 8 || e == 21 && x > 11 {
                v -= 0.3;
            }
            tone(c, q(v, 0.1))
        }
        T_BEDROCK => {
            let v = pick([-0.75, -0.3, 0.1, 0.5], hsh(x / 2, y / 2, 49)) + 0.16 * rnd(x, y, 50);
            tone(col(BEDROCK), q(v, 0.2))
        }
        T_THATCH_SIDE => thatch(x, y, 51),
        T_THATCH_TOP => thatch(x, y, 57),
        T_SLATE => {
            let c = col(SLATE);
            let course = y / 4;
            let r = y % 4;
            let off = if course % 2 == 0 { 0 } else { 4 };
            let bx = w16(x + off);
            let cx = bx % 8;
            let k = hsh(bx / 8, course, 52);
            let hue = match (k >> 4) % 4 {
                0 => mix(c, [92, 86, 112], 0.4),
                1 => mix(c, [70, 88, 92], 0.4),
                _ => c,
            };
            let mut v = pick([-0.14, 0.0, 0.1, -0.05], k) + pick([0.3, 0.1, -0.05, -0.78], r as u32);
            if r != 3 {
                if cx == 0 {
                    v -= 0.5;
                } else if cx == 1 {
                    v += 0.1;
                }
            }
            v += 0.05 * rnd(x, y, 53);
            tone(hue, q(v, 0.1))
        }
        T_MARBLE => {
            let mut v = 0.06 * vn(x, y, 8, 54) + 0.04 * vn(x, y, 4, 55);
            let a = ((x + y) as f32 + 3.2 * vn(x, y, 8, 56) + 1.2 * vn(x, y, 4, 57)).rem_euclid(16.0);
            let b = ((x - 2 * y) as f32 + 2.4 * vn(x, y, 8, 58)).rem_euclid(16.0);
            if a < 1.0 {
                v -= 0.3;
            } else if a < 2.0 || b < 0.8 {
                v -= 0.12;
            }
            if x == 15 || y == 15 {
                v -= 0.16;
            } else if x == 0 || y == 0 {
                v += 0.06;
            }
            tone(col(MARBLE), q(v, 0.05))
        }
        T_CLOTH_W => cloth(col(CLOTH_WHITE), x, y, 58),
        T_CLOTH_R => cloth(col(CLOTH_RED), x, y, 59),
        T_CLOTH_B => cloth(col(CLOTH_BLUE), x, y, 60),
        T_DOOR_LO | T_DOOR_HI => {
            let c = col(DOOR);
            let lo = t == T_DOOR_LO;
            let grain = 0.08 * rnd(x / 2, y / 3, 61) + 0.04 * rnd(x, y, 62);
            if x <= 1 || x >= 14 || (lo && y >= 14) || (!lo && y <= 1) {
                let mut v = -0.28 + grain;
                if x == 0 || x == 15 || (lo && y == 15) || (!lo && y == 0) {
                    v -= 0.2;
                }
                return tone(c, q(v, 0.1));
            }
            if lo && (12..=13).contains(&x) && (0..=1).contains(&y) {
                return tone([70, 64, 58], if x == 12 && y == 0 { 0.6 } else { -0.1 });
            }
            if !lo && (4..=11).contains(&x) && (3..=9).contains(&y) {
                if x == 4 || x == 11 || y == 3 || y == 9 {
                    return tone(c, -0.62);
                }
                if x == 7 || x == 8 || y == 6 {
                    return tone(c, -0.3);
                }
                let g = [112, 150, 176];
                let hl = if x - y == 1 || x - y == 2 { 0.5 } else { -0.1 };
                return tone(g, hl);
            }
            let (py0, py1) = if lo { (2, 11) } else { (11, 14) };
            let mut v = grain;
            if (4..=11).contains(&x) && (py0..=py1).contains(&y) {
                if x == 4 || y == py0 {
                    v -= 0.4;
                } else if x == 11 || y == py1 {
                    v += 0.18;
                } else {
                    v -= 0.08;
                }
            } else if x % 4 == 2 {
                v -= 0.24;
            }
            tone(c, q(v, 0.08))
        }
        T_LADDER => {
            let v = 0.18 * rnd(x, y / 4, 63) + 0.06 * rnd(x, y, 64) + if x % 5 == 0 { -0.15 } else { 0.0 };
            tone(col(LADDER), q(v, 0.1))
        }
        T_TORCH => {
            let v = if x % 4 == 0 { -0.22 } else { 0.04 } + 0.1 * rnd(x, y, 65);
            tone([118, 84, 50], q(v, 0.1))
        }
        T_FLAME => {
            let dx = (x as f32 - 7.5).abs() / 8.0;
            let dy = (y as f32 - 7.5).abs() / 8.0;
            let d = dx.max(dy);
            let p = mix([255, 250, 214], col(TORCH), d);
            [p[0], p[1], p[2], 255]
        }
        T_LAMP => {
            let metal = [80, 70, 58];
            if x == 0 || y == 0 || x == 15 || y == 15 {
                return tone(metal, -0.2);
            }
            if x == 1 || y == 1 || x == 14 || y == 14 {
                return tone(metal, 0.35);
            }
            if x == 7 || x == 8 || y == 7 || y == 8 {
                return tone(mix(metal, col(LAMP), 0.3), 0.0);
            }
            let dx = (x as f32 - 7.5).abs();
            let dy = (y as f32 - 7.5).abs();
            let r = (dx * dx + dy * dy).sqrt() / 9.0;
            let p = mix([255, 252, 232], col(LAMP), r);
            [p[0], p[1], p[2], 255]
        }
        T_BENCH_TOP => {
            let c = col(WORKBENCH);
            if x == 0 || y == 0 || x == 15 || y == 15 {
                return tone(c, -0.5);
            }
            if x == 5 || x == 10 || y == 5 || y == 10 {
                return tone(c, -0.42);
            }
            let light = mix(c, col(PLANKS), 0.55);
            let mut v = 0.06 * rnd(x / 2, y, 66) + 0.04 * rnd(x, y, 67);
            if x == 1 || x == 6 || x == 11 || y == 1 || y == 6 || y == 11 {
                v += 0.24;
            } else if x == 4 || x == 9 || x == 14 || y == 4 || y == 9 || y == 14 {
                v -= 0.16;
            }
            tone(light, q(v, 0.08))
        }
        T_BENCH_SIDE => {
            let c = col(WORKBENCH);
            let light = mix(c, col(PLANKS), 0.45);
            if y <= 2 {
                return tone(light, if y == 2 { -0.6 } else if y == 0 { 0.32 } else { 0.12 });
            }
            if x <= 2 || x >= 13 {
                let v = if x == 2 || x == 13 { -0.55 } else if x == 0 || x == 15 { -0.3 } else { 0.0 };
                return tone(c, q(v + 0.08 * rnd(x, y / 3, 67), 0.1));
            }
            if (5..=11).contains(&y) && x == 6 {
                return tone(light, 0.2);
            }
            if (4..=5).contains(&y) && (4..=8).contains(&x) {
                return tone([128, 128, 132], if y == 4 { 0.3 } else { -0.2 });
            }
            if (6..=12).contains(&y) && (9..=10).contains(&x) {
                let tooth = x == 10 && y % 2 == 0;
                return tone([150, 150, 156], if tooth { -0.5 } else if x == 9 { 0.25 } else { 0.0 });
            }
            tone(c, q(-0.82 + 0.06 * rnd(x, y, 68), 0.08))
        }
        T_STAIRS_SIDE => {
            let c = col(STAIRS);
            let solid = x >= 8 || y >= 8;
            if !solid {
                let mut v = -0.62 + 0.05 * rnd(x, y, 69);
                if y == 7 || x == 7 {
                    v -= 0.3;
                }
                return tone(c, q(v, 0.08));
            }
            let mut v = 0.06 * rnd(x / 2, y, 69);
            if (y == 0 && x >= 8) || (y == 8 && x < 8) {
                v += 0.34;
            } else if (y == 1 && x >= 8) || (y == 9 && x < 8) {
                v += 0.12;
            } else if y == 15 {
                v -= 0.4;
            } else if y % 4 == 3 {
                v -= 0.5;
            }
            if x == 8 && y < 8 || x == 0 && y >= 8 {
                v += 0.18;
            } else if x == 15 {
                v -= 0.22;
            }
            tone(c, q(v, 0.08))
        }
        T_STAIRS_TOP => {
            let c = col(STAIRS);
            let mut v = 0.06 * rnd(x / 2, y, 70);
            if y == 0 || y == 8 {
                v += 0.32;
            } else if y == 7 {
                v -= 0.7;
            } else if y == 15 {
                v -= 0.36;
            } else if y == 3 || y == 11 {
                v -= 0.3;
            }
            if y >= 8 {
                v -= 0.1;
            }
            tone(c, q(v, 0.08))
        }
        T_WHITE => {
            let f = 0.97 + 0.03 * rnd(x, y, 71);
            [cl(255.0 * f), cl(255.0 * f), cl(255.0 * f), 255]
        }
        T_AGENT_HEAD => {
            let base = [232u8, 234, 238];
            if (6..=9).contains(&y) && (1..=14).contains(&x) {
                if y >= 7 && y <= 8 && (x == 4 || x == 5 || x == 10 || x == 11) {
                    return [150, 236, 255, 255];
                }
                return [38, 42, 54, 255];
            }
            let f = if y == 0 || y == 15 { 0.9 } else { 1.0 };
            [cl(base[0] as f32 * f), cl(base[1] as f32 * f), cl(base[2] as f32 * f), 255]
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
            [cl(226.0 * f), cl(226.0 * f), cl(226.0 * f), 255]
        }
        T_AGENT_TOP => {
            let f = if x == 0 || y == 0 || x == 15 || y == 15 { 0.9 } else { 1.0 };
            [cl(232.0 * f), cl(234.0 * f), cl(238.0 * f), 255]
        }
        T_ASHLAR => {
            let c = col(ASHLAR);
            let course = y / 8;
            let r = y % 8;
            let joint = if course == 0 { 3 } else { 11 };
            let cx = w16(x - joint);
            if r == 7 || cx == 0 {
                return tone(c, q(-0.9 + 0.1 * rnd(x, y, 80), 0.1));
            }
            let mut v = pick([-0.1, 0.06], hsh(course, 0, 81)) + 0.14 * vn(x, y, 4, 82) + 0.1 * vn(x, y, 8, 83);
            if r == 0 {
                v += 0.3;
            } else if r == 6 {
                v -= 0.34;
            }
            if cx == 1 {
                v += 0.2;
            } else if cx == 15 {
                v -= 0.28;
            }
            match hsh(x, y, 84) % 31 {
                0 => v -= 0.36,
                1 => v += 0.2,
                _ => {}
            }
            tone(c, q(v, 0.12))
        }
        T_DARK_PLANKS => boards(col(DARK_PLANKS), x, y, 85),
        T_TILES => {
            let c = col(TILES);
            let row = y / 8;
            let r = y % 8;
            let off = if row == 0 { 0 } else { 2 };
            let tx = w16(x + off);
            let cx = tx % 4;
            let k = hsh(tx / 4, row, 90);
            let hue = match (k >> 4) % 4 {
                0 => mix(c, [200, 118, 64], 0.45),
                1 => mix(c, [130, 64, 50], 0.4),
                _ => c,
            };
            let mut v = pick([-0.14, -0.02, 0.08, 0.0], k) + pick([0.32, 0.12, -0.1, -0.52], cx as u32);
            if r == 0 {
                v -= 0.5;
            } else if r == 1 {
                v -= 0.16;
            }
            if r == 7 && (cx == 0 || cx == 3) {
                v -= 0.36;
            } else if r == 6 && cx == 1 {
                v += 0.16;
            }
            v += 0.06 * rnd(x, y, 91);
            tone(hue, q(v, 0.12))
        }
        T_MOSSY => {
            let (v, gap) = rubble_t(x, y, 95);
            let m = 0.6 * vn(x, y, 8, 96) + 0.4 * vn(x, y, 4, 97) + if gap { 0.4 } else { 0.0 };
            if m > 0.3 {
                let moss = [88, 118, 54];
                let mv = if gap { -0.5 } else { v * 0.4 + 0.1 } + 0.2 * rnd(x, y, 98);
                let mv = if hsh(x, y, 99) % 11 == 0 { mv + 0.35 } else { mv };
                return tone(moss, q(mv, 0.16));
            }
            tone(col(RUBBLE), v)
        }
        T_TIMBER => {
            if timber_beam(x, y) {
                let mut v = 0.16 * rnd(x / 3, y, 100) + 0.04 * rnd(x, y, 103) - 0.04;
                if x == 0 || y == 0 {
                    v += 0.1;
                }
                return tone(col(DARK_PLANKS), q(v, 0.1));
            }
            let mut v = 0.1 * vn(x, y, 8, 101) + 0.07 * vn(x, y, 4, 102);
            if x == 1 || y == 1 || timber_beam(x - 1, y) || timber_beam(x, y - 1) {
                v -= 0.24;
            }
            if hsh(x, y, 104) % 27 == 0 {
                v -= 0.18;
            }
            tone(col(TIMBER), q(v, 0.06))
        }
        T_HAY_SIDE => {
            let c = col(HAY);
            if y == 3 || y == 4 || y == 11 || y == 12 {
                let v = if y == 3 || y == 11 { 0.12 } else { -0.24 } + 0.1 * rnd(x, y, 110);
                return tone([128, 86, 48], q(v, 0.1));
            }
            let phase = (hsh(x, 0, 111) % 5) as i32;
            let mut v = pick([-0.3, -0.12, 0.0, 0.12, 0.26], hsh(x, (y + phase) / 5, 112)) + 0.05 * rnd(x, y, 113);
            if y == 0 {
                v += 0.2;
            } else if y == 15 {
                v -= 0.3;
            }
            if y == 5 || y == 13 {
                v -= 0.24;
            }
            tone(c, q(v, 0.12))
        }
        T_HAY_TOP => {
            let c = col(HAY);
            if x == 3 || x == 4 || x == 11 || x == 12 {
                let v = if x == 3 || x == 11 { 0.12 } else { -0.24 } + 0.1 * rnd(x, y, 114);
                return tone([128, 86, 48], q(v, 0.1));
            }
            let mut v = pick([-0.36, -0.16, 0.0, 0.14, 0.3], hsh(x, y, 115)) + 0.1 * vn(x, y, 4, 116);
            if x == 0 || y == 0 || x == 15 || y == 15 {
                v -= 0.18;
            }
            tone(c, q(v, 0.12))
        }
        T_PATH_TOP => {
            let c = col(PATH);
            let cc = cells(x, y, 4, 122);
            let stone = hsh(cc.id, 0, 123) % 3 == 0;
            if stone && cc.edge > 1.3 {
                let v = 0.08 - (cc.dx + cc.dy) * 0.3 + pick([-0.1, 0.05, 0.15], hsh(cc.id, 1, 123));
                return tone(mix(col(GRAVEL), [156, 146, 132], 0.4), q(v, 0.16));
            }
            let mut v = 0.15 * vn(x, y, 8, 120) + 0.1 * vn(x, y, 4, 121);
            if stone && cc.edge > 0.8 && cc.dx + cc.dy > 0.0 {
                v -= 0.34;
            }
            match hsh(x, y, 124) % 13 {
                0 => v -= 0.3,
                1 => v += 0.24,
                _ => {}
            }
            tone(c, q(v, 0.12))
        }
        T_PATH_SIDE => {
            if y < 2 {
                let v = if y == 0 { 0.1 } else { -0.06 } + 0.1 * rnd(x, y, 125);
                return tone(col(PATH), q(v, 0.1));
            }
            let mut v = soil_t(x, y);
            if y == 2 {
                v -= 0.4;
            }
            tone(col(SOIL), q(v, 0.16))
        }
        _ => [255, 0, 255, 255],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_block_face_has_a_tile() {
        for b in 1..BLOCK_COUNT as u8 {
            for f in 0..6 {
                let t = tile_for(b, f);
                assert!(t < TILE_COUNT);
                if b != DOOR && b != LADDER && b != TORCH {
                    assert_ne!(t, T_WHITE, "{}", name(b));
                }
            }
        }
        assert!(TILE_COUNT as usize <= COLS * ROWS);
        assert!(ATLAS_W.is_power_of_two() && ATLAS_H.is_power_of_two());
    }

    #[test]
    fn tiles_are_drawn() {
        let a = atlas();
        for t in 0..TILE_COUNT {
            let (x0, y0) = tile_origin(t);
            let mut distinct = std::collections::HashSet::new();
            for y in 0..TILE {
                for x in 0..TILE {
                    let i = ((y0 + y) * ATLAS_W + x0 + x) * 4;
                    assert_ne!(&a[i..i + 4], &[255, 0, 255, 255], "tile {} is missing", t);
                    distinct.insert([a[i], a[i + 1], a[i + 2]]);
                }
            }
            assert!(distinct.len() >= 2, "tile {} is flat", t);
        }
    }
}
