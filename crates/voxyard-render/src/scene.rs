use crate::mathx::*;
use std::collections::VecDeque;
use voxyard_core::block::*;
use voxyard_core::terrain::{self, Col, SEA};
use voxyard_core::texture::{self, *};
use voxyard_core::World;

pub const BS: i32 = 8;

pub const C_AIR: u8 = 0;
pub const C_SOLID: u8 = 1;
pub const C_LEAF: u8 = 2;
pub const C_THIN: u8 = 3;
pub const C_WATER: u8 = 4;
pub const C_GLASS: u8 = 5;

pub struct Grid {
    pub lo: [i32; 3],
    pub d: [i32; 3],
    pub b: Vec<u8>,
    pub bd: [i32; 3],
    pub brick: Vec<u8>,
    pub top: Vec<i16>,
    pub cls: [u8; 256],
    pub glow: [u8; 256],
    pub occ: [bool; 256],
    pub below: u8,
    pub llo: [i32; 3],
    pub ld: [i32; 3],
    pub light: Vec<u8>,
}

pub struct Spec {
    pub lo: [i32; 3],
    pub hi: [i32; 3],
    pub exact: Option<([i32; 3], [i32; 3])>,
    pub caves: bool,
    pub cut_trees: bool,
    pub below_solid: bool,
    pub seal_sides: bool,
    pub light_lo: [i32; 3],
    pub light_hi: [i32; 3],
}

fn classes() -> ([u8; 256], [u8; 256], [bool; 256]) {
    let mut cls = [C_SOLID; 256];
    let mut glow = [0u8; 256];
    let mut occ = [true; 256];
    for i in 0..256usize {
        let b = i as Block;
        if i >= BLOCK_COUNT {
            continue;
        }
        let e = emits(b);
        glow[i] = e;
        occ[i] = opaque(b) || b == FOLIAGE;
        cls[i] = if b == AIR {
            C_AIR
        } else if has(b, LIQUID) && e == 0 {
            C_WATER
        } else if has(b, THIN) {
            C_THIN
        } else if has(b, TRANSLUCENT) {
            C_GLASS
        } else if b == FOLIAGE {
            C_LEAF
        } else {
            C_SOLID
        };
    }
    (cls, glow, occ)
}

#[inline]
fn base_fast(c: &Col, y: i32) -> Block {
    if y <= 0 {
        BEDROCK
    } else if y > c.h {
        if y <= SEA {
            WATER
        } else {
            AIR
        }
    } else if y == c.h {
        c.top
    } else if y > c.h - 1 - c.depth {
        c.fill
    } else {
        STONE
    }
}

pub fn threads_for(n: usize) -> usize {
    if n > 0 {
        return n.min(256);
    }
    std::thread::available_parallelism().map(|v| v.get()).unwrap_or(4).clamp(1, 64)
}

impl Grid {
    #[inline]
    pub fn idx(&self, x: i32, y: i32, z: i32) -> usize {
        (((z - self.lo[2]) * self.d[1] + (y - self.lo[1])) * self.d[0] + (x - self.lo[0])) as usize
    }

    #[inline]
    pub fn inside(&self, x: i32, y: i32, z: i32) -> bool {
        ((x - self.lo[0]) as u32) < self.d[0] as u32 && ((y - self.lo[1]) as u32) < self.d[1] as u32 && ((z - self.lo[2]) as u32) < self.d[2] as u32
    }

    #[inline]
    pub fn at(&self, x: i32, y: i32, z: i32) -> Block {
        if self.inside(x, y, z) {
            return self.b[self.idx(x, y, z)];
        }
        if y < self.lo[1] && ((x - self.lo[0]) as u32) < self.d[0] as u32 && ((z - self.lo[2]) as u32) < self.d[2] as u32 {
            return self.below;
        }
        AIR
    }

    #[inline]
    pub fn occ_at(&self, x: i32, y: i32, z: i32) -> bool {
        self.occ[self.at(x, y, z) as usize]
    }

