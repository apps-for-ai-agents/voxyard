use crate::mathx::*;
use crate::trace::*;
use voxyard_core::block::*;
use voxyard_core::terrain::{self, SEA};
use voxyard_core::texture::TILE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Time {
    Noon,
    Golden,
    Night,
}

impl Time {
    pub fn parse(s: &str) -> Option<Time> {
        match s.trim().to_ascii_lowercase().as_str() {
            "noon" | "day" => Some(Time::Noon),
            "golden" | "sunset" | "evening" => Some(Time::Golden),
            "night" => Some(Time::Night),
            _ => None,
        }
    }
}

pub struct Look {
    pub sun: V3,
    pub sun_col: V3,
    pub zenith: V3,
    pub horizon: V3,
    pub glow: V3,
    pub amb_up: V3,
    pub amb_down: V3,
    pub torch: V3,
    pub fog: f32,
    pub exposure: f32,
    pub clouds: f32,
    pub stars: bool,
    pub bg_top: [u8; 3],
    pub bg_bot: [u8; 3],
    pub water: V3,
    pub disk: f32,
}

pub fn look(time: Time, sun_yaw: f32) -> Look {
    let dir = |el: f32| {
        let (a, e) = (rad(sun_yaw), rad(el));
        [cos(e) * sin(a), sin(e), cos(e) * cos(a)]
    };
    match time {
        Time::Noon => Look {
            sun: dir(50.0),
            sun_col: mul([1.0, 0.91, 0.76], 1.25),
            zenith: [0.09, 0.25, 0.95],
            horizon: [0.52, 0.68, 0.95],
            glow: [1.0, 0.85, 0.62],
            amb_up: [0.19, 0.26, 0.42],
            amb_down: [0.10, 0.09, 0.06],
            torch: mul([1.0, 0.58, 0.26], 0.9),
            fog: 0.0021,
            exposure: 1.0,
            clouds: 0.5,
            stars: false,
            bg_top: [146, 186, 228],
            bg_bot: [233, 238, 243],
            water: [0.010, 0.040, 0.060],
            disk: 40.0,
        },
        Time::Golden => Look {
            sun: dir(10.0),
            sun_col: mul([1.0, 0.56, 0.26], 1.7),
            zenith: [0.16, 0.22, 0.62],
            horizon: [1.0, 0.60, 0.36],
            glow: [1.0, 0.50, 0.20],
            amb_up: [0.17, 0.17, 0.27],
            amb_down: [0.12, 0.07, 0.04],
            torch: mul([1.0, 0.56, 0.24], 1.1),
            fog: 0.0028,
            exposure: 1.05,
            clouds: 0.5,
            stars: false,
            bg_top: [150, 146, 190],
            bg_bot: [248, 214, 182],
            water: [0.012, 0.026, 0.045],
            disk: 30.0,
        },
        Time::Night => Look {
            sun: dir(38.0),
            sun_col: mul([0.40, 0.50, 0.85], 0.10),
            zenith: [0.003, 0.006, 0.020],
            horizon: [0.012, 0.020, 0.042],
            glow: [0.10, 0.13, 0.22],
            amb_up: [0.016, 0.024, 0.050],
            amb_down: [0.005, 0.006, 0.010],
            torch: mul([1.0, 0.56, 0.24], 1.5),
            fog: 0.0025,
            exposure: 2.6,
            clouds: 0.62,
            stars: true,
            bg_top: [16, 22, 44],
            bg_bot: [40, 48, 74],
            water: [0.002, 0.006, 0.010],
            disk: 4.0,
        },
    }
}

#[inline]
fn powi(x: f32, n: u32) -> f32 {
    let mut r = 1.0;
    let mut b = x;
    let mut e = n;
    while e > 0 {
        if e & 1 == 1 {
            r *= b;
        }
        b *= b;
        e >>= 1;
    }
    r
}

const AO_CURVE: [f32; 4] = [0.40, 0.60, 0.80, 1.0];

