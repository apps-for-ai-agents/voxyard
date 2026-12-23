use crate::mathx::*;
use crate::scene::*;
use voxyard_core::block::*;
use voxyard_core::mesh::WATER_TOP;
use voxyard_core::texture::{tile_for, T_SOIL};

pub struct Walk {
    pub o: V3,
    pub d: V3,
    inv: V3,
    pub c: [i32; 3],
    st: [i32; 3],
    tm: V3,
    td: V3,
    pub t: f32,
    pub axis: i32,
    pub tend: f32,
}

#[inline]
fn argmin(v: V3) -> usize {
    if v[0] <= v[1] && v[0] <= v[2] {
        0
    } else if v[1] <= v[2] {
        1
    } else {
        2
    }
}

impl Walk {
    pub fn start(g: &Grid, o: V3, d: V3, t0: f32, tend: f32) -> Option<Walk> {
        let mut inv = [0f32; 3];
        let mut tn = f32::MIN;
        let mut tf = f32::MAX;
        let mut ax = -1i32;
        for k in 0..3 {
            inv[k] = if d[k].abs() > 1e-9 { 1.0 / d[k] } else if d[k] >= 0.0 { 1e30 } else { -1e30 };
            let a = (g.lo[k] as f32 - o[k]) * inv[k];
            let b = ((g.lo[k] + g.d[k]) as f32 - o[k]) * inv[k];
            let (n, f) = if a < b { (a, b) } else { (b, a) };
            if n > tn {
                tn = n;
                ax = k as i32;
            }
            tf = tf.min(f);
        }
        let ts = tn.max(t0);
        if ts > tf || ts > tend {
            return None;
        }
        let p = madd(o, d, ts);
        let mut c = [0i32; 3];
        let mut st = [0i32; 3];
        let mut tm = [0f32; 3];
        let mut td = [0f32; 3];
        for k in 0..3 {
            c[k] = (p[k].floor() as i32).clamp(g.lo[k], g.lo[k] + g.d[k] - 1);
            st[k] = if d[k] > 0.0 { 1 } else if d[k] < 0.0 { -1 } else { 0 };
            tm[k] = if st[k] > 0 { ((c[k] + 1) as f32 - o[k]) * inv[k] } else if st[k] < 0 { (c[k] as f32 - o[k]) * inv[k] } else { f32::MAX };
            td[k] = inv[k].abs();
        }
        let mut w = Walk { o, d, inv, c, st, tm, td, t: ts, axis: if tn >= t0 { ax } else { -1 }, tend };
        if w.skip(g) {
            Some(w)
        } else {
            None
        }
    }

    #[inline]
    pub fn exit_t(&self) -> f32 {
        self.tm[argmin(self.tm)]
    }

    fn skip(&mut self, g: &Grid) -> bool {
        while g.brick_empty(self.c) {
            let mut bl = [0i32; 3];
            let mut bh = [0i32; 3];
            let mut te = [f32::MAX; 3];
            for k in 0..3 {
                bl[k] = g.lo[k] + (self.c[k] - g.lo[k]) / BS * BS;
                bh[k] = (bl[k] + BS - 1).min(g.lo[k] + g.d[k] - 1);
                te[k] = if self.st[k] > 0 { ((bh[k] + 1) as f32 - self.o[k]) * self.inv[k] } else if self.st[k] < 0 { (bl[k] as f32 - self.o[k]) * self.inv[k] } else { f32::MAX };
            }
            let k = argmin(te);
            let t = te[k].max(self.t);
            if t > self.tend {
                return false;
            }
            for j in 0..3 {
                if j == k {
                    self.c[j] = if self.st[j] > 0 { bh[j] + 1 } else { bl[j] - 1 };
                } else {
                    self.c[j] = ((self.o[j] + self.d[j] * t).floor() as i32).clamp(bl[j], bh[j]);
                }
                self.tm[j] = if self.st[j] > 0 { ((self.c[j] + 1) as f32 - self.o[j]) * self.inv[j] } else if self.st[j] < 0 { (self.c[j] as f32 - self.o[j]) * self.inv[j] } else { f32::MAX };
            }
            self.t = t;
            self.axis = k as i32;
            if ((self.c[k] - g.lo[k]) as u32) >= g.d[k] as u32 {
                return false;
            }
        }
        true
    }

    #[inline]
    pub fn step(&mut self, g: &Grid) -> bool {
        let k = argmin(self.tm);
        self.t = self.tm[k];
        if self.t > self.tend {
            return false;
        }
        self.c[k] += self.st[k];
        self.tm[k] += self.td[k];
        self.axis = k as i32;
        if ((self.c[k] - g.lo[k]) as u32) >= g.d[k] as u32 {
            return false;
        }
        self.skip(g)
    }

