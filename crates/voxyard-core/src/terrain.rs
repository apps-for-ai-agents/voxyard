use crate::block::*;

pub const HEIGHT: i32 = 128;
pub const SEA: i32 = 48;
pub const CS: i32 = 16;

#[inline]
pub fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e3779b97f4a7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

#[inline]
pub fn hash3(seed: u64, x: i32, y: i32, z: i32, salt: u32) -> u64 {
    let a = mix(seed ^ ((x as u32 as u64) | ((z as u32 as u64) << 32)));
    mix(a ^ (((y as u32 as u64) << 32) | salt as u64))
}

#[inline]
fn lat2(seed: u64, ix: i32, iz: i32, salt: u32) -> i64 {
    (hash3(seed, ix, 0, iz, salt) >> 48) as i64
}

#[inline]
fn smooth(t: i64) -> i64 {
    (t * t * (3072 - 2 * t)) >> 20
}

#[inline]
fn lerp(a: i64, b: i64, t: i64) -> i64 {
    a + (((b - a) * t) >> 10)
}

pub fn noise2(seed: u64, x: i32, z: i32, shift: u32, salt: u32) -> i64 {
    let ix = x >> shift;
    let iz = z >> shift;
    let mask = (1i32 << shift) - 1;
    let fx = smooth(((x & mask) as i64 * 1024) >> shift);
    let fz = smooth(((z & mask) as i64 * 1024) >> shift);
    let a = lat2(seed, ix, iz, salt);
    let b = lat2(seed, ix + 1, iz, salt);
    let c = lat2(seed, ix, iz + 1, salt);
    let d = lat2(seed, ix + 1, iz + 1, salt);
    lerp(lerp(a, b, fx), lerp(c, d, fx), fz)
}

pub fn noise3(seed: u64, x: i32, y: i32, z: i32, shift: u32, salt: u32) -> i64 {
    let ix = x >> shift;
    let iy = y >> shift;
    let iz = z >> shift;
    let mask = (1i32 << shift) - 1;
    let fx = smooth(((x & mask) as i64 * 1024) >> shift);
    let fy = smooth(((y & mask) as i64 * 1024) >> shift);
    let fz = smooth(((z & mask) as i64 * 1024) >> shift);
    let l = |dx: i32, dy: i32, dz: i32| (hash3(seed, ix + dx, iy + dy, iz + dz, salt) >> 48) as i64;
    let x00 = lerp(l(0, 0, 0), l(1, 0, 0), fx);
    let x10 = lerp(l(0, 1, 0), l(1, 1, 0), fx);
    let x01 = lerp(l(0, 0, 1), l(1, 0, 1), fx);
    let x11 = lerp(l(0, 1, 1), l(1, 1, 1), fx);
    lerp(lerp(x00, x10, fy), lerp(x01, x11, fy), fz)
}

pub fn height_at(seed: u64, x: i32, z: i32) -> i32 {
    let cont = noise2(seed, x, z, 7, 1);
    let n = (noise2(seed, x, z, 6, 2) * 8 + noise2(seed, x, z, 5, 3) * 4 + noise2(seed, x, z, 4, 4) * 2 + noise2(seed, x, z, 3, 5)) / 15;
    let hills = n - 32768;
    let mountain = (cont - 34000).max(0);
    let amp = 1300 + mountain * 3400 / 31535;
    let h = SEA as i64 + 4 + (hills * 2 * amp / 100) / 65536 + mountain * 18 / 31535;
    h.clamp(6, (HEIGHT - 24) as i64) as i32
}

#[derive(Clone, Copy, Debug)]
pub struct Col {
    pub h: i32,
    pub top: Block,
    pub fill: Block,
    pub depth: i32,
}

pub fn column(seed: u64, x: i32, z: i32) -> Col {
    let h = height_at(seed, x, z);
    if h >= 90 {
        Col { h, top: SNOW, fill: STONE, depth: 1 }
    } else if h >= 82 {
        Col { h, top: STONE, fill: STONE, depth: 1 }
    } else if h <= SEA + 1 {
        let patch = noise2(seed, x, z, 3, 8);
        let top = if h < SEA - 2 && patch < 22000 {
            GRAVEL
        } else if h < SEA - 1 && patch > 50000 {
            CLAY
        } else {
            SAND
        };
        Col { h, top, fill: top, depth: 3 }
    } else {
        Col { h, top: TURF, fill: SOIL, depth: 3 }
    }
}