    #[inline]
    pub fn brick_empty(&self, c: [i32; 3]) -> bool {
        let bx = (c[0] - self.lo[0]) / BS;
        let by = (c[1] - self.lo[1]) / BS;
        let bz = (c[2] - self.lo[2]) / BS;
        self.brick[((bz * self.bd[1] + by) * self.bd[0] + bx) as usize] == 0
    }

    #[inline]
    pub fn col_top(&self, x: i32, z: i32) -> i32 {
        let lx = x - self.lo[0];
        let lz = z - self.lo[2];
        if (lx as u32) < self.d[0] as u32 && (lz as u32) < self.d[2] as u32 {
            self.top[(lz * self.d[0] + lx) as usize] as i32
        } else {
            i32::MIN
        }
    }

    #[inline]
    pub fn light(&self, x: i32, y: i32, z: i32) -> (f32, f32) {
        let lx = x - self.llo[0];
        let ly = y - self.llo[1];
        let lz = z - self.llo[2];
        if (lx as u32) < self.ld[0] as u32 && (ly as u32) < self.ld[1] as u32 && (lz as u32) < self.ld[2] as u32 {
            let v = self.light[((lz * self.ld[1] + ly) * self.ld[0] + lx) as usize];
            return ((v >> 4) as f32, (v & 15) as f32);
        }
        if y > self.col_top(x, z) {
            (15.0, 0.0)
        } else if y < self.lo[1] {
            (0.0, 0.0)
        } else {
            (11.0, 0.0)
        }
    }