    #[inline]
    pub fn face(&self) -> usize {
        let k = self.axis.max(0) as usize;
        k * 2 + (self.st[k] > 0) as usize
    }
}

pub const K_SOLID: u8 = 0;
pub const K_WATER: u8 = 1;
pub const K_GLASS: u8 = 2;
pub const K_THIN: u8 = 3;
pub const K_AGENT: u8 = 4;

#[derive(Clone, Copy)]
pub struct Hit {
    pub t: f32,
    pub p: V3,
    pub f: usize,
    pub cell: [i32; 3],
    pub b: Block,
    pub tile: u16,
    pub uv: [f32; 2],
    pub tint: V3,
    pub glow: bool,
    pub kind: u8,
    pub alpha: f32,
}

pub const NORMALS: [V3; 6] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];

impl Hit {
    #[inline]
    pub fn n(&self) -> V3 {
        NORMALS[self.f]
    }
}

pub enum Ev {
    Hit(Hit),
    Exit(f32),
    Miss,
}

#[inline]
pub fn box_hit(o: V3, inv: V3, lo: V3, hi: V3, t0: f32, t1: f32) -> Option<(f32, usize)> {
    let mut tn = t0;
    let mut tf = t1;
    let mut f = 6;
    for k in 0..3 {
        let a = (lo[k] - o[k]) * inv[k];
        let b = (hi[k] - o[k]) * inv[k];
        let (n, x, face) = if a < b { (a, b, k * 2 + 1) } else { (b, a, k * 2) };
        if n > tn {
            tn = n;
            f = face;
        }
        tf = tf.min(x);
        if tn > tf {
            return None;
        }
    }
    if f == 6 {
        return None;
    }
    Some((tn, f))
}

#[inline]
fn inv3(d: V3) -> V3 {
    let i = |v: f32| if v.abs() > 1e-9 { 1.0 / v } else if v >= 0.0 { 1e30 } else { -1e30 };
    [i(d[0]), i(d[1]), i(d[2])]
}

pub struct Tracer<'a> {
    pub g: &'a Grid,
    pub tex: &'a Tex,
    pub agents: &'a [ABox],
    pub abox: Option<(V3, V3)>,
}

impl<'a> Tracer<'a> {
    #[inline]
    fn cube_hit(&self, w: &Walk, b: Block, kind: u8) -> Hit {
        let f = w.face();
        let p = madd(w.o, w.d, w.t);
        let c = w.c;
        let l = [p[0] - c[0] as f32, p[1] - c[1] as f32, p[2] - c[2] as f32];
        let (u, v) = face_uv(f, l);
        let mut tile = tile_for(b, f);
        if b == TURF && f != 2 && f != 3 && self.g.occ_at(c[0], c[1] + 1, c[2]) {
            tile = T_SOIL;
        }
        Hit { t: w.t, p, f, cell: c, b, tile, uv: [u, v], tint: [1.0; 3], glow: self.g.glow[b as usize] > 0, kind, alpha: 1.0 }
    }

    fn thin_hit(&self, w: &Walk, b: Block, shadow: bool) -> Option<Hit> {
        let mut bx = [SBox::default(); 8];
        let n = self.g.thin_boxes(w.c[0], w.c[1], w.c[2], b, &mut bx);
        let inv = inv3(w.d);
        let t1 = w.exit_t();
        let mut best: Option<Hit> = None;
        for sb in &bx[..n] {
            if shadow && sb.glow {
                continue;
            }
            if let Some((t, f)) = box_hit(w.o, inv, sb.lo, sb.hi, w.t - 1e-4, best.map(|h| h.t).unwrap_or(t1)) {
                let p = madd(w.o, w.d, t);
                let l = if sb.cell_uv {
                    [p[0] - w.c[0] as f32, p[1] - w.c[1] as f32, p[2] - w.c[2] as f32]
                } else {
                    let e = sub(sb.hi, sb.lo);
                    [(p[0] - sb.lo[0]) / e[0], (p[1] - sb.lo[1]) / e[1], (p[2] - sb.lo[2]) / e[2]]
                };
                let (u, v) = face_uv(f, l);
                best = Some(Hit { t, p, f, cell: w.c, b, tile: sb.tile, uv: [u, v], tint: [1.0; 3], glow: sb.glow, kind: K_THIN, alpha: 1.0 });
            }
        }
        best
    }