#[inline]
fn cave(seed: u64, x: i32, y: i32, z: i32) -> bool {
    let a = noise3(seed, x, y, z, 4, 31) - 32768;
    if a.abs() > 2600 {
        return false;
    }
    let b = noise3(seed, x, y, z, 4, 32) - 32768;
    b.abs() < 3800
}

#[inline]
fn cave_allowed(c: &Col, y: i32) -> bool {
    y > 4 && y < c.h - 5 && (c.h > SEA + 2 || y < c.h - 12)
}

pub fn base_block(seed: u64, c: &Col, x: i32, y: i32, z: i32) -> Block {
    if y <= 0 {
        return BEDROCK;
    }
    if y == 1 && hash3(seed, x, 1, z, 9) & 1 == 0 {
        return BEDROCK;
    }
    if y > c.h {
        return if y <= SEA { WATER } else { AIR };
    }
    if y == c.h {
        return c.top;
    }
    if y > c.h - 1 - c.depth {
        return c.fill;
    }
    if cave_allowed(c, y) && cave(seed, x, y, z) {
        return AIR;
    }
    let r = hash3(seed, x, y, z, 11) % 1000;
    if r < 12 && y < 72 {
        COAL_ORE
    } else if r < 18 && y < 44 {
        IRON_ORE
    } else {
        STONE
    }
}

pub const TREE_CELL: i32 = 7;

#[derive(Clone, Copy, Debug)]
pub struct Tree {
    pub x: i32,
    pub z: i32,
    pub ground: i32,
    pub height: i32,
}

pub fn tree_in_cell(seed: u64, gx: i32, gz: i32) -> Option<Tree> {
    let h = hash3(seed, gx, 0, gz, 21);
    let x = gx * TREE_CELL + (h % 5) as i32 + 1;
    let z = gz * TREE_CELL + ((h >> 8) % 5) as i32 + 1;
    let forest = noise2(seed, x, z, 6, 22);
    let p = if forest > 38000 { 70 } else if forest > 30000 { 25 } else { 8 };
    if ((h >> 16) % 100) as i64 >= p {
        return None;
    }
    let c = column(seed, x, z);
    if c.top != TURF || c.h >= 80 {
        return None;
    }
    Some(Tree { x, z, ground: c.h, height: 4 + ((h >> 24) % 3) as i32 })
}

#[inline]
pub fn foliage_at(t: &Tree, x: i32, y: i32, z: i32) -> bool {
    let top = t.ground + t.height;
    let dy = y - top;
    if !(-2..=1).contains(&dy) {
        return false;
    }
    let r = if dy < 0 { 2 } else { 1 };
    let dx = (x - t.x).abs();
    let dz = (z - t.z).abs();
    if dx > r || dz > r {
        return false;
    }
    if dx == r && dz == r && (dy == 1 || r == 2 && (dy == -1 || (t.x + t.z + y) & 1 == 0)) {
        return false;
    }
    true
}

#[inline]
pub fn trunk_at(t: &Tree, x: i32, y: i32, z: i32) -> bool {
    x == t.x && z == t.z && y > t.ground && y <= t.ground + t.height
}

pub fn trees_near(seed: u64, x0: i32, z0: i32, x1: i32, z1: i32, out: &mut Vec<Tree>) {
    let gx0 = (x0 - 3).div_euclid(TREE_CELL);
    let gx1 = (x1 + 3).div_euclid(TREE_CELL);
    let gz0 = (z0 - 3).div_euclid(TREE_CELL);
    let gz1 = (z1 + 3).div_euclid(TREE_CELL);
    for gz in gz0..=gz1 {
        for gx in gx0..=gx1 {
            if let Some(t) = tree_in_cell(seed, gx, gz) {
                if t.x + 2 >= x0 && t.x - 2 <= x1 && t.z + 2 >= z0 && t.z - 2 <= z1 {
                    out.push(t);
                }
            }
        }
    }
}

pub fn block_at(seed: u64, x: i32, y: i32, z: i32) -> Block {
    if y < 0 {
        return BEDROCK;
    }
    if y >= HEIGHT {
        return AIR;
    }
    let c = column(seed, x, z);
    let b = base_block(seed, &c, x, y, z);
    if b != AIR {
        return b;
    }
    let mut ts = Vec::new();
    trees_near(seed, x, z, x, z, &mut ts);
    if ts.iter().any(|t| trunk_at(t, x, y, z)) {
        return TRUNK;
    }
    if ts.iter().any(|t| foliage_at(t, x, y, z)) {
        return FOLIAGE;
    }
    AIR
}