    pub fn build(world: &World, s: &Spec, threads: usize) -> Grid {
        let lo = s.lo;
        let d = [s.hi[0] - lo[0] + 1, s.hi[1] - lo[1] + 1, s.hi[2] - lo[2] + 1];
        let (cls, glow, occ) = classes();
        let plane = (d[0] * d[1]) as usize;
        let mut b = vec![AIR; plane * d[2] as usize];
        let mut top = vec![0i16; (d[0] * d[2]) as usize];
        let seed = world.seed;
        let exact = s.exact;
        let caves = s.caves;
        let is_exact = |x: i32, z: i32| match exact {
            Some((a, e)) => x >= a[0] && x <= e[0] && z >= a[2] && z <= e[2],
            None => false,
        };
        let n = threads_for(threads).min(d[2] as usize).max(1);
        std::thread::scope(|sc| {
            let mut lists: Vec<Vec<(usize, &mut [u8])>> = (0..n).map(|_| Vec::new()).collect();
            for (i, slab) in b.chunks_mut(plane).enumerate() {
                lists[i % n].push((i, slab));
            }
            for list in lists {
                sc.spawn(move || {
                    for (i, slab) in list {
                        let z = lo[2] + i as i32;
                        for lx in 0..d[0] {
                            let x = lo[0] + lx;
                            if is_exact(x, z) {
                                for ly in 0..d[1] {
                                    slab[(ly * d[0] + lx) as usize] = world.get(x, lo[1] + ly, z);
                                }
                                continue;
                            }
                            match world.flat {
                                Some(g) => {
                                    for ly in 0..d[1] {
                                        slab[(ly * d[0] + lx) as usize] = terrain::flat_block(lo[1] + ly, g);
                                    }
                                }
                                None => {
                                    let c = terrain::column(seed, x, z);
                                    for ly in 0..d[1] {
                                        let y = lo[1] + ly;
                                        slab[(ly * d[0] + lx) as usize] = if caves { terrain::base_block(seed, &c, x, y, z) } else { base_fast(&c, y) };
                                    }
                                }
                            }
                        }
                    }
                });
            }
        });
        let mut g = Grid { lo, d, b, bd: [(d[0] + BS - 1) / BS, (d[1] + BS - 1) / BS, (d[2] + BS - 1) / BS], brick: Vec::new(), top: Vec::new(), cls, glow, occ, below: if s.below_solid { STONE } else { AIR }, llo: lo, ld: [0; 3], light: Vec::new() };
        if world.flat.is_none() {
            let mut ts = Vec::new();
            terrain::trees_near(seed, lo[0], lo[2], s.hi[0], s.hi[2], &mut ts);
            for pass in 0..2 {
                for t in &ts {
                    let tt = t.ground + t.height;
                    for y in t.ground + 1..=tt + 1 {
                        for z in t.z - 2..=t.z + 2 {
                            for x in t.x - 2..=t.x + 2 {
                                if !g.inside(x, y, z) || is_exact(x, z) {
                                    continue;
                                }
                                let want = if pass == 0 { terrain::trunk_at(t, x, y, z) } else { terrain::foliage_at(t, x, y, z) };
                                let i = g.idx(x, y, z);
                                if want && g.b[i] == AIR {
                                    g.b[i] = if pass == 0 { TRUNK } else { FOLIAGE };
                                }
                            }
                        }
                    }
                }
            }
            if s.cut_trees {
                for t in &ts {
                    if t.x >= lo[0] && t.x <= s.hi[0] && t.z >= lo[2] && t.z <= s.hi[2] {
                        continue;
                    }
                    let tt = t.ground + t.height;
                    for y in tt - 2..=tt + 1 {
                        for z in t.z - 2..=t.z + 2 {
                            for x in t.x - 2..=t.x + 2 {
                                if g.inside(x, y, z) && terrain::foliage_at(t, x, y, z) && g.at(x, y, z) == FOLIAGE && !world.is_placed(x, y, z) {
                                    let i = g.idx(x, y, z);
                                    g.b[i] = AIR;
                                }
                            }
                        }
                    }
                }
            }
        }
        if s.seal_sides {
            for lz in 0..d[2] {
                for lx in 0..d[0] {
                    if lx != 0 && lz != 0 && lx != d[0] - 1 && lz != d[2] - 1 {
                        continue;
                    }
                    let (x, z) = (lo[0] + lx, lo[2] + lz);
                    let cell = |ly: i32| ((lz * d[1] + ly) * d[0] + lx) as usize;
                    let Some(t) = (0..d[1]).rev().find(|&ly| { let v = g.b[cell(ly)]; opaque(v) && v != FOLIAGE && v != TRUNK } && !world.is_placed(x, lo[1] + ly, z)) else { continue };
                    for ly in 0..t {
                        if g.b[cell(ly)] == AIR && !world.is_placed(x, lo[1] + ly, z) {
                            g.b[cell(ly)] = STONE;
                        }
                    }
                }
            }
        }
        for lz in 0..d[2] {
            for lx in 0..d[0] {
                let mut t = lo[1] - 1;
                for ly in (0..d[1]).rev() {
                    let v = g.b[((lz * d[1] + ly) * d[0] + lx) as usize];
                    if v != AIR && v != WATER && !(g.cls[v as usize] == C_THIN || g.cls[v as usize] == C_GLASS) {
                        t = lo[1] + ly;
                        break;
                    }
                }
                top[(lz * d[0] + lx) as usize] = t as i16;
            }
        }
        g.top = top;
        let bd = g.bd;
        let mut brick = vec![0u8; (bd[0] * bd[1] * bd[2]) as usize];
        for lz in 0..d[2] {
            for ly in 0..d[1] {
                let row = ((lz * d[1] + ly) * d[0]) as usize;
                let bi = ((lz / BS) * bd[1] + ly / BS) * bd[0];
                for lx in 0..d[0] {
                    if g.b[row + lx as usize] != AIR {
                        brick[(bi + lx / BS) as usize] = 1;
                    }
                }
            }
        }
        g.brick = brick;
        g.compute_light(s.light_lo, s.light_hi);
        g
    }