    pub fn agent_hit(&self, o: V3, d: V3, tmax: f32) -> Option<Hit> {
        let (lo, hi) = self.abox?;
        let inv = inv3(d);
        box_hit(o, inv, lo, hi, 0.0, tmax).or_else(|| {
            let inside = (0..3).all(|k| o[k] >= lo[k] && o[k] <= hi[k]);
            if inside {
                Some((0.0, 0))
            } else {
                None
            }
        })?;
        let mut best: Option<Hit> = None;
        for a in self.agents {
            let lim = best.map(|h| h.t).unwrap_or(tmax);
            if let Some((t, f)) = box_hit(o, inv, a.lo, a.hi, 1e-4, lim) {
                let p = madd(o, d, t);
                let e = sub(a.hi, a.lo);
                let l = [(p[0] - a.lo[0]) / e[0], (p[1] - a.lo[1]) / e[1], (p[2] - a.lo[2]) / e[2]];
                let (u, v) = face_uv(f, l);
                let c = [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32];
                best = Some(Hit { t, p, f, cell: c, b: AIR, tile: a.tiles[f], uv: [u, v], tint: a.tint, glow: a.glow, kind: K_AGENT, alpha: 1.0 });
            }
        }
        best
    }

    pub fn next(&self, w: &mut Walk, in_water: bool, stop_glass: bool) -> Ev {
        loop {
            let b = self.g.b[self.g.idx(w.c[0], w.c[1], w.c[2])];
            let cls = self.g.cls[b as usize];
            if in_water {
                if cls == C_WATER {
                    if w.d[1] > 0.0 && self.g.at(w.c[0], w.c[1] + 1, w.c[2]) != WATER {
                        let tp = (w.c[1] as f32 + WATER_TOP - w.o[1]) / w.d[1];
                        if tp < w.exit_t() {
                            return Ev::Exit(tp.max(w.t));
                        }
                    }
                } else if cls == C_AIR || cls == C_GLASS {
                    return Ev::Exit(w.t);
                }
            }
            if !(in_water && cls == C_WATER) {
                match cls {
                    C_SOLID => {
                        if w.axis >= 0 {
                            return Ev::Hit(self.cube_hit(w, b, K_SOLID));
                        }
                    }
                    C_LEAF => {
                        let h = self.cube_hit(w, b, K_SOLID);
                        if w.axis >= 0 && self.tex.sample(h.tile, h.uv[0], h.uv[1], 0)[3] >= 0.5 {
                            return Ev::Hit(h);
                        }
                    }
                    C_THIN => {
                        if let Some(h) = self.thin_hit(w, b, false) {
                            return Ev::Hit(h);
                        }
                    }
                    C_WATER => {
                        let top = if self.g.at(w.c[0], w.c[1] + 1, w.c[2]) == WATER { 1.0 } else { WATER_TOP };
                        let lo = [w.c[0] as f32, w.c[1] as f32, w.c[2] as f32];
                        let hi = [lo[0] + 1.0, lo[1] + top, lo[2] + 1.0];
                        if let Some((t, f)) = box_hit(w.o, inv3(w.d), lo, hi, w.t - 1e-4, w.exit_t() + 1e-4) {
                            let p = madd(w.o, w.d, t);
                            return Ev::Hit(Hit { t, p, f, cell: w.c, b, tile: tile_for(b, f), uv: [0.0; 2], tint: [1.0; 3], glow: false, kind: K_WATER, alpha: 1.0 });
                        }
                    }
                    C_GLASS => {
                        if stop_glass && w.axis >= 0 {
                            let mut h = self.cube_hit(w, b, K_GLASS);
                            let a = self.tex.sample(h.tile, h.uv[0], h.uv[1], 0)[3];
                            h.alpha = if b == GLASS { a } else { 0.55 + 0.3 * a };
                            return Ev::Hit(h);
                        }
                    }
                    _ => {}
                }
            }
            if !w.step(self.g) {
                return Ev::Miss;
            }
        }
    }

    pub fn shadow(&self, o: V3, d: V3, tmax: f32) -> f32 {
        if self.abox.is_some() && self.agent_hit(o, d, tmax).is_some() {
            return 0.0;
        }
        let mut tr = 1.0f32;
        let mut wet = 0.0f32;
        let mut w = match Walk::start(self.g, o, d, 0.0, tmax) {
            Some(w) => w,
            None => return 1.0,
        };
        loop {
            let b = self.g.b[self.g.idx(w.c[0], w.c[1], w.c[2])];
            match self.g.cls[b as usize] {
                C_SOLID => {
                    if w.axis >= 0 {
                        return 0.0;
                    }
                }
                C_LEAF => {
                    let h = self.cube_hit(&w, b, K_SOLID);
                    if self.tex.sample(h.tile, h.uv[0], h.uv[1], 0)[3] >= 0.5 {
                        return 0.0;
                    }
                }
                C_THIN => {
                    if self.thin_hit(&w, b, true).is_some() {
                        return 0.0;
                    }
                }
                C_GLASS => tr *= if b == GLASS { 0.85 } else { 0.6 },
                C_WATER => wet += w.exit_t() - w.t,
                _ => {}
            }
            if !w.step(self.g) {
                break;
            }
        }
        if wet > 0.0 {
            tr *= exp(-0.16 * wet);
        }
        tr
    }
}