pub fn flat_block(y: i32, ground: i32) -> Block {
    if y <= 0 {
        BEDROCK
    } else if y < ground - 3 {
        STONE
    } else if y < ground {
        SOIL
    } else if y == ground {
        TURF
    } else {
        AIR
    }
}

pub fn gen_chunk_flat(ground: i32, out: &mut [u8]) {
    for y in 0..HEIGHT {
        let b = flat_block(y, ground);
        for lz in 0..CS {
            for lx in 0..CS {
                out[cidx(lx, y, lz)] = b;
            }
        }
    }
}

#[inline]
pub fn cidx(lx: i32, y: i32, lz: i32) -> usize {
    ((y * CS + lz) * CS + lx) as usize
}

pub fn gen_chunk(seed: u64, cx: i32, cz: i32, out: &mut [u8]) {
    let x0 = cx * CS;
    let z0 = cz * CS;
    for lz in 0..CS {
        for lx in 0..CS {
            let x = x0 + lx;
            let z = z0 + lz;
            let c = column(seed, x, z);
            for y in 0..HEIGHT {
                out[cidx(lx, y, lz)] = base_block(seed, &c, x, y, z);
            }
        }
    }
    let mut ts = Vec::new();
    trees_near(seed, x0, z0, x0 + CS - 1, z0 + CS - 1, &mut ts);
    for t in &ts {
        for y in t.ground + 1..=t.ground + t.height {
            let (lx, lz) = (t.x - x0, t.z - z0);
            if (0..CS).contains(&lx) && (0..CS).contains(&lz) && y < HEIGHT && out[cidx(lx, y, lz)] == AIR {
                out[cidx(lx, y, lz)] = TRUNK;
            }
        }
    }
    for t in &ts {
        let top = t.ground + t.height;
        for y in top - 2..=top + 1 {
            if !(0..HEIGHT).contains(&y) {
                continue;
            }
            for z in t.z - 2..=t.z + 2 {
                for x in t.x - 2..=t.x + 2 {
                    let (lx, lz) = (x - x0, z - z0);
                    if (0..CS).contains(&lx) && (0..CS).contains(&lz) && foliage_at(t, x, y, z) && out[cidx(lx, y, lz)] == AIR {
                        out[cidx(lx, y, lz)] = FOLIAGE;
                    }
                }
            }
        }
    }
}

pub fn spawn_point(seed: u64) -> [i32; 3] {
    let mut best = None;
    'outer: for r in 0..200i32 {
        for dz in -r..=r {
            for dx in -r..=r {
                if dx.abs() != r && dz.abs() != r {
                    continue;
                }
                let c = column(seed, dx, dz);
                if c.top == TURF && block_at(seed, dx, c.h + 1, dz) == AIR && block_at(seed, dx, c.h + 2, dz) == AIR {
                    best = Some([dx, c.h + 1, dz]);
                    break 'outer;
                }
            }
        }
    }
    best.unwrap_or([0, HEIGHT - 10, 0])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chunk_matches_block_at() {
        for &(seed, cx, cz) in &[(1u64, 0, 0), (7, -1, 2), (42, 3, -4)] {
            let mut buf = vec![0u8; (CS * CS * HEIGHT) as usize];
            gen_chunk(seed, cx, cz, &mut buf);
            for i in 0..600 {
                let lx = (i * 7) % 16;
                let lz = (i * 11) % 16;
                let y = (i * 13) % HEIGHT;
                assert_eq!(buf[cidx(lx, y, lz)], block_at(seed, cx * 16 + lx, y, cz * 16 + lz), "seed {} {} {} {}", seed, lx, y, lz);
            }
        }
    }
    #[test]
    fn heights_in_range() {
        let mut lo = 999;
        let mut hi = -999;
        for z in (-300..300).step_by(7) {
            for x in (-300..300).step_by(7) {
                let h = height_at(5, x, z);
                lo = lo.min(h);
                hi = hi.max(h);
            }
        }
        assert!(lo < SEA && hi > SEA + 10, "{} {}", lo, hi);
    }
}
