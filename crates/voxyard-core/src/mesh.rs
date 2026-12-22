use crate::block::*;
use crate::terrain::{self, HEIGHT};
use crate::texture::{self, *};
use crate::world::World;

pub const FACE_SHADE: [f32; 6] = [0.70, 0.70, 1.0, 0.52, 0.84, 0.84];
pub const AO_CURVE: [f32; 4] = [0.50, 0.66, 0.82, 1.0];
pub const WATER_TOP: f32 = 0.875;
pub const WATER_ALPHA: u8 = 165;
pub const ICE_ALPHA: u8 = 215;
pub const GLASS_ALPHA: u8 = 255;

pub const NORMALS: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

const CORNERS: [[[u8; 3]; 4]; 6] = [
    [[1, 0, 1], [1, 0, 0], [1, 1, 0], [1, 1, 1]],
    [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]],
    [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]],
    [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
    [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]],
    [[1, 0, 0], [0, 0, 0], [0, 1, 0], [1, 1, 0]],
];

const AGENT_COLORS: [[u8; 3]; 6] = [[236, 104, 64], [70, 150, 236], [240, 196, 60], [160, 104, 226], [72, 190, 128], [232, 92, 150]];

#[derive(Clone, Default, Debug)]
pub struct Mesh {
    pub pos: Vec<f32>,
    pub uv: Vec<f32>,
    pub col: Vec<u8>,
}

pub struct RegionMesh {
    pub lo: [i32; 3],
    pub hi: [i32; 3],
    pub opaque: Mesh,
    pub translucent: Mesh,
}

#[inline]
fn face_uv(f: usize, l: [f32; 3]) -> (f32, f32) {
    match f {
        0 => (1.0 - l[2], 1.0 - l[1]),
        1 => (l[2], 1.0 - l[1]),
        2 => (l[0], l[2]),
        3 => (l[0], 1.0 - l[2]),
        4 => (l[0], 1.0 - l[1]),
        _ => (1.0 - l[0], 1.0 - l[1]),
    }
}

#[inline]
fn shade_rgba(v: f32, tint: [u8; 3], a: u8) -> [u8; 4] {
    let cool = 0.10 * (1.0 - v);
    let r = tint[0] as f32 * v;
    let g = tint[1] as f32 * v;
    let b = tint[2] as f32 * (v + cool).min(1.0);
    [r.round().clamp(0.0, 255.0) as u8, g.round().clamp(0.0, 255.0) as u8, b.round().clamp(0.0, 255.0) as u8, a]
}

pub fn agent_color(i: usize) -> [u8; 3] {
    AGENT_COLORS[i % AGENT_COLORS.len()]
}

impl Mesh {
    pub fn new() -> Mesh {
        Mesh::default()
    }

    pub fn clear(&mut self) {
        self.pos.clear();
        self.uv.clear();
        self.col.clear();
    }

    pub fn vertex_count(&self) -> usize {
        self.pos.len() / 3
    }

    pub fn is_empty(&self) -> bool {
        self.pos.is_empty()
    }

    pub fn append(&mut self, o: &Mesh) {
        self.pos.extend_from_slice(&o.pos);
        self.uv.extend_from_slice(&o.uv);
        self.col.extend_from_slice(&o.col);
    }

    #[inline]
    fn vert(&mut self, p: [f32; 3], uv: [f32; 2], c: [u8; 4]) {
        self.pos.extend_from_slice(&p);
        self.uv.extend_from_slice(&uv);
        self.col.extend_from_slice(&c);
    }

    pub fn quad(&mut self, p: [[f32; 3]; 4], uv: [[f32; 2]; 4], c: [[u8; 4]; 4], flip: bool) {
        let order: [usize; 6] = if flip { [1, 2, 3, 1, 3, 0] } else { [0, 1, 2, 0, 2, 3] };
        for &i in &order {
            self.vert(p[i], uv[i], c[i]);
        }
    }

    pub fn face(&mut self, f: usize, lo: [f32; 3], hi: [f32; 3], cell: Option<[f32; 3]>, tile: u16, c: [[u8; 4]; 4], flip: bool) {
        let mut p = [[0f32; 3]; 4];
        let mut uv = [[0f32; 2]; 4];
        for i in 0..4 {
            let s = CORNERS[f][i];
            let mut q = [0f32; 3];
            let mut l = [0f32; 3];
            for k in 0..3 {
                q[k] = if s[k] == 1 { hi[k] } else { lo[k] };
                l[k] = match cell {
                    Some(o) => q[k] - o[k],
                    None => s[k] as f32,
                };
            }
            p[i] = q;
            let (u, v) = face_uv(f, l);
            uv[i] = texture::tile_uv(tile, u, v);
        }
        self.quad(p, uv, c, flip);
    }