pub struct Ctx<'a> {
    pub tr: Tracer<'a>,
    pub lk: Look,
    pub sun_t1: V3,
    pub sun_t2: V3,
    pub sun_r: f32,
    pub diorama: bool,
    pub bg_top: V3,
    pub bg_bot: V3,
    pub pix: f32,
    pub persp: bool,
    pub cloud_y: f32,
    pub fog_on: bool,
    pub ao_rays: u32,
    pub slab_h: f32,
}

impl<'a> Ctx<'a> {
    pub fn new(tr: Tracer<'a>, lk: Look, diorama: bool, pix: f32, persp: bool, bg: (V3, V3), ao_rays: u32) -> Ctx<'a> {
        let s = lk.sun;
        let a = if s[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let t1 = norm(cross(s, a));
        let t2 = cross(s, t1);
        Ctx { tr, lk, sun_t1: t1, sun_t2: t2, sun_r: 0.022, diorama, bg_top: bg.0, bg_bot: bg.1, pix, persp, cloud_y: 192.0, fog_on: !diorama, ao_rays, slab_h: 0.0 }
    }

    #[inline]
    fn sun_dir(&self, rng: u32) -> V3 {
        let r = self.sun_r * unit(hash(rng, 11, 0)).sqrt();
        let a = TAU * unit(hash(rng, 12, 0));
        norm(madd(madd(self.lk.sun, self.sun_t1, r * cos(a)), self.sun_t2, r * sin(a)))
    }

    pub fn sky(&self, d: V3, oy: f32, clouds: bool) -> V3 {
        let lk = &self.lk;
        let y = d[1];
        let h = y.max(0.0);
        let k = 1.0 - h;
        let mut c = mix(lk.horizon, lk.zenith, 1.0 - k * k * k);
        if y < 0.0 {
            c = mul(lk.horizon, 1.0 - 0.25 * smooth(0.0, 0.35, -y));
        }
        let cs = dot(d, lk.sun);
        let g = cs.max(0.0);
        let band = powi(1.0 - h, 6);
        let mie = 0.22 * powi(g, 6) + 0.8 * powi(g, 48) + 0.45 * powi(g, 3) * band;
        c = madd(c, lk.glow, mie);
        if cs > 0.9997 {
            c = madd(c, lk.sun_col, lk.disk * smooth(0.9997, 0.99985, cs));
        }
        if lk.stars && y > 0.0 {
            let q = 260.0;
            let (a, b, e) = ((d[0] * q).floor() as i32, (d[1] * q).floor() as i32, (d[2] * q).floor() as i32);
            let hh = hash(a as u32, b as u32, e as u32 ^ 0x51a7);
            if hh % 1000 < 4 {
                c = add(c, mul([0.8, 0.85, 1.0], (0.15 + 0.6 * unit(hash(hh, 3, 3))) * smooth(0.0, 0.2, y)));
            }
        }
        if clouds && y > 0.015 && lk.clouds > 0.0 {
            let t = (self.cloud_y - oy) / y;
            if t > 0.0 {
                let px = d[0] * t;
                let pz = d[2] * t;
                let sc = 1.0 / 150.0;
                let n = fbm(px * sc, pz * sc, 5, 913);
                let cov = lk.clouds;
                let dens = smooth(cov, cov + 0.13, n);
                if dens > 0.0 {
                    let n2 = fbm((px + lk.sun[0] * 30.0) * sc, (pz + lk.sun[2] * 30.0) * sc, 4, 913);
                    let lit = clamp01(0.62 + (n - n2) * 3.5);
                    let bright = add(mul(lk.sun_col, 0.95 * (0.4 + 0.6 * lk.sun[1].max(0.0).sqrt())), mul(lk.amb_up, 1.3));
                    let dark = add(mul(lk.amb_up, 1.5), mul(lk.horizon, 0.25));
                    let mut cc = mix(dark, bright, lit);
                    cc = madd(cc, lk.glow, 0.5 * powi(g, 8));
                    let fade = smooth(0.015, 0.16, y) * exp(-t / 5000.0);
                    c = mix(c, cc, dens * fade * 0.94);
                }
            }
        }
        c
    }

    fn fog_col(&self, d: V3) -> V3 {
        let lk = &self.lk;
        let g = dot(norm([d[0], d[1].max(0.0) * 0.3, d[2]]), lk.sun).max(0.0);
        let base = mix(lk.horizon, lk.zenith, 0.12);
        madd(base, lk.glow, 0.45 * powi(g, 4) + 0.35 * powi(g, 24))
    }

    #[inline]
    pub fn fog(&self, c: V3, t: f32, d: V3, o: V3) -> V3 {
        if !self.fog_on || !(t < 1e8) {
            return c;
        }
        let y = o[1] + d[1] * t * 0.5;
        let dens = self.lk.fog * (1.0 + 1.6 * exp(-(y - SEA as f32 - 6.0).max(0.0) / 10.0));
        let f = 1.0 - exp(-t * dens);
        mix(c, self.fog_col(d), f)
    }

    pub fn backdrop(&self, by: f32) -> V3 {
        mix(self.bg_top, self.bg_bot, smooth(0.0, 1.0, by))
    }

    pub fn background(&self, o: V3, d: V3, by: f32, depth: u32) -> V3 {
        if !self.diorama || depth > 0 {
            return self.sky(d, o[1], true);
        }
        let g = self.tr.g;
        let bg = self.backdrop(by);
        if d[1] >= -1e-4 {
            return bg;
        }
        let y0 = g.lo[1] as f32;
        let t = (y0 - o[1]) / d[1];
        if t <= 0.0 {
            return bg;
        }
        let p = madd(o, d, t);
        let x0 = g.lo[0] as f32;
        let x1 = (g.lo[0] + g.d[0]) as f32;
        let z0 = g.lo[2] as f32;
        let z1 = (g.lo[2] + g.d[2]) as f32;
        let dx = (x0 - p[0]).max(p[0] - x1).max(0.0);
        let dz = (z0 - p[2]).max(p[2] - z1).max(0.0);
        let dist = (dx * dx + dz * dz).sqrt();
        let r = (g.d[0].max(g.d[2])) as f32;
        let sun = self.lk.sun;
        let mut vis = 1.0;
        if sun[1] > 0.05 {
            let (ax, az) = (sun[0] / sun[1], sun[2] / sun[1]);
            let mut dmin = f32::MAX;
            for i in 0..=10 {
                let s = self.slab_h * i as f32 / 10.0;
                let (qx, qz) = (p[0] + ax * s, p[2] + az * s);
                let ex = (x0 - qx).max(qx - x1).max(0.0);
                let ez = (z0 - qz).max(qz - z1).max(0.0);
                dmin = dmin.min((ex * ex + ez * ez).sqrt());
            }
            vis = smooth(-1.0, 3.5, dmin);
        }
        let contact = 1.0 - 0.45 * exp(-dist * 0.7);
        let mut k = (0.6 + 0.4 * vis) * contact;
        k = k + (1.0 - k) * smooth(0.6 * r, 2.5 * r, dist);
        mul(bg, k)
    }

    #[inline]
    fn lod(&self, h: &Hit, d: V3) -> usize {
        let fp = if self.persp { self.pix * h.t } else { self.pix };
        let c = dot(h.n(), d).abs().max(0.22);
        let texels = fp * TILE as f32 / c;
        if texels <= 1.0 {
            0
        } else {
            log2(texels) as usize
        }
    }

    #[inline]
    pub fn albedo(&self, h: &Hit, d: V3) -> V3 {
        let s = self.tr.tex.sample(h.tile, h.uv[0], h.uv[1], self.lod(h, d));
        let mut a = mulv([s[0], s[1], s[2]], h.tint);
        if h.kind == K_SOLID && has(h.b, NATURAL) {
            let v = terrain::hash3(0x5eed, h.cell[0], h.cell[1], h.cell[2], 77);
            a = mul(a, 1.0 + ((v % 7) as f32 - 3.0) * 0.011);
        }
        a
    }

    fn smooth_light(&self, h: &Hit) -> (f32, f32, f32) {
        let g = self.tr.g;
        if h.kind != K_SOLID && h.kind != K_GLASS {
            let c = if h.kind == K_AGENT {
                let n = h.n();
                let q = madd(h.p, n, 0.3);
                [q[0].floor() as i32, q[1].floor() as i32, q[2].floor() as i32]
            } else {
                h.cell
            };
            let (s, b) = g.light(c[0], c[1], c[2]);
            return (s, b, 1.0);
        }
        let ax = h.f / 2;
        let n = NORMALS[h.f];
        let fcell = [h.cell[0] + n[0] as i32, h.cell[1] + n[1] as i32, h.cell[2] + n[2] as i32];
        let (ta, tb) = match ax {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        let u = clamp01(h.p[ta] - h.cell[ta] as f32);
        let v = clamp01(h.p[tb] - h.cell[tb] as f32);
        let (fs, fb) = g.light(fcell[0], fcell[1], fcell[2]);
        let mut sky = 0.0;
        let mut blk = 0.0;
        let mut ao = 0.0;
        for (su, sv) in [(-1i32, -1i32), (1, -1), (-1, 1), (1, 1)] {
            let w = (if su < 0 { 1.0 - u } else { u }) * (if sv < 0 { 1.0 - v } else { v });
            let mut c1 = fcell;
            c1[ta] += su;
            let mut c2 = fcell;
            c2[tb] += sv;
            let mut c3 = c1;
            c3[tb] += sv;
            let s1 = g.occ_at(c1[0], c1[1], c1[2]);
            let s2 = g.occ_at(c2[0], c2[1], c2[2]);
            let s3 = g.occ_at(c3[0], c3[1], c3[2]);
            let lvl = if s1 && s2 { 0 } else { 3 - s1 as usize - s2 as usize - s3 as usize };
            let mut ls = fs;
            let mut lb = fb;
            let mut cnt = 1.0;
            if !s1 {
                let (a, b) = g.light(c1[0], c1[1], c1[2]);
                ls += a;
                lb += b;
                cnt += 1.0;
            }
            if !s2 {
                let (a, b) = g.light(c2[0], c2[1], c2[2]);
                ls += a;
                lb += b;
                cnt += 1.0;
            }
            if !s3 && !(s1 && s2) {
                let (a, b) = g.light(c3[0], c3[1], c3[2]);
                ls += a;
                lb += b;
                cnt += 1.0;
            }
            sky += w * ls / cnt;
            blk += w * lb / cnt;
            ao += w * AO_CURVE[lvl];
        }
        (sky, blk, ao)
    }

    fn sky_vis(&self, h: &Hit, rng: u32) -> f32 {
        if self.ao_rays == 0 {
            return 1.0;
        }
        let n = h.n();
        let a = if n[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let t1 = norm(cross(n, a));
        let t2 = cross(n, t1);
        let o = madd(h.p, n, 2e-3);
        let mut acc = 0.0;
        for i in 0..self.ao_rays {
            let u1 = unit(hash(rng, 40 + i, 1));
            let u2 = unit(hash(rng, 40 + i, 2));
            let r = u1.sqrt();
            let ph = TAU * u2;
            let z = (1.0 - u1).max(0.0).sqrt();
            let dir = add(add(mul(t1, r * cos(ph)), mul(t2, r * sin(ph))), mul(n, z));
            let s = self.tr.shadow(o, dir, 4.0);
            acc += 0.35 + 0.65 * s;
        }
        acc / self.ao_rays as f32
    }

    pub fn surface(&self, h: &Hit, d: V3, rng: u32) -> V3 {
        let a = self.albedo(h, d);
        if h.glow {
            let k = if h.kind == K_THIN { 7.0 } else { 3.2 };
            return mul(a, k);
        }
        let n = h.n();
        let lk = &self.lk;
        let ndl = dot(n, lk.sun);
        let mut direct = 0.0;
        if ndl > 0.0 && lk.sun[1] > -0.05 {
            let sd = self.sun_dir(rng);
            let vis = self.tr.shadow(madd(h.p, n, 2e-3), sd, 1e9);
            direct = ndl * vis;
        }
        let (sky, blk, ao) = self.smooth_light(h);
        let s = sky / 15.0;
        let skyf = s / (4.0 - 3.0 * s) * 0.96 + 0.04;
        let b = blk / 15.0;
        let blkf = b * b * (0.35 + 0.65 * b);
        let hemi = mix(lk.amb_down, lk.amb_up, 0.5 + 0.5 * n[1]);
        let side = 1.0 - n[1].abs();
        let sun_side = 0.12 * side * dot([n[0], 0.0, n[2]], [lk.sun[0], 0.0, lk.sun[2]]).max(0.0);
        let vis = self.sky_vis(h, rng);
        let amb = mul(add(hemi, mul(lk.sun_col, sun_side * 0.25)), skyf * ao * vis);
        let torch = mul(lk.torch, blkf * (0.45 + 0.55 * ao));
        let light = add(add(mul(lk.sun_col, direct), amb), torch);
        mulv(a, light)
    }

    fn wave_normal(&self, p: V3) -> V3 {
        let h = |x: f32, z: f32| vnoise(x * 0.55 + z * 0.21, z * 0.62 - x * 0.18, 71) * 0.6 + vnoise(x * 1.7 - z * 0.4, z * 1.4 + x * 0.5, 72) * 0.3 + vnoise(x * 4.1, z * 3.7, 73) * 0.12;
        let e = 0.08;
        let dx = (h(p[0] + e, p[2]) - h(p[0] - e, p[2])) / (2.0 * e);
        let dz = (h(p[0], p[2] + e) - h(p[0], p[2] - e)) / (2.0 * e);
        let amp = 0.16;
        norm([-dx * amp, 1.0, -dz * amp])
    }

    fn reflect_trace(&self, o: V3, d: V3, rng: u32) -> V3 {
        let ag = self.tr.agent_hit(o, d, 1e9);
        let tend = ag.map(|h| h.t).unwrap_or(1e9);
        if let Some(mut w) = Walk::start(self.tr.g, o, d, 0.0, tend) {
            match self.tr.next(&mut w, false, false) {
                Ev::Hit(h) if h.kind == K_WATER => {
                    let c = add(self.lk.water, mul(self.sky([d[0], -d[1], d[2]], o[1], false), 0.08));
                    return self.fog(c, h.t, d, o);
                }
                Ev::Hit(h) => return self.fog(self.surface(&h, d, rng), h.t, d, o),
                _ => {}
            }
        }
        if let Some(h) = ag {
            return self.fog(self.surface(&h, d, rng), h.t, d, o);
        }
        self.sky(d, o[1], true)
    }

    fn underwater(&self, o: V3, d: V3, rng: u32, depth: u32, by: f32) -> (V3, f32) {
        let mut w = match Walk::start(self.tr.g, o, d, 0.0, 1e9) {
            Some(w) => w,
            None => return (self.background(o, d, by, depth + 1), 24.0),
        };
        match self.tr.next(&mut w, true, false) {
            Ev::Hit(h) => (self.surface(&h, d, rng), h.t),
            Ev::Exit(t) => {
                if depth < 2 {
                    let (c, _) = self.radiance(madd(o, d, t + 2e-3), d, rng, depth + 1, by);
                    (c, t)
                } else {
                    (self.sky(d, o[1], false), t)
                }
            }
            Ev::Miss => (self.background(o, d, by, depth + 1), 24.0),
        }
    }

    fn water(&self, h: &Hit, d: V3, rng: u32, depth: u32, by: f32) -> V3 {
        let lk = &self.lk;
        let top = h.f == 2;
        let n = if top { self.wave_normal(h.p) } else { h.n() };
        let cosi = (-dot(d, n)).clamp(0.0, 1.0);
        let fr = 0.02 + 0.98 * powi(1.0 - cosi, 5);
        let mut r = madd(d, n, 2.0 * cosi);
        if top && r[1] < 0.03 {
            r[1] = 0.03;
            r = norm(r);
        }
        let ro = madd(h.p, h.n(), 3e-3);
        let refl = if depth < 1 { self.reflect_trace(ro, r, hash(rng, 91, 0)) } else { self.sky(r, ro[1], true) };
        let eta = 1.0 / 1.33;
        let k = 1.0 - eta * eta * (1.0 - cosi * cosi);
        let td = if k > 0.0 { norm(madd(mul(d, eta), n, eta * cosi - k.sqrt())) } else { d };
        let (under, dist) = self.underwater(madd(h.p, h.n(), -3e-3), td, hash(rng, 92, 0), depth, by);
        let sig = [0.50, 0.16, 0.10];
        let tt = [exp(-sig[0] * dist), exp(-sig[1] * dist), exp(-sig[2] * dist)];
        let lit = 0.25 + 0.75 * lk.sun[1].max(0.0);
        let body = [under[0] * tt[0] + lk.water[0] * lit * (1.0 - tt[0]), under[1] * tt[1] + lk.water[1] * lit * (1.0 - tt[1]), under[2] * tt[2] + lk.water[2] * lit * (1.0 - tt[2])];
        let mut c = add(mul(body, 1.0 - fr), mul(refl, fr));
        let sd = dot(r, lk.sun);
        if top && sd > 0.97 {
            let vis = self.tr.shadow(ro, lk.sun, 1e9);
            c = madd(c, lk.sun_col, (powi(sd.max(0.0), 900) * 18.0 + powi(sd.max(0.0), 120) * 0.6) * vis);
        }
        c
    }

    pub fn radiance(&self, o: V3, d: V3, rng: u32, depth: u32, by: f32) -> (V3, f32) {
        let ag = self.tr.agent_hit(o, d, 1e9);
        let tend = ag.map(|h| h.t).unwrap_or(1e9);
        let mut acc = [0f32; 3];
        let mut thr = [1f32; 3];
        if let Some(mut w) = Walk::start(self.tr.g, o, d, 0.0, tend) {
            loop {
                match self.tr.next(&mut w, false, true) {
                    Ev::Hit(h) if h.kind == K_GLASS => {
                        let a = h.alpha;
                        let s = self.surface(&h, d, rng);
                        let n = h.n();
                        let cosi = (-dot(d, n)).clamp(0.0, 1.0);
                        let fr = 0.04 + 0.5 * powi(1.0 - cosi, 5);
                        let r = madd(d, n, 2.0 * cosi);
                        let sk = self.sky(r, h.p[1], false);
                        let c = add(mul(s, a), mul(sk, fr * (1.0 - a)));
                        acc = add(acc, mulv(thr, self.fog(c, h.t, d, o)));
                        thr = mul(mulv(thr, [0.90, 0.95, 0.96]), (1.0 - a) * (1.0 - fr));
                        if !w.step(self.tr.g) {
                            break;
                        }
                    }
                    Ev::Hit(h) if h.kind == K_WATER => {
                        let c = self.water(&h, d, rng, depth, by);
                        return (add(acc, mulv(thr, self.fog(c, h.t, d, o))), h.t);
                    }
                    Ev::Hit(h) => {
                        let c = self.surface(&h, d, rng);
                        return (add(acc, mulv(thr, self.fog(c, h.t, d, o))), h.t);
                    }
                    _ => break,
                }
            }
        }
        if let Some(h) = ag {
            let c = self.surface(&h, d, rng);
            return (add(acc, mulv(thr, self.fog(c, h.t, d, o))), h.t);
        }
        (add(acc, mulv(thr, self.background(o, d, by, depth))), f32::INFINITY)
    }
}