    fn compute_light(&mut self, a: [i32; 3], e: [i32; 3]) {
        let mut llo = [0; 3];
        let mut lhi = [0; 3];
        for k in 0..3 {
            llo[k] = a[k].min(e[k]).max(self.lo[k]);
            lhi[k] = a[k].max(e[k]).min(self.lo[k] + self.d[k] - 1);
        }
        llo[1] = self.lo[1];
        lhi[1] = self.lo[1] + self.d[1] - 1;
        if llo[0] > lhi[0] || llo[2] > lhi[2] {
            return;
        }
        let ld = [lhi[0] - llo[0] + 1, lhi[1] - llo[1] + 1, lhi[2] - llo[2] + 1];
        let n = (ld[0] * ld[1] * ld[2]) as usize;
        let mut sky = vec![0u8; n];
        let mut blk = vec![0u8; n];
        let li = |x: i32, y: i32, z: i32| (((z - llo[2]) * ld[1] + (y - llo[1])) * ld[0] + (x - llo[0])) as usize;
        let pass = |b: Block| b == WATER || light_passes(b);
        let mut q: VecDeque<u32> = VecDeque::new();
        for z in llo[2]..=lhi[2] {
            for x in llo[0]..=lhi[0] {
                let t = self.col_top(x, z);
                let mut nt = t;
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let o = self.col_top(x + dx, z + dz);
                    if o != i32::MIN {
                        nt = nt.max(o);
                    }
                }
                for y in (t + 1).max(llo[1])..=lhi[1] {
                    let i = li(x, y, z);
                    sky[i] = 15;
                    if y <= nt + 1 {
                        q.push_back(i as u32);
                    }
                }
            }
        }
        let (dx, dy) = (ld[0] as usize, ld[1] as usize);
        let spread = |lv: &mut Vec<u8>, q: &mut VecDeque<u32>, g: &Grid| {
            while let Some(i) = q.pop_front() {
                let i = i as usize;
                let l = lv[i];
                if l <= 1 {
                    continue;
                }
                let x = (i % dx) as i32;
                let y = ((i / dx) % dy) as i32;
                let z = (i / (dx * dy)) as i32;
                for (ox, oy, oz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                    let (nx, ny, nz) = (x + ox, y + oy, z + oz);
                    if nx < 0 || ny < 0 || nz < 0 || nx >= ld[0] || ny >= ld[1] || nz >= ld[2] {
                        continue;
                    }
                    let j = ((nz * ld[1] + ny) * ld[0] + nx) as usize;
                    if lv[j] + 1 < l && pass(g.at(nx + llo[0], ny + llo[1], nz + llo[2])) {
                        lv[j] = l - 1;
                        q.push_back(j as u32);
                    }
                }
            }
        };
        spread(&mut sky, &mut q, self);
        for z in llo[2]..=lhi[2] {
            for y in llo[1]..=lhi[1] {
                for x in llo[0]..=lhi[0] {
                    let e = self.glow[self.at(x, y, z) as usize];
                    if e > 0 {
                        let i = li(x, y, z);
                        blk[i] = e.min(15);
                        q.push_back(i as u32);
                    }
                }
            }
        }
        spread(&mut blk, &mut q, self);
        self.light = sky.iter().zip(blk.iter()).map(|(s, b)| (s << 4) | b).collect();
        self.llo = llo;
        self.ld = ld;
    }

    pub fn thin_boxes(&self, x: i32, y: i32, z: i32, b: Block, out: &mut [SBox; 8]) -> usize {
        let o = [x as f32, y as f32, z as f32];
        let bx = |lo: V3, hi: V3, tile: u16, glow: bool, cell_uv: bool| SBox { lo: add(o, lo), hi: add(o, hi), tile, glow, cell_uv };
        match b {
            DOOR => {
                let wall = |dx: i32, dz: i32| {
                    let n = self.at(x + dx, y, z + dz);
                    solid(n) || n == DOOR
                };
                let sx = wall(1, 0) as i32 + wall(-1, 0) as i32;
                let sz = wall(0, 1) as i32 + wall(0, -1) as i32;
                let tile = if self.at(x, y - 1, z) == DOOR { T_DOOR_HI } else { T_DOOR_LO };
                let t = 3.0 / 32.0;
                out[0] = if sx >= sz { bx([0.0, 0.0, 0.5 - t], [1.0, 1.0, 0.5 + t], tile, false, true) } else { bx([0.5 - t, 0.0, 0.0], [0.5 + t, 1.0, 1.0], tile, false, true) };
                1
            }
            LADDER => {
                let mut side = None;
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if self.occ_at(x + dx, y, z + dz) {
                        side = Some((dx, dz));
                        break;
                    }
                }
                let gap = 0.5 / 16.0;
                let s16 = 1.0 / 16.0;
                let along_z = matches!(side, Some((1, 0)) | Some((-1, 0)));
                let part = |a0: f32, a1: f32, d0: f32, d1: f32, y0: f32, y1: f32| {
                    let (o0, o1) = match side {
                        Some((1, 0)) | Some((0, 1)) => (1.0 - gap - d1, 1.0 - gap - d0),
                        Some(_) => (gap + d0, gap + d1),
                        None => (0.5 - (d1 - d0) * 0.5, 0.5 + (d1 - d0) * 0.5),
                    };
                    if along_z {
                        bx([o0, y0, a0], [o1, y1, a1], T_LADDER, false, false)
                    } else {
                        bx([a0, y0, o0], [a1, y1, o1], T_LADDER, false, false)
                    }
                };
                out[0] = part(2.0 * s16, 3.5 * s16, 0.0, 1.5 * s16, 0.0, 1.0);
                out[1] = part(12.5 * s16, 14.0 * s16, 0.0, 1.5 * s16, 0.0, 1.0);
                for k in 0..4 {
                    let y0 = (k as f32 * 4.0 + 1.5) * s16;
                    out[2 + k] = part(3.5 * s16, 12.5 * s16, 0.25 * s16, 1.25 * s16, y0, y0 + s16);
                }
                6
            }
            TORCH => {
                let r = 1.0 / 16.0;
                let f = 1.6 / 16.0;
                out[0] = bx([0.5 - r, 0.0, 0.5 - r], [0.5 + r, 0.62, 0.5 + r], T_TORCH, false, true);
                out[1] = bx([0.5 - f, 0.62, 0.5 - f], [0.5 + f, 0.82, 0.5 + f], T_FLAME, true, false);
                2
            }
            _ => {
                out[0] = bx([0.0; 3], [1.0; 3], tile_for(b, 0), emits(b) > 0, true);
                1
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct SBox {
    pub lo: V3,
    pub hi: V3,
    pub tile: u16,
    pub glow: bool,
    pub cell_uv: bool,
}

#[derive(Clone, Copy)]
pub struct ABox {
    pub lo: V3,
    pub hi: V3,
    pub tiles: [u16; 6],
    pub tint: V3,
    pub glow: bool,
}

pub fn agent_boxes(feet: V3, color: [u8; 3], tex: &Tex, out: &mut Vec<ABox>) {
    let p = |dx: f32, dy: f32, dz: f32| [feet[0] + dx, feet[1] + dy, feet[2] + dz];
    let lin = |c: [u8; 3], f: f32| [tex.lut[c[0] as usize] * f, tex.lut[c[1] as usize] * f, tex.lut[c[2] as usize] * f];
    let w = [T_WHITE; 6];
    let body = [T_AGENT_BODY, T_AGENT_BODY, T_WHITE, T_WHITE, T_AGENT_BODY, T_AGENT_BODY];
    let head = [T_AGENT_HEAD, T_AGENT_HEAD, T_AGENT_TOP, T_AGENT_TOP, T_AGENT_HEAD, T_AGENT_HEAD];
    let dark = lin(color, 0.25);
    let arm = lin(color, 0.74);
    let col = lin(color, 1.0);
    let tip = [color[0].saturating_add(40), color[1].saturating_add(40), color[2].saturating_add(40)];
    let mut push = |lo: V3, hi: V3, tiles: [u16; 6], tint: V3, glow: bool| out.push(ABox { lo, hi, tiles, tint, glow });
    push(p(-0.2, 0.0, -0.1), p(-0.03, 0.62, 0.1), w, dark, false);
    push(p(0.03, 0.0, -0.1), p(0.2, 0.62, 0.1), w, dark, false);
    push(p(-0.26, 0.62, -0.15), p(0.26, 1.22, 0.15), body, col, false);
    push(p(-0.37, 0.68, -0.1), p(-0.27, 1.18, 0.1), w, arm, false);
    push(p(0.27, 0.68, -0.1), p(0.37, 1.18, 0.1), w, arm, false);
    push(p(-0.23, 1.24, -0.23), p(0.23, 1.7, 0.23), head, [1.0; 3], false);
    push(p(-0.025, 1.7, -0.025), p(0.025, 1.84, 0.025), w, lin([90, 92, 100], 1.0), false);
    push(p(-0.05, 1.84, -0.05), p(0.05, 1.94, 0.05), w, mul(lin(tip, 1.0), 3.0), true);
}

pub struct Tex {
    pub lut: [f32; 256],
    data: Vec<[f32; 4]>,
    levels: usize,
    lvl_off: Vec<usize>,
    per_tile: usize,
}

impl Tex {
    pub fn new() -> Tex {
        let mut lut = [0f32; 256];
        for (i, v) in lut.iter_mut().enumerate() {
            let c = i as f32 / 255.0;
            *v = if c <= 0.04045 { c / 12.92 } else { powf((c + 0.055) / 1.055, 2.4) };
        }
        let atlas = texture::atlas();
        let mut levels = 1;
        while (TILE >> levels) >= 1 && levels < 8 {
            levels += 1;
        }
        let mut lvl_off = Vec::new();
        let mut per = 0;
        for l in 0..levels {
            lvl_off.push(per);
            let s = TILE >> l;
            per += s * s;
        }
        let mut data = vec![[0f32; 4]; per * TILE_COUNT as usize];
        for t in 0..TILE_COUNT as usize {
            let (x0, y0) = tile_origin(t as u16);
            let base = t * per;
            for y in 0..TILE {
                for x in 0..TILE {
                    let i = ((y0 + y) * ATLAS_W + x0 + x) * 4;
                    data[base + y * TILE + x] = [lut[atlas[i] as usize], lut[atlas[i + 1] as usize], lut[atlas[i + 2] as usize], atlas[i + 3] as f32 / 255.0];
                }
            }
            for l in 1..levels {
                let s = TILE >> l;
                let ps = TILE >> (l - 1);
                for y in 0..s {
                    for x in 0..s {
                        let mut c = [0f32; 4];
                        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                            let p = data[base + lvl_off[l - 1] + (y * 2 + dy) * ps + x * 2 + dx];
                            for k in 0..3 {
                                c[k] += p[k] * p[3];
                            }
                            c[3] += p[3];
                        }
                        let a = c[3].max(1e-6);
                        data[base + lvl_off[l] + y * s + x] = [c[0] / a, c[1] / a, c[2] / a, c[3] * 0.25];
                    }
                }
            }
        }
        Tex { lut, data, levels, lvl_off, per_tile: per }
    }

    #[inline]
    pub fn sample(&self, tile: u16, u: f32, v: f32, lod: usize) -> [f32; 4] {
        let l = lod.min(self.levels - 1);
        let s = TILE >> l;
        let x = ((u * s as f32) as i32).clamp(0, s as i32 - 1) as usize;
        let y = ((v * s as f32) as i32).clamp(0, s as i32 - 1) as usize;
        let t = (tile as usize).min(TILE_COUNT as usize - 1);
        self.data[t * self.per_tile + self.lvl_off[l] + y * s + x]
    }
}

#[inline]
pub fn face_uv(f: usize, l: V3) -> (f32, f32) {
    match f {
        0 => (1.0 - l[2], 1.0 - l[1]),
        1 => (l[2], 1.0 - l[1]),
        2 => (l[0], l[2]),
        3 => (l[0], 1.0 - l[2]),
        4 => (l[0], 1.0 - l[1]),
        _ => (1.0 - l[0], 1.0 - l[1]),
    }
}