    pub fn add_box(&mut self, lo: [f32; 3], hi: [f32; 3], tiles: [u16; 6], tint: [u8; 3], alpha: u8, emissive: bool, cell: Option<[f32; 3]>) {
        for f in 0..6 {
            let v = if emissive { 1.0 } else { FACE_SHADE[f] };
            let c = shade_rgba(v, tint, alpha);
            self.face(f, lo, hi, cell, tiles[f], [c; 4], false);
        }
    }

    pub fn bounds(&self) -> Option<([f32; 3], [f32; 3])> {
        if self.pos.is_empty() {
            return None;
        }
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for p in self.pos.chunks_exact(3) {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        Some((lo, hi))
    }

    pub fn sort_quads<F: Fn([f32; 3]) -> f32>(&mut self, depth: F) {
        let n = self.pos.len() / 18;
        if n < 2 {
            return;
        }
        let mut keys: Vec<(f32, u32)> = (0..n)
            .map(|q| {
                let mut c = [0f32; 3];
                for v in 0..6 {
                    for k in 0..3 {
                        c[k] += self.pos[q * 18 + v * 3 + k];
                    }
                }
                (depth([c[0] / 6.0, c[1] / 6.0, c[2] / 6.0]), q as u32)
            })
            .collect();
        keys.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
        let mut pos = Vec::with_capacity(self.pos.len());
        let mut uv = Vec::with_capacity(self.uv.len());
        let mut col = Vec::with_capacity(self.col.len());
        for &(_, q) in &keys {
            let q = q as usize;
            pos.extend_from_slice(&self.pos[q * 18..q * 18 + 18]);
            uv.extend_from_slice(&self.uv[q * 12..q * 12 + 12]);
            col.extend_from_slice(&self.col[q * 24..q * 24 + 24]);
        }
        self.pos = pos;
        self.uv = uv;
        self.col = col;
    }

    pub fn sort_from_eye(&mut self, eye: [f32; 3]) {
        self.sort_quads(|c| {
            let d = [c[0] - eye[0], c[1] - eye[1], c[2] - eye[2]];
            d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
        });
    }

    pub fn sort_along(&mut self, view_dir: [f32; 3]) {
        self.sort_quads(|c| c[0] * view_dir[0] + c[1] * view_dir[1] + c[2] * view_dir[2]);
    }
}

impl RegionMesh {
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let mut lo = [self.lo[0] as f32, self.lo[1] as f32, self.lo[2] as f32];
        let mut hi = [self.hi[0] as f32 + 1.0, self.hi[1] as f32 + 1.0, self.hi[2] as f32 + 1.0];
        let a = self.opaque.bounds();
        let b = self.translucent.bounds();
        if a.is_some() || b.is_some() {
            lo = [f32::MAX; 3];
            hi = [f32::MIN; 3];
            for (l, h) in [a, b].into_iter().flatten() {
                for k in 0..3 {
                    lo[k] = lo[k].min(l[k]);
                    hi[k] = hi[k].max(h[k]);
                }
            }
        }
        (lo, hi)
    }
}

struct Grid {
    lo: [i32; 3],
    d: [i32; 3],
    b: Vec<u8>,
}

impl Grid {
    fn load(w: &World, lo: [i32; 3], hi: [i32; 3]) -> Grid {
        let d = [hi[0] - lo[0] + 1, hi[1] - lo[1] + 1, hi[2] - lo[2] + 1];
        let mut b = vec![AIR; (d[0] * d[1] * d[2]).max(0) as usize];
        let mut i = 0;
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                for x in lo[0]..=hi[0] {
                    b[i] = w.get(x, y, z);
                    i += 1;
                }
            }
        }
        Grid { lo, d, b }
    }

    #[inline]
    fn at(&self, x: i32, y: i32, z: i32) -> Block {
        let (lx, ly, lz) = (x - self.lo[0], y - self.lo[1], z - self.lo[2]);
        if lx < 0 || ly < 0 || lz < 0 || lx >= self.d[0] || ly >= self.d[1] || lz >= self.d[2] {
            return AIR;
        }
        self.b[((ly * self.d[2] + lz) * self.d[0] + lx) as usize]
    }

    #[inline]
    fn occ(&self, x: i32, y: i32, z: i32) -> bool {
        occludes(self.at(x, y, z))
    }

    fn set(&mut self, x: i32, y: i32, z: i32, b: Block) {
        let (lx, ly, lz) = (x - self.lo[0], y - self.lo[1], z - self.lo[2]);
        if lx < 0 || ly < 0 || lz < 0 || lx >= self.d[0] || ly >= self.d[1] || lz >= self.d[2] {
            return;
        }
        self.b[((ly * self.d[2] + lz) * self.d[0] + lx) as usize] = b;
    }
}

