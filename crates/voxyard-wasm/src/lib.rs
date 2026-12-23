use std::cell::RefCell;
use voxyard_core::agent::U;
use voxyard_core::block::*;
use voxyard_core::check;
use voxyard_core::mesh::{self, Mesh, FACE_SHADE, NORMALS};
use voxyard_core::terrain::{self, HEIGHT};
use voxyard_core::texture::{self, ATLAS_H, ATLAS_W, PAD, TILE};
use voxyard_core::world::FxSet;
use voxyard_core::{save, World};

pub const STRIDE: usize = 24;
pub const F_EMIT: u8 = 8;
pub const F_WATER: u8 = 16;
pub const F_LEAF: u8 = 32;
pub const F_AGENT: u8 = 64;

pub type Box3 = ([i32; 3], [i32; 3]);

#[inline]
fn inside(b: &Box3, p: [i32; 3]) -> bool {
    (0..3).all(|k| p[k] >= b.0[k] && p[k] <= b.1[k])
}

#[inline]
fn grow(b: &Box3, n: i32) -> Box3 {
    ([b.0[0] - n, b.0[1] - n, b.0[2] - n], [b.1[0] + n, b.1[1] + n, b.1[2] + n])
}

#[inline]
fn cost(b: Block) -> u8 {
    if b == FOLIAGE || b == WATER || b == ICE {
        2
    } else {
        1
    }
}

pub struct Grid {
    lo: [i32; 3],
    d: [i32; 3],
    b: Vec<u8>,
    sky: Vec<u8>,
    blk: Vec<u8>,
}

impl Grid {
    pub fn load(w: &World, area: Box3, clip: Option<Box3>) -> Grid {
        let lo = [area.0[0], area.0[1].max(0), area.0[2]];
        let hi = [area.1[0], area.1[1].min(HEIGHT - 1), area.1[2]];
        let d = [(hi[0] - lo[0] + 1).max(0), (hi[1] - lo[1] + 1).max(0), (hi[2] - lo[2] + 1).max(0)];
        let n = (d[0] * d[1] * d[2]) as usize;
        let mut b = Vec::with_capacity(n);
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                for x in lo[0]..=hi[0] {
                    let keep = clip.as_ref().map_or(true, |c| inside(c, [x, y, z]));
                    b.push(if keep { w.get(x, y, z) } else { AIR });
                }
            }
        }
        Grid { lo, d, b, sky: vec![15; n], blk: vec![0; n] }
    }

    #[inline]
    fn idx(&self, p: [i32; 3]) -> Option<usize> {
        let (x, y, z) = (p[0] - self.lo[0], p[1] - self.lo[1], p[2] - self.lo[2]);
        if x < 0 || y < 0 || z < 0 || x >= self.d[0] || y >= self.d[1] || z >= self.d[2] {
            None
        } else {
            Some(((y * self.d[2] + z) * self.d[0] + x) as usize)
        }
    }

    #[inline]
    pub fn at(&self, p: [i32; 3]) -> Block {
        self.idx(p).map_or(AIR, |i| self.b[i])
    }

    #[inline]
    fn sample(&self, p: [i32; 3]) -> (Block, u8, u8) {
        self.idx(p).map_or((AIR, 15, 0), |i| (self.b[i], self.sky[i], self.blk[i]))
    }

    pub fn light(&mut self, blocks: bool, flood: bool) {
        let d = [self.d[0] as usize, self.d[1] as usize, self.d[2] as usize];
        if d[0] * d[1] * d[2] == 0 {
            return;
        }
        let mut q: Vec<Vec<u32>> = (0..16).map(|_| Vec::new()).collect();
        for z in 0..d[2] {
            for x in 0..d[0] {
                let mut l: u8 = 15;
                for y in (0..d[1]).rev() {
                    let i = (y * d[2] + z) * d[0] + x;
                    let b = self.b[i];
                    l = if opaque(b) { 0 } else { l.saturating_sub(cost(b) - 1) };
                    self.sky[i] = l;
                    if flood && l > 1 {
                        q[l as usize].push(i as u32);
                    }
                }
            }
        }
        spread(&self.b, &mut self.sky, d, &mut q);
        self.blk.iter_mut().for_each(|v| *v = 0);
        if blocks {
            for i in 0..self.b.len() {
                let e = emits(self.b[i]).min(15);
                if e > 0 {
                    self.blk[i] = e;
                    q[e as usize].push(i as u32);
                }
            }
            spread(&self.b, &mut self.blk, d, &mut q);
        }
    }
}

fn spread(b: &[u8], l: &mut [u8], d: [usize; 3], q: &mut [Vec<u32>]) {
    let plane = d[0] * d[2];
    for lev in (2..16usize).rev() {
        while let Some(i) = q[lev].pop() {
            let i = i as usize;
            if l[i] as usize != lev {
                continue;
            }
            let x = i % d[0];
            let z = (i / d[0]) % d[2];
            let y = i / plane;
            let nb = [
                if x > 0 { i - 1 } else { usize::MAX },
                if x + 1 < d[0] { i + 1 } else { usize::MAX },
                if z > 0 { i - d[0] } else { usize::MAX },
                if z + 1 < d[2] { i + d[0] } else { usize::MAX },
                if y > 0 { i - plane } else { usize::MAX },
                if y + 1 < d[1] { i + plane } else { usize::MAX },
            ];
            for &j in &nb {
                if j == usize::MAX || opaque(b[j]) {
                    continue;
                }
                let c = cost(b[j]) as usize;
                if lev > c && lev - c > l[j] as usize {
                    l[j] = (lev - c) as u8;
                    q[lev - c].push(j as u32);
                }
            }
        }
    }
}

#[inline]
fn put(out: &mut Vec<u8>, v: [f32; 3], uv: [f32; 2], col: [u8; 4], aux: [u8; 4]) {
    for c in v {
        out.extend_from_slice(&c.to_le_bytes());
    }
    for c in uv {
        out.extend_from_slice(&((c.clamp(0.0, 1.0) * 65535.0).round() as u16).to_le_bytes());
    }
    out.extend_from_slice(&col);
    out.extend_from_slice(&aux);
}

fn corner_light(g: &Grid, v: [f32; 3], n: [i32; 3], t: [usize; 2], ctr: [f32; 3], own: (u8, u8)) -> [u8; 3] {
    let q = [v[0] + n[0] as f32 * 0.5, v[1] + n[1] as f32 * 0.5, v[2] + n[2] as f32 * 0.5];
    let d1 = if ctr[t[0]] >= v[t[0]] { 0.5 } else { -0.5 };
    let d2 = if ctr[t[1]] >= v[t[1]] { 0.5 } else { -0.5 };
    let cell = |a: f32, b: f32| {
        let mut c = q;
        c[t[0]] += a;
        c[t[1]] += b;
        [c[0].floor() as i32, c[1].floor() as i32, c[2].floor() as i32]
    };
    let cells = [cell(d1, d2), cell(-d1, d2), cell(d1, -d2), cell(-d1, -d2)];
    let s = cells.map(|c| g.sample(c));
    let o1 = mesh::occludes(s[1].0);
    let o2 = mesh::occludes(s[2].0);
    let oc = mesh::occludes(s[3].0);
    let ao = if o1 && o2 { 0 } else { 3 - (o1 as u8 + o2 as u8 + oc as u8) };
    let mut sum = [0u32; 2];
    let mut cnt = 0u32;
    for (k, &(b, sl, bl)) in s.iter().enumerate() {
        if opaque(b) || k == 3 && o1 && o2 {
            continue;
        }
        sum[0] += sl as u32;
        sum[1] += bl as u32;
        cnt += 1;
    }
    let (sl, bl) = if cnt == 0 { (own.0 as u32, own.1 as u32) } else { ((sum[0] * 17 + cnt / 2) / cnt, (sum[1] * 17 + cnt / 2) / cnt) };
    [ao * 85, sl.min(255) as u8, bl.min(255) as u8]
}

pub fn convert(src: &Mesh, g: &Grid, seal: Option<&Box3>, drop: &dyn Fn([i32; 3]) -> bool, agent: bool, out: &mut Vec<u8>) {
    let nq = src.pos.len() / 18;
    out.reserve(nq * 6 * STRIDE);
    for q in 0..nq {
        let pv = &src.pos[q * 18..q * 18 + 18];
        let p = |k: usize| [pv[k * 3], pv[k * 3 + 1], pv[k * 3 + 2]];
        let (a, b, c) = (p(0), p(1), p(2));
        let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        let axis = if n[0].abs() >= n[1].abs() && n[0].abs() >= n[2].abs() {
            0
        } else if n[1].abs() >= n[2].abs() {
            1
        } else {
            2
        };
        let f = axis * 2 + if n[axis] > 0.0 { 0 } else { 1 };
        let ni = NORMALS[f];
        let mut mn = [f32::MAX; 3];
        let mut mx = [f32::MIN; 3];
        for k in 0..6 {
            let v = p(k);
            for j in 0..3 {
                mn[j] = mn[j].min(v[j]);
                mx[j] = mx[j].max(v[j]);
            }
        }
        let ctr = [(mn[0] + mx[0]) * 0.5, (mn[1] + mx[1]) * 0.5, (mn[2] + mx[2]) * 0.5];
        let cell = [0, 1, 2].map(|k| (ctr[k] - ni[k] as f32 * 0.01).floor() as i32);
        let blk = if agent { AIR } else { g.at(cell) };
        if !agent {
            if drop(cell) {
                continue;
            }
            if let Some(r) = seal {
                let plane = cell[axis] as f32 + if ni[axis] > 0 { 1.0 } else { 0.0 };
                let nc = [cell[0] + ni[0], cell[1] + ni[1], cell[2] + ni[2]];
                if (ctr[axis] - plane).abs() < 1e-3 && !inside(r, nc) {
                    let nb = g.at(nc);
                    if mesh::occludes(nb) || has(blk, TRANSLUCENT) && nb == blk {
                        continue;
                    }
                }
            }
        }
        let mut flags = f as u8;
        let mut tint = [255f32; 3];
        let mut tone = 1.0f32;
        if agent {
            flags |= F_AGENT;
            let s = FACE_SHADE[f].max(0.05);
            for k in 0..3 {
                tint[k] = (src.col[q * 24 + k] as f32 / s).min(255.0);
            }
        } else {
            if emits(blk) > 0 {
                flags |= F_EMIT;
            }
            if blk == WATER {
                flags |= F_WATER;
            }
            if blk == FOLIAGE {
                flags |= F_LEAF;
            }
            if has(blk, NATURAL) {
                let h = terrain::hash3(0x5eed, cell[0], cell[1], cell[2], 77);
                tone = 1.0 + ((h % 7) as f32 - 3.0) * 0.011;
            }
        }
        let t = match axis {
            0 => [1, 2],
            1 => [0, 2],
            _ => [0, 1],
        };
        let (_, own_s, own_b) = g.sample(cell);
        let ks = [0usize, 1, 2, 5];
        let ls = ks.map(|k| if agent { [255, 255, 0] } else { corner_light(g, p(k), ni, t, ctr, (own_s, own_b)) });
        let val = |i: usize| ls[i][0] as u32 * 2 + ls[i][1] as u32 + ls[i][2] as u32;
        let order: [usize; 6] = if val(0) + val(2) < val(1) + val(3) { [1, 2, 3, 1, 3, 0] } else { [0, 1, 2, 0, 2, 3] };
        for &i in &order {
            let vi = q * 6 + ks[i];
            let col = [(tint[0] * 0.95 * tone) as u8, (tint[1] * 0.95 * tone) as u8, (tint[2] * 0.95 * tone) as u8, src.col[vi * 4 + 3]];
            let l = ls[i];
            put(out, p(ks[i]), [src.uv[vi * 2], src.uv[vi * 2 + 1]], col, [flags, l[0], l[1], l[2]]);
        }
    }
}