fn drop_cut_trees(world: &World, g: &mut Grid, lo: [i32; 3], hi: [i32; 3]) {
    let mut trees = Vec::new();
    terrain::trees_near(world.seed, lo[0], lo[2], hi[0], hi[2], &mut trees);
    for t in &trees {
        if t.x >= lo[0] && t.x <= hi[0] && t.z >= lo[2] && t.z <= hi[2] {
            continue;
        }
        let top = t.ground + t.height;
        for y in top - 2..=top + 1 {
            for z in t.z - 2..=t.z + 2 {
                for x in t.x - 2..=t.x + 2 {
                    if terrain::foliage_at(t, x, y, z) && g.at(x, y, z) == FOLIAGE && !world.is_placed(x, y, z) {
                        g.set(x, y, z, AIR);
                    }
                }
            }
        }
    }
}

#[inline]
fn block_tone(x: i32, y: i32, z: i32) -> f32 {
    let h = terrain::hash3(0x5eed, x, y, z, 77);
    1.0 + ((h % 7) as f32 - 3.0) * 0.011
}

#[inline]
pub fn occludes(b: Block) -> bool {
    opaque(b) || b == FOLIAGE
}

pub fn normalize_region(lo: [i32; 3], hi: [i32; 3]) -> ([i32; 3], [i32; 3]) {
    let mut a = [0; 3];
    let mut b = [0; 3];
    for k in 0..3 {
        a[k] = lo[k].min(hi[k]);
        b[k] = lo[k].max(hi[k]);
    }
    a[1] = a[1].clamp(0, HEIGHT - 1);
    b[1] = b[1].clamp(0, HEIGHT - 1);
    (a, b)
}

pub fn build(world: &World, lo: [i32; 3], hi: [i32; 3]) -> RegionMesh {
    let (lo, hi) = normalize_region(lo, hi);
    let mut g = Grid::load(world, lo, hi);
    drop_cut_trees(world, &mut g, lo, hi);
    let mut opaque_mesh = Mesh::new();
    let mut trans = Mesh::new();
    for y in lo[1]..=hi[1] {
        for z in lo[2]..=hi[2] {
            for x in lo[0]..=hi[0] {
                let b = g.at(x, y, z);
                if b == AIR {
                    continue;
                }
                if has(b, THIN) {
                    thin(&g, &mut opaque_mesh, x, y, z, b);
                } else if has(b, TRANSLUCENT) {
                    translucent(&g, &mut trans, x, y, z, b);
                } else {
                    solid_cube(&g, &mut opaque_mesh, x, y, z, b);
                }
            }
        }
    }
    RegionMesh { lo, hi, opaque: opaque_mesh, translucent: trans }
}

fn solid_cube(g: &Grid, m: &mut Mesh, x: i32, y: i32, z: i32, b: Block) {
    let emissive = emits(b) > 0;
    let tone = if has(b, NATURAL) { block_tone(x, y, z) } else { 1.0 };
    let lo = [x as f32, y as f32, z as f32];
    let hi = [lo[0] + 1.0, lo[1] + 1.0, lo[2] + 1.0];
    for f in 0..6 {
        let n = NORMALS[f];
        let (ox, oy, oz) = (x + n[0], y + n[1], z + n[2]);
        if g.occ(ox, oy, oz) {
            continue;
        }
        let mut ao = [3u8; 4];
        if !emissive {
            for i in 0..4 {
                let s = CORNERS[f][i];
                let mut t = [0i32; 2];
                let mut axes = [0usize; 2];
                let mut j = 0;
                for k in 0..3 {
                    if n[k] == 0 {
                        axes[j] = k;
                        t[j] = if s[k] == 1 { 1 } else { -1 };
                        j += 1;
                    }
                }
                let mut d1 = [0i32; 3];
                d1[axes[0]] = t[0];
                let mut d2 = [0i32; 3];
                d2[axes[1]] = t[1];
                let s1 = g.occ(ox + d1[0], oy + d1[1], oz + d1[2]);
                let s2 = g.occ(ox + d2[0], oy + d2[1], oz + d2[2]);
                let c = g.occ(ox + d1[0] + d2[0], oy + d1[1] + d2[1], oz + d1[2] + d2[2]);
                ao[i] = if s1 && s2 { 0 } else { 3 - (s1 as u8 + s2 as u8 + c as u8) };
            }
        }
        let mut c = [[0u8; 4]; 4];
        for i in 0..4 {
            let v = if emissive { 1.0 } else { FACE_SHADE[f] * AO_CURVE[ao[i] as usize] * tone };
            c[i] = shade_rgba(v, [255, 255, 255], 255);
        }
        let flip = (ao[0] as u32 + ao[2] as u32) < (ao[1] as u32 + ao[3] as u32);
        let mut tile = tile_for(b, f);
        if b == TURF && f != 2 && f != 3 && occludes(g.at(x, y + 1, z)) {
            tile = T_SOIL;
        }
        m.face(f, lo, hi, None, tile, c, flip);
    }
}