pub fn sort_quads(buf: &mut Vec<u8>, eye: [f32; 3]) {
    let qb = STRIDE * 6;
    let n = buf.len() / qb;
    if n < 2 {
        return;
    }
    let rd = |o: usize| f32::from_le_bytes([buf[o], buf[o + 1], buf[o + 2], buf[o + 3]]);
    let mut keys: Vec<(f32, u32)> = (0..n)
        .map(|q| {
            let mut d = 0.0;
            for j in 0..3 {
                let mut c = 0.0;
                for k in 0..6 {
                    c += rd(q * qb + k * STRIDE + j * 4);
                }
                let e = c / 6.0 - eye[j];
                d += e * e;
            }
            (d, q as u32)
        })
        .collect();
    keys.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
    let mut out = Vec::with_capacity(buf.len());
    for &(_, q) in &keys {
        let q = q as usize;
        out.extend_from_slice(&buf[q * qb..(q + 1) * qb]);
    }
    *buf = out;
}

fn cut_leaves(w: &World, lo: [i32; 3], hi: [i32; 3]) -> FxSet<[i32; 3]> {
    let mut trees = Vec::new();
    terrain::trees_near(w.seed, lo[0], lo[2], hi[0], hi[2], &mut trees);
    let r = (lo, hi);
    let mut out = FxSet::default();
    for t in &trees {
        if t.x >= lo[0] && t.x <= hi[0] && t.z >= lo[2] && t.z <= hi[2] {
            continue;
        }
        let top = t.ground + t.height;
        for y in top - 2..=top + 1 {
            for z in t.z - 2..=t.z + 2 {
                for x in t.x - 2..=t.x + 2 {
                    let p = [x, y, z];
                    if inside(&r, p) && terrain::foliage_at(t, x, y, z) && w.get(x, y, z) == FOLIAGE && !w.is_placed(x, y, z) {
                        out.insert(p);
                    }
                }
            }
        }
    }
    out
}

fn ground_at(w: &World, x: i32, z: i32) -> i32 {
    match w.flat {
        Some(g) => g,
        None => terrain::height_at(w.seed, x, z),
    }
}

pub struct Viewer {
    pub world: World,
    pub cur: usize,
    pub lo: [i32; 3],
    pub hi: [i32; 3],
    pub land: bool,
    pub bufs: [Vec<u8>; 4],
    pub glow: Vec<f32>,
    pub bounds: [f32; 6],
    pub focus: [f32; 6],
    pub lbox: Box3,
}

impl Viewer {
    pub fn from_json(src: &str, land: bool) -> Result<Viewer, String> {
        let mut world = save::load(src)?;
        let (lo, hi) = mesh::auto_region(&world, 10);
        world.ensure_area(lo[0] - 2, lo[2] - 2, hi[0] + 2, hi[2] + 2);
        let cur = world.log.len();
        let focus = focus_box(&world, lo, hi);
        let mut v = Viewer { world, cur, lo, hi, land, bufs: Default::default(), glow: Vec::new(), bounds: [0.0; 6], focus, lbox: (lo, hi) };
        v.remesh(true);
        Ok(v)
    }

    pub fn seek(&mut self, n: usize) {
        let n = n.min(self.world.log.len());
        while self.cur > n {
            let i = self.cur - 1;
            for j in (0..self.world.log[i].changes.len()).rev() {
                let c = self.world.log[i].changes[j];
                self.world.set(c.pos[0], c.pos[1], c.pos[2], c.old, c.old_placed);
            }
            self.cur -= 1;
        }
        while self.cur < n {
            let i = self.cur;
            for j in 0..self.world.log[i].changes.len() {
                let c = self.world.log[i].changes[j];
                self.world.set(c.pos[0], c.pos[1], c.pos[2], c.new, c.placed);
            }
            self.cur += 1;
        }
        self.world.falling.clear();
    }

    pub fn agent_feet(&self, a: usize) -> [f32; 3] {
        let fixed = if self.cur >= self.world.log.len() {
            self.world.agents[a].pos
        } else {
            let mut p = None;
            for s in self.world.log[..self.cur].iter().rev() {
                if s.agent == a {
                    p = Some(s.pos);
                    break;
                }
            }
            if p.is_none() {
                p = self.world.log.iter().find(|s| s.agent == a).map(|s| s.pos);
            }
            p.unwrap_or(self.world.agents[a].pos)
        };
        let u = U as f32;
        [fixed[0] as f32 / u, fixed[1] as f32 / u, fixed[2] as f32 / u]
    }

    pub fn remesh(&mut self, agents: bool) {
        let region = (self.lo, self.hi);
        let mut g = Grid::load(&self.world, grow(&region, 1), if self.land { None } else { Some(region) });
        g.light(true, true);
        let rm = mesh::build(&self.world, self.lo, self.hi);
        let (bl, bh) = rm.bounds();
        self.bounds = [bl[0], bl[1], bl[2], bh[0], bh[1], bh[2]];
        let seal = if self.land { Some(&region) } else { None };
        let none = |_: [i32; 3]| false;
        let mut o = Vec::new();
        let mut t = Vec::new();
        convert(&rm.opaque, &g, seal, &none, false, &mut o);
        convert(&rm.translucent, &g, seal, &none, false, &mut t);
        drop(rm);
        if agents {
            let mut am = Mesh::new();
            for a in 0..self.world.agents.len() {
                let p = self.agent_feet(a);
                let lo = self.lo.map(|v| v as f32);
                let hi = self.hi.map(|v| v as f32 + 1.0);
                if (0..3).all(|k| p[k] >= lo[k] && p[k] <= hi[k]) {
                    mesh::agent_figure(&mut am, p, mesh::agent_color(a));
                }
            }
            convert(&am, &g, None, &none, true, &mut o);
        }
        self.glow.clear();
        for y in self.lo[1]..=self.hi[1] {
            for z in self.lo[2]..=self.hi[2] {
                for x in self.lo[0]..=self.hi[0] {
                    let b = g.at([x, y, z]);
                    let e = emits(b);
                    if e > 0 {
                        let h = if has(b, THIN) { 0.72 } else { 0.5 };
                        self.glow.extend_from_slice(&[x as f32 + 0.5, y as f32 + h, z as f32 + 0.5, e as f32]);
                    }
                }
            }
        }
        self.bufs[0] = o;
        self.bufs[1] = t;
    }

    pub fn build_land(&mut self, r: i32) {
        self.bufs[2].clear();
        self.bufs[3].clear();
        if !self.land || r <= 0 {
            self.lbox = (self.lo, self.hi);
            return;
        }
        let cx = (self.lo[0] + self.hi[0]) / 2;
        let cz = (self.lo[2] + self.hi[2]) / 2;
        let r = r.max((self.hi[0] - self.lo[0]).max(self.hi[2] - self.lo[2]) / 2 + 12);
        let inner = (self.lo, self.hi);
        let w = &self.world;
        let n = (2 * r + 5) as usize;
        let mut hs = vec![0i32; n * n];
        let (mut ymin, mut ymax) = (self.lo[1], self.hi[1]);
        for j in 0..n {
            for i in 0..n {
                let (x, z) = (cx - r - 2 + i as i32, cz - r - 2 + j as i32);
                let h = ground_at(w, x, z);
                hs[j * n + i] = h;
                let (dx, dz) = ((x - cx) as f32, (z - cz) as f32);
                if dx * dx + dz * dz <= ((r + 2) * (r + 2)) as f32 {
                    ymin = ymin.min(h.min(terrain::SEA) - 2);
                    ymax = ymax.max(h.max(terrain::SEA) + 8);
                }
            }
        }
        let lb = ([cx - r, ymin.max(1), cz - r], [cx + r, ymax.min(HEIGHT - 2), cz + r]);
        self.lbox = lb;
        let hat = |x: i32, z: i32| hs[((z - (cz - r - 2)) as usize) * n + (x - (cx - r - 2)) as usize];
        let g = land_grid(w, &lb, &inner, &hat);
        let leaves = cut_leaves(w, self.lo, self.hi);
        let rr = (r as f32 - 0.5) * (r as f32 - 0.5);
        let mut om = Mesh::new();
        let mut tm = Mesh::new();
        for z in lb.0[2]..=lb.1[2] {
            for x in lb.0[0]..=lb.1[0] {
                let (dx, dz) = (x as f32 + 0.5 - cx as f32, z as f32 + 0.5 - cz as f32);
                if dx * dx + dz * dz > rr {
                    continue;
                }
                let m = hat(x, z).min(hat(x - 1, z)).min(hat(x + 1, z)).min(hat(x, z - 1)).min(hat(x, z + 1));
                let in_xz = x >= inner.0[0] && x <= inner.1[0] && z >= inner.0[2] && z <= inner.1[2];
                for y in (m - 1).max(lb.0[1])..=lb.1[1] {
                    let p = [x, y, z];
                    let b = g.at(p);
                    if b == AIR || has(b, THIN) || in_xz && y >= inner.0[1] && y <= inner.1[1] && !leaves.contains(&p) {
                        continue;
                    }
                    land_cell(&g, p, b, &mut om, &mut tm);
                }
            }
        }
        let none = |_: [i32; 3]| false;
        let mut o = Vec::new();
        let mut t = Vec::new();
        convert(&om, &g, None, &none, false, &mut o);
        convert(&tm, &g, None, &none, false, &mut t);
        self.bufs[2] = o;
        self.bufs[3] = t;
    }
}