fn translucent(g: &Grid, m: &mut Mesh, x: i32, y: i32, z: i32, b: Block) {
    let lo = [x as f32, y as f32, z as f32];
    let mut hi = [lo[0] + 1.0, lo[1] + 1.0, lo[2] + 1.0];
    let alpha = match b {
        WATER => WATER_ALPHA,
        ICE => ICE_ALPHA,
        _ => GLASS_ALPHA,
    };
    if b == WATER && g.at(x, y + 1, z) != WATER {
        hi[1] = lo[1] + WATER_TOP;
    }
    for f in 0..6 {
        let n = NORMALS[f];
        let nb = g.at(x + n[0], y + n[1], z + n[2]);
        if occludes(nb) || nb == b {
            continue;
        }
        let c = shade_rgba(FACE_SHADE[f], [255, 255, 255], alpha);
        m.face(f, lo, hi, Some(lo), tile_for(b, f), [c; 4], false);
    }
}

fn thin(g: &Grid, m: &mut Mesh, x: i32, y: i32, z: i32, b: Block) {
    let o = [x as f32, y as f32, z as f32];
    let at = |dx: f32, dy: f32, dz: f32| [o[0] + dx, o[1] + dy, o[2] + dz];
    match b {
        DOOR => {
            let wall = |dx: i32, dz: i32| {
                let n = g.at(x + dx, y, z + dz);
                solid(n) || n == DOOR
            };
            let sx = wall(1, 0) as i32 + wall(-1, 0) as i32;
            let sz = wall(0, 1) as i32 + wall(0, -1) as i32;
            let tile = if g.at(x, y - 1, z) == DOOR { T_DOOR_HI } else { T_DOOR_LO };
            let t = 3.0 / 32.0;
            let (lo, hi) = if sx >= sz { (at(0.0, 0.0, 0.5 - t), at(1.0, 1.0, 0.5 + t)) } else { (at(0.5 - t, 0.0, 0.0), at(0.5 + t, 1.0, 1.0)) };
            m.add_box(lo, hi, [tile; 6], [255, 255, 255], 255, false, Some(o));
        }
        LADDER => {
            let mut side = None;
            for &(dx, dz) in &[(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if occludes(g.at(x + dx, y, z + dz)) {
                    side = Some((dx, dz));
                    break;
                }
            }
            let gap = 0.5 / 16.0;
            let part = |m: &mut Mesh, a0: f32, a1: f32, d0: f32, d1: f32, y0: f32, y1: f32| {
                let (o0, o1) = match side {
                    Some((1, 0)) | Some((0, 1)) => (1.0 - gap - d1, 1.0 - gap - d0),
                    Some(_) => (gap + d0, gap + d1),
                    None => (0.5 - (d1 - d0) * 0.5, 0.5 + (d1 - d0) * 0.5),
                };
                let along_z = matches!(side, Some((1, 0)) | Some((-1, 0)));
                let (lo, hi) = if along_z { (at(o0, y0, a0), at(o1, y1, a1)) } else { (at(a0, y0, o0), at(a1, y1, o1)) };
                m.add_box(lo, hi, [T_LADDER; 6], [255, 255, 255], 255, false, None);
            };
            let s16 = 1.0 / 16.0;
            part(m, 2.0 * s16, 3.5 * s16, 0.0, 1.5 * s16, 0.0, 1.0);
            part(m, 12.5 * s16, 14.0 * s16, 0.0, 1.5 * s16, 0.0, 1.0);
            for k in 0..4 {
                let y0 = (k as f32 * 4.0 + 1.5) * s16;
                part(m, 3.5 * s16, 12.5 * s16, 0.25 * s16, 1.25 * s16, y0, y0 + s16);
            }
        }
        TORCH => {
            let r = 1.0 / 16.0;
            m.add_box(at(0.5 - r, 0.0, 0.5 - r), at(0.5 + r, 0.62, 0.5 + r), [T_TORCH; 6], [255, 255, 255], 255, false, Some(o));
            let f = 1.6 / 16.0;
            m.add_box(at(0.5 - f, 0.62, 0.5 - f), at(0.5 + f, 0.82, 0.5 + f), [T_FLAME; 6], [255, 255, 255], 255, true, None);
        }
        _ => {
            m.add_box(o, at(1.0, 1.0, 1.0), [tile_for(b, 0); 6], [255, 255, 255], 255, false, Some(o));
        }
    }
}

pub fn agent_figure(m: &mut Mesh, feet: [f32; 3], color: [u8; 3]) {
    let p = |dx: f32, dy: f32, dz: f32| [feet[0] + dx, feet[1] + dy, feet[2] + dz];
    let dark = [(color[0] as f32 * 0.5) as u8, (color[1] as f32 * 0.5) as u8, (color[2] as f32 * 0.5) as u8];
    let arm = [(color[0] as f32 * 0.86) as u8, (color[1] as f32 * 0.86) as u8, (color[2] as f32 * 0.86) as u8];
    let w = [T_WHITE; 6];
    let body = [T_AGENT_BODY, T_AGENT_BODY, T_WHITE, T_WHITE, T_AGENT_BODY, T_AGENT_BODY];
    m.add_box(p(-0.2, 0.0, -0.1), p(-0.03, 0.62, 0.1), w, dark, 255, false, None);
    m.add_box(p(0.03, 0.0, -0.1), p(0.2, 0.62, 0.1), w, dark, 255, false, None);
    m.add_box(p(-0.26, 0.62, -0.15), p(0.26, 1.22, 0.15), body, color, 255, false, None);
    m.add_box(p(-0.37, 0.68, -0.1), p(-0.27, 1.18, 0.1), w, arm, 255, false, None);
    m.add_box(p(0.27, 0.68, -0.1), p(0.37, 1.18, 0.1), w, arm, 255, false, None);
    let head = [T_AGENT_HEAD, T_AGENT_HEAD, T_AGENT_TOP, T_AGENT_TOP, T_AGENT_HEAD, T_AGENT_HEAD];
    m.add_box(p(-0.23, 1.24, -0.23), p(0.23, 1.7, 0.23), head, [255, 255, 255], 255, false, None);
    m.add_box(p(-0.025, 1.7, -0.025), p(0.025, 1.84, 0.025), w, [90, 92, 100], 255, false, None);
    let tip = [color[0].saturating_add(40), color[1].saturating_add(40), color[2].saturating_add(40)];
    m.add_box(p(-0.05, 1.84, -0.05), p(0.05, 1.94, 0.05), w, tip, 255, true, None);
}

pub fn auto_region(world: &World, margin: i32) -> ([i32; 3], [i32; 3]) {
    let (mut lo, mut hi) = match world.edit_bounds() {
        Some((a, b)) => ([a[0] - margin, a[1], a[2] - margin], [b[0] + margin, b[1], b[2] + margin]),
        None => {
            let p = world.agents.first().map(|a| a.block()).unwrap_or_else(|| terrain::spawn_point(world.seed));
            ([p[0] - 16, p[1], p[2] - 16], [p[0] + 15, p[1], p[2] + 15])
        }
    };
    let mut ground = i32::MAX;
    let mut top = i32::MIN;
    for z in lo[2]..=hi[2] {
        for x in lo[0]..=hi[0] {
            let c = terrain::column(world.seed, x, z);
            ground = ground.min(c.h);
            let mut y = (c.h + 9).min(HEIGHT - 1);
            while y > c.h && world.get(x, y, z) == AIR {
                y -= 1;
            }
            top = top.max(y);
            if c.h < terrain::SEA {
                top = top.max(terrain::SEA);
            }
        }
    }
    lo[1] = (lo[1].min(ground) - 3).max(0);
    hi[1] = (hi[1].max(top) + 1).min(HEIGHT - 1);
    (lo, hi)
}