fn land_grid(w: &World, lb: &Box3, inner: &Box3, hat: &dyn Fn(i32, i32) -> i32) -> Grid {
    let area = grow(lb, 1);
    let (lo, hi) = area;
    let d = [hi[0] - lo[0] + 1, hi[1] - lo[1] + 1, hi[2] - lo[2] + 1];
    let nn = (d[0] * d[1] * d[2]) as usize;
    let mut b = vec![AIR; nn];
    let at = |x: i32, y: i32, z: i32| (((y - lo[1]) * d[2] + (z - lo[2])) * d[0] + (x - lo[0])) as usize;
    let near = grow(inner, 2);
    for z in lo[2]..=hi[2] {
        for x in lo[0]..=hi[0] {
            if let Some(gr) = w.flat {
                for y in lo[1]..=hi[1] {
                    b[at(x, y, z)] = terrain::flat_block(y, gr);
                }
                continue;
            }
            let c = terrain::column(w.seed, x, z);
            let m = c.h.min(hat(x - 1, z)).min(hat(x + 1, z)).min(hat(x, z - 1)).min(hat(x, z + 1));
            for y in lo[1]..=hi[1] {
                b[at(x, y, z)] = if y < m - 1 && y <= c.h - 1 - c.depth { STONE } else { terrain::base_block(w.seed, &c, x, y, z) };
            }
        }
    }
    if w.flat.is_none() {
        let mut ts = Vec::new();
        terrain::trees_near(w.seed, lo[0], lo[2], hi[0], hi[2], &mut ts);
        let set = |x: i32, y: i32, z: i32, v: Block, b: &mut Vec<u8>| {
            if x >= lo[0] && x <= hi[0] && y >= lo[1] && y <= hi[1] && z >= lo[2] && z <= hi[2] && b[at(x, y, z)] == AIR {
                b[at(x, y, z)] = v;
            }
        };
        for t in &ts {
            for y in t.ground + 1..=t.ground + t.height {
                set(t.x, y, t.z, TRUNK, &mut b);
            }
        }
        for t in &ts {
            let top = t.ground + t.height;
            for y in top - 2..=top + 1 {
                for z in t.z - 2..=t.z + 2 {
                    for x in t.x - 2..=t.x + 2 {
                        if terrain::foliage_at(t, x, y, z) {
                            set(x, y, z, FOLIAGE, &mut b);
                        }
                    }
                }
            }
        }
    }
    for y in near.0[1].max(lo[1])..=near.1[1].min(hi[1]) {
        for z in near.0[2].max(lo[2])..=near.1[2].min(hi[2]) {
            for x in near.0[0].max(lo[0])..=near.1[0].min(hi[0]) {
                b[at(x, y, z)] = w.get(x, y, z);
            }
        }
    }
    let mut g = Grid { lo, d, b, sky: vec![15; nn], blk: vec![0; nn] };
    g.light(false, false);
    g
}

fn land_cell(g: &Grid, p: [i32; 3], b: Block, o: &mut Mesh, t: &mut Mesh) {
    let lo = [p[0] as f32, p[1] as f32, p[2] as f32];
    let mut hi = [lo[0] + 1.0, lo[1] + 1.0, lo[2] + 1.0];
    let above = g.at([p[0], p[1] + 1, p[2]]);
    if has(b, TRANSLUCENT) {
        if b == WATER && above != WATER {
            hi[1] = lo[1] + mesh::WATER_TOP;
        }
        let a = match b {
            WATER => mesh::WATER_ALPHA,
            ICE => mesh::ICE_ALPHA,
            _ => mesh::GLASS_ALPHA,
        };
        for f in 0..6 {
            let n = NORMALS[f];
            let nb = g.at([p[0] + n[0], p[1] + n[1], p[2] + n[2]]);
            if mesh::occludes(nb) || nb == b {
                continue;
            }
            t.face(f, lo, hi, Some(lo), texture::tile_for(b, f), [[255, 255, 255, a]; 4], false);
        }
        return;
    }
    for f in 0..6 {
        let n = NORMALS[f];
        if mesh::occludes(g.at([p[0] + n[0], p[1] + n[1], p[2] + n[2]])) {
            continue;
        }
        let mut tile = texture::tile_for(b, f);
        if b == TURF && f != 2 && f != 3 && mesh::occludes(above) {
            tile = texture::T_SOIL;
        }
        o.face(f, lo, hi, None, tile, [[255, 255, 255, 255]; 4], false);
    }
}

fn built_core(w: &World) -> Option<([i32; 3], [i32; 3])> {
    let (lo, hi) = w.edit_bounds()?;
    let pts: Vec<[i32; 3]> = w.placed_in(lo, hi).into_iter().filter(|p| !has(w.get(p[0], p[1], p[2]), NATURAL)).collect();
    if pts.len() < 40 {
        return None;
    }
    let mut a = [0; 3];
    let mut b = [0; 3];
    for k in 0..3 {
        let mut v: Vec<i32> = pts.iter().map(|p| p[k]).collect();
        v.sort_unstable();
        let cut = if k == 1 { 0 } else { v.len() / 50 };
        a[k] = v[cut];
        b[k] = v[v.len() - 1 - cut];
    }
    Some((a, b))
}

fn focus_box(w: &World, lo: [i32; 3], hi: [i32; 3]) -> [f32; 6] {
    let (a, b) = match built_core(w).or_else(|| w.placed_bounds()).or_else(|| w.edit_bounds()) {
        Some(x) => x,
        None => {
            let p = w.agents.first().map(|a| a.block()).unwrap_or_else(|| terrain::spawn_point(w.seed));
            ([p[0] - 3, p[1], p[2] - 3], [p[0] + 3, p[1] + 2, p[2] + 3])
        }
    };
    let mut fl = [a[0] - 2, a[1], a[2] - 2];
    let mut fh = [b[0] + 2, b[1] + 1, b[2] + 2];
    for k in [0, 2] {
        let span = fh[k] - fl[k] + 1;
        if span < 12 {
            fl[k] -= (12 - span) / 2;
            fh[k] = fl[k] + 11;
        }
    }
    let mut ground = fl[1];
    for z in fl[2]..=fh[2] {
        for x in fl[0]..=fh[0] {
            ground = ground.min(ground_at(w, x, z).max(terrain::SEA - 1));
        }
    }
    fl[1] = ground.max(lo[1]);
    fh[1] = fh[1].max(fl[1] + 4).min(hi[1] + 1);
    [fl[0] as f32, fl[1] as f32, fl[2] as f32, fh[0] as f32 + 1.0, fh[1] as f32 + 1.0, fh[2] as f32 + 1.0]
}

thread_local! {
    static VIEW: RefCell<Option<Viewer>> = const { RefCell::new(None) };
    static TEXT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static ATLAS: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn with<R>(d: R, f: impl FnOnce(&mut Viewer) -> R) -> R {
    VIEW.with(|v| match v.borrow_mut().as_mut() {
        Some(v) => f(v),
        None => d,
    })
}

fn put_text(s: &str) -> u32 {
    TEXT.with(|t| {
        let mut t = t.borrow_mut();
        t.clear();
        t.extend_from_slice(s.as_bytes());
        t.len() as u32
    })
}

#[no_mangle]
pub extern "C" fn vx_alloc(n: u32) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(n as usize);
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[no_mangle]
pub unsafe extern "C" fn vx_free(p: *mut u8, n: u32) {
    if !p.is_null() {
        drop(Vec::from_raw_parts(p, 0, n as usize));
    }
}

#[no_mangle]
pub unsafe extern "C" fn vx_load(p: *const u8, n: u32, land: u32) -> i32 {
    let bytes = std::slice::from_raw_parts(p, n as usize);
    let src = String::from_utf8_lossy(bytes);
    VIEW.with(|s| *s.borrow_mut() = None);
    match Viewer::from_json(&src, land != 0) {
        Ok(v) => {
            let steps = v.world.log.len() as i32;
            VIEW.with(|s| *s.borrow_mut() = Some(v));
            steps
        }
        Err(e) => {
            put_text(&e);
            -1
        }
    }
}

#[no_mangle]
pub extern "C" fn vx_land(r: u32) -> u32 {
    with(0, |v| {
        v.build_land(r as i32);
        (v.bufs[2].len() / STRIDE) as u32
    })
}

#[no_mangle]
pub extern "C" fn vx_land_box(k: u32) -> i32 {
    with(0, |v| match k {
        0..=2 => v.lbox.0[k as usize],
        3..=5 => v.lbox.1[k as usize - 3],
        _ => 0,
    })
}

#[no_mangle]
pub extern "C" fn vx_steps() -> u32 {
    with(0, |v| v.world.log.len() as u32)
}

#[no_mangle]
pub extern "C" fn vx_cur() -> u32 {
    with(0, |v| v.cur as u32)
}

#[no_mangle]
pub extern "C" fn vx_seek(n: u32) -> u32 {
    with(0, |v| {
        v.seek(n as usize);
        v.cur as u32
    })
}

#[no_mangle]
pub extern "C" fn vx_action(i: u32) -> u32 {
    let s = with(String::new(), |v| v.world.log.get(i as usize).map(|s| s.action.clone()).unwrap_or_default());
    put_text(&s)
}

#[no_mangle]
pub extern "C" fn vx_step_agent(i: u32) -> i32 {
    with(-1, |v| v.world.log.get(i as usize).map(|s| s.agent as i32).unwrap_or(-1))
}

#[no_mangle]
pub extern "C" fn vx_step_changes(i: u32) -> u32 {
    with(0, |v| v.world.log.get(i as usize).map(|s| s.changes.len() as u32).unwrap_or(0))
}

#[no_mangle]
pub extern "C" fn vx_agents() -> u32 {
    with(0, |v| v.world.agents.len() as u32)
}

#[no_mangle]
pub extern "C" fn vx_agent_name(i: u32) -> u32 {
    let s = with(String::new(), |v| v.world.agents.get(i as usize).map(|a| a.name.clone()).unwrap_or_default());
    put_text(&s)
}

#[no_mangle]
pub extern "C" fn vx_seed_lo() -> u32 {
    with(0, |v| v.world.seed as u32)
}

#[no_mangle]
pub extern "C" fn vx_seed_hi() -> u32 {
    with(0, |v| (v.world.seed >> 32) as u32)
}

#[no_mangle]
pub extern "C" fn vx_text() -> *const u8 {
    TEXT.with(|t| t.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn vx_text_len() -> u32 {
    TEXT.with(|t| t.borrow().len() as u32)
}

#[no_mangle]
pub extern "C" fn vx_region(k: u32) -> i32 {
    with(0, |v| match k {
        0..=2 => v.lo[k as usize],
        3..=5 => v.hi[k as usize - 3],
        _ => 0,
    })
}

#[no_mangle]
pub extern "C" fn vx_bounds(k: u32) -> f32 {
    with(0.0, |v| v.bounds.get(k as usize).copied().unwrap_or(0.0))
}

#[no_mangle]
pub extern "C" fn vx_focus(k: u32) -> f32 {
    with(0.0, |v| v.focus.get(k as usize).copied().unwrap_or(0.0))
}

#[no_mangle]
pub extern "C" fn vx_mesh(agents: u32) -> u32 {
    with(0, |v| {
        v.remesh(agents != 0);
        (v.bufs[0].len() / STRIDE) as u32
    })
}

#[no_mangle]
pub extern "C" fn vx_count(k: u32) -> u32 {
    with(0, |v| v.bufs.get(k as usize).map_or(0, |b| (b.len() / STRIDE) as u32))
}

#[no_mangle]
pub extern "C" fn vx_buf(k: u32) -> *const u8 {
    with(std::ptr::null(), |v| v.bufs.get(k as usize).map_or(std::ptr::null(), |b| b.as_ptr()))
}

#[no_mangle]
pub extern "C" fn vx_sort(ex: f32, ey: f32, ez: f32) {
    with((), |v| sort_quads(&mut v.bufs[1], [ex, ey, ez]))
}

#[no_mangle]
pub extern "C" fn vx_glow() -> *const f32 {
    with(std::ptr::null(), |v| v.glow.as_ptr())
}

#[no_mangle]
pub extern "C" fn vx_glow_n() -> u32 {
    with(0, |v| (v.glow.len() / 4) as u32)
}

#[no_mangle]
pub extern "C" fn vx_check() -> u32 {
    let s = with(String::new(), |v| {
        if v.world.placed_bounds().is_none() {
            return String::new();
        }
        report_json(&check::check(&v.world, &check::Opts { verify: false, ..check::Opts::default() }))
    });
    put_text(&s)
}

fn json_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn json_p3(out: &mut String, p: [i32; 3]) {
    out.push('[');
    for (k, v) in p.iter().enumerate() {
        if k > 0 {
            out.push(',');
        }
        out.push_str(&v.to_string());
    }
    out.push(']');
}

pub fn report_json(r: &check::Report) -> String {
    let mut o = String::new();
    o.push_str(if r.ok() { "{\"ok\":true" } else { "{\"ok\":false" });
    o.push_str(&format!(",\"errors\":{},\"warnings\":{},\"structures\":{},\"issues\":[", r.errors(), r.warnings(), r.structures.len()));
    for (i, is) in r.issues.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        o.push_str("{\"kind\":");
        json_str(&mut o, is.kind);
        o.push_str(",\"severity\":");
        json_str(&mut o, is.severity.name());
        o.push_str(",\"message\":");
        json_str(&mut o, &is.message);
        o.push_str(",\"fix\":");
        json_str(&mut o, &is.fix);
        o.push_str(",\"at\":");
        json_p3(&mut o, is.at);
        o.push_str(",\"cells\":[");
        for (k, c) in is.cells.iter().take(96).enumerate() {
            if k > 0 {
                o.push(',');
            }
            json_p3(&mut o, *c);
        }
        o.push_str("]}");
    }
    o.push_str("]}");
    o
}

#[no_mangle]
pub extern "C" fn vx_atlas() -> *const u8 {
    ATLAS.with(|a| {
        let mut a = a.borrow_mut();
        if a.is_empty() {
            *a = texture::atlas();
        }
        a.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn vx_atlas_w() -> u32 {
    ATLAS_W as u32
}

#[no_mangle]
pub extern "C" fn vx_atlas_h() -> u32 {
    ATLAS_H as u32
}

#[no_mangle]
pub extern "C" fn vx_atlas_tile() -> u32 {
    TILE as u32
}

#[no_mangle]
pub extern "C" fn vx_atlas_pad() -> u32 {
    PAD as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxyard_core::Mode;

    fn sample_world() -> World {
        let mut w = World::new(9, Mode::Creative);
        let p = w.agents[0].block();
        for k in 0..4 {
            w.begin_step(0, &format!("layer {}", k + 1));
            for dx in 0..3 {
                w.set(p[0] + 2 + dx, p[1] + k, p[2] + 2, if k == 3 { GLASS } else { PLANKS }, true);
            }
            w.end_step();
        }
        w.begin_step(0, "dig");
        w.set(p[0] + 3, p[1] + 1, p[2] + 2, AIR, false);
        w.set(p[0] + 5, p[1] - 1, p[2] + 2, WATER, true);
        w.set(p[0] + 1, p[1], p[2] + 3, TORCH, true);
        w.end_step();
        w
    }

    #[test]
    fn seek_round_trip_restores_world() {
        let src = save::save(&sample_world());
        let mut v = Viewer::from_json(&src, true).unwrap();
        let (lo, hi) = (v.lo, v.hi);
        let end = v.world.region_hash(lo, hi);
        let fresh = World::empty(9, Mode::Creative).region_hash(lo, hi);
        assert_eq!(v.cur, 5);
        v.seek(0);
        assert_eq!(v.world.region_hash(lo, hi), fresh);
        v.seek(2);
        v.seek(5);
        assert_eq!(v.world.region_hash(lo, hi), end);
        v.remesh(true);
        assert!(v.bufs[0].len() / STRIDE > 0);
        assert!(v.bufs[1].len() / STRIDE > 0);
        assert_eq!(v.bufs[0].len() % (STRIDE * 6), 0);
        assert_eq!(v.glow.len(), 4);
    }

    #[test]
    fn landscape_hides_seams_and_keeps_the_build() {
        let src = save::save(&sample_world());
        let mut dio = Viewer::from_json(&src, false).unwrap();
        let mut land = Viewer::from_json(&src, true).unwrap();
        land.build_land(40);
        dio.build_land(40);
        assert!(dio.bufs[2].is_empty());
        assert!(land.bufs[2].len() > land.bufs[0].len());
        assert!(land.bufs[0].len() < dio.bufs[0].len(), "sealed region drops its cut-away walls");
        let flags = |b: &Vec<u8>| (0..b.len() / STRIDE).map(|i| b[i * STRIDE + 20]).collect::<Vec<u8>>();
        assert!(flags(&land.bufs[0]).iter().any(|f| f & F_AGENT != 0));
        assert!(flags(&land.bufs[0]).iter().any(|f| f & F_EMIT != 0));
        assert!(flags(&land.bufs[1]).iter().any(|f| f & F_WATER != 0));
    }

    #[test]
    fn light_is_dark_inside_and_bright_outside() {
        let mut w = World::new_flat(40, Mode::Creative);
        w.begin_step(0, "box");
        for x in 0..5 {
            for y in 41..46 {
                for z in 0..5 {
                    let shell = x == 0 || x == 4 || y == 41 || y == 45 || z == 0 || z == 4;
                    if shell {
                        w.set(x, y, z, BRICK, true);
                    }
                }
            }
        }
        w.end_step();
        let mut g = Grid::load(&w, ([-3, 38, -3], [8, 50, 8]), None);
        g.light(true, true);
        assert_eq!(g.sample([2, 43, 2]).1, 0);
        assert_eq!(g.sample([2, 48, 2]).1, 15);
        assert_eq!(g.sample([-2, 42, 2]).1, 15);
    }

    #[test]
    fn land_grid_matches_generated_terrain() {
        let mut w = World::new(23, Mode::Creative);
        let inner = ([0, 40, 0], [6, 60, 6]);
        let lb = ([-40, 30, -40], [40, 90, 40]);
        w.ensure_area(-42, -42, 42, 42);
        let hat = |x: i32, z: i32| terrain::height_at(23, x, z);
        let g = land_grid(&w, &lb, &inner, &hat);
        let mut checked = 0;
        for z in lb.0[2]..=lb.1[2] {
            for x in lb.0[0]..=lb.1[0] {
                let m = hat(x, z).min(hat(x - 1, z)).min(hat(x + 1, z)).min(hat(x, z - 1)).min(hat(x, z + 1));
                for y in (m - 1).max(lb.0[1])..=lb.1[1] {
                    assert_eq!(g.at([x, y, z]), w.get(x, y, z), "{} {} {}", x, y, z);
                    checked += 1;
                }
            }
        }
        assert!(checked > 100_000);
    }

    #[test]
    fn check_runs_on_the_current_step() {
        let src = save::save(&sample_world());
        VIEW.with(|s| *s.borrow_mut() = Some(Viewer::from_json(&src, true).unwrap()));
        let n = vx_check();
        let text = TEXT.with(|t| String::from_utf8(t.borrow().clone()).unwrap());
        assert_eq!(n as usize, text.len());
        assert!(text.contains("\"ok\""));
        vx_seek(0);
        assert_eq!(vx_check(), 0);
    }
}
