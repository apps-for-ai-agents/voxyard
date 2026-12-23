mod font;
mod mathx;
mod overlay;
mod png;
mod post;
mod scene;
mod shade;
mod trace;

pub use png::encode_png;
pub use shade::Time;
pub use voxyard_core::mesh::auto_region;

use mathx::*;
use overlay::Target;
use post::aces;
use scene::{agent_boxes, threads_for, ABox, Grid, Spec, Tex};
use voxyard_core::mesh;
use voxyard_core::terrain::{self, HEIGHT, SEA};
use voxyard_core::World;

#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub pos: [i32; 3],
    pub color: [u8; 3],
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Banner {
    pub text: String,
    pub color: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Diorama,
    Landscape,
}

impl View {
    pub fn parse(s: &str) -> Option<View> {
        match s.trim().to_ascii_lowercase().as_str() {
            "diorama" | "iso" | "build" => Some(View::Diorama),
            "landscape" | "world" | "scenic" => Some(View::Landscape),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Fast,
    High,
}

impl Quality {
    pub fn parse(s: &str) -> Option<Quality> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fast" | "draft" | "default" => Some(Quality::Fast),
            "high" | "hq" | "best" => Some(Quality::High),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RenderOpts {
    pub lo: [i32; 3],
    pub hi: [i32; 3],
    pub width: u32,
    pub height: u32,
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub perspective: bool,
    pub markers: Vec<Marker>,
    pub banner: Option<Banner>,
    pub agents: bool,
    pub fit_region: bool,
    pub center: Option<[f32; 3]>,
    pub scale: Option<f32>,
    pub eye: Option<[f32; 3]>,
    pub look: Option<[f32; 3]>,
    pub fov_deg: f32,
    pub view: View,
    pub time: Time,
    pub quality: Quality,
    pub samples: u32,
    pub threads: usize,
    pub sun_yaw: Option<f32>,
}

impl Default for RenderOpts {
    fn default() -> Self {
        RenderOpts {
            lo: [0; 3],
            hi: [0; 3],
            width: 960,
            height: 720,
            yaw_deg: 45.0,
            pitch_deg: 30.0,
            perspective: false,
            markers: Vec::new(),
            banner: None,
            agents: true,
            fit_region: false,
            center: None,
            scale: None,
            eye: None,
            look: None,
            fov_deg: 50.0,
            view: View::Diorama,
            time: Time::Noon,
            quality: Quality::Fast,
            samples: 0,
            threads: 0,
            sun_yaw: None,
        }
    }
}

pub const SSAA: usize = 2;
pub const AUTO_MARGIN: i32 = 10;

pub fn resolve_region(world: &World, opts: &RenderOpts) -> ([i32; 3], [i32; 3]) {
    if opts.lo == opts.hi {
        auto_region(world, AUTO_MARGIN)
    } else {
        mesh::normalize_region(opts.lo, opts.hi)
    }
}

pub fn render_png(world: &World, opts: &RenderOpts) -> Vec<u8> {
    let img = render_rgba(world, opts);
    encode_png(opts.width.max(1), opts.height.max(1), &img)
}

#[derive(Clone, Copy)]
pub(crate) struct Cam {
    eye: V3,
    r: V3,
    u: V3,
    f: V3,
    persp: bool,
    s: f32,
    ox: f32,
    oy: f32,
}

impl Cam {
    fn new(center: V3, radius: f32, yaw_deg: f32, pitch_deg: f32, persp: bool) -> Cam {
        let yaw = rad(yaw_deg);
        let pitch = rad(pitch_deg.clamp(-89.0, 89.0));
        let d = [cos(pitch) * sin(yaw), sin(pitch), cos(pitch) * cos(yaw)];
        let f = [-d[0], -d[1], -d[2]];
        let r = [cos(yaw), 0.0, -sin(yaw)];
        let u = cross(r, f);
        let dist = if persp { radius * 2.4 } else { radius * 3.0 + 16.0 };
        Cam { eye: madd(center, d, dist), r, u, f, persp, s: 1.0, ox: 0.0, oy: 0.0 }
    }

    fn look(eye: V3, target: V3, fov_deg: f32, w: f32, h: f32) -> Cam {
        let f0 = sub(target, eye);
        let f = if len(f0) > 1e-6 { norm(f0) } else { [0.0, 0.0, -1.0] };
        let r0 = [-f[2], 0.0, f[0]];
        let r = if len(r0) > 1e-6 { norm(r0) } else { [1.0, 0.0, 0.0] };
        let u = cross(r, f);
        let half = rad(fov_deg.clamp(5.0, 150.0) * 0.5);
        let s = h * 0.5 * cos(half) / sin(half);
        Cam { eye, r, u, f, persp: true, s, ox: w * 0.5, oy: h * 0.5 }
    }

    #[inline]
    fn plane(&self, p: V3) -> (f32, f32, f32) {
        let rel = sub(p, self.eye);
        let x = dot(rel, self.r);
        let y = dot(rel, self.u);
        let z = dot(rel, self.f);
        if self.persp {
            let iz = 1.0 / z.max(1e-3);
            (x * iz, y * iz, z)
        } else {
            (x, y, z)
        }
    }

    #[inline]
    pub(crate) fn proj(&self, p: V3) -> [f32; 4] {
        let (x, y, z) = self.plane(p);
        let key = if self.persp { 1.0 / z.max(1e-3) } else { -z };
        let q = if self.persp { 1.0 / z.max(1e-3) } else { 1.0 };
        [self.ox + x * self.s, self.oy - y * self.s, key, q]
    }

    #[inline]
    fn key(&self, p: V3) -> f32 {
        let z = dot(sub(p, self.eye), self.f);
        if self.persp {
            1.0 / z.max(1e-3)
        } else {
            -z
        }
    }

    #[inline]
    fn ray(&self, sx: f32, sy: f32) -> (V3, V3) {
        let x = (sx - self.ox) / self.s;
        let y = (self.oy - sy) / self.s;
        if self.persp {
            (self.eye, norm(madd(madd(self.f, self.r, x), self.u, y)))
        } else {
            (madd(madd(self.eye, self.r, x), self.u, y), self.f)
        }
    }

    fn fit(&mut self, pts: &[V3], w: f32, h: f32, top: f32, bottom: f32) {
        let mut mn = [f32::MAX; 2];
        let mut mx = [f32::MIN; 2];
        for &p in pts {
            let (x, y, _) = self.plane(p);
            mn[0] = mn[0].min(x);
            mn[1] = mn[1].min(y);
            mx[0] = mx[0].max(x);
            mx[1] = mx[1].max(y);
        }
        if mn[0] > mx[0] {
            mn = [-1.0, -1.0];
            mx = [1.0, 1.0];
        }
        let margin = 0.06 * w.min(h);
        let aw = (w - 2.0 * margin).max(8.0);
        let ah = (h - top - bottom - 2.0 * margin).max(8.0);
        let sw = (mx[0] - mn[0]).max(1e-4);
        let sh = (mx[1] - mn[1]).max(1e-4);
        self.s = (aw / sw).min(ah / sh);
        self.ox = w * 0.5 - (mn[0] + mx[0]) * 0.5 * self.s;
        self.oy = top + margin + ah * 0.5 + (mn[1] + mx[1]) * 0.5 * self.s;
    }

    pub(crate) fn depth_of(&self, key: f32) -> f32 {
        if self.persp {
            1.0 / key
        } else {
            -key
        }
    }

    pub(crate) fn facing(&self, n: V3, at: V3) -> bool {
        if self.persp {
            dot(n, sub(self.eye, at)) > 0.0
        } else {
            -dot(n, self.f) > 0.0
        }
    }
}

fn banner_reserve(w: usize, opts: &RenderOpts) -> f32 {
    match &opts.banner {
        None => 0.0,
        Some(b) if opts.fit_region => overlay::banner_height(w, &Banner { text: String::new(), color: b.color }) as f32,
        Some(b) => overlay::banner_height(w, b) as f32,
    }
}

fn frame(opts: &RenderOpts, lo: [i32; 3], hi: [i32; 3], content: &[V3], sw: usize, sh: usize) -> Cam {
    let (wf, hf) = (sw as f32, sh as f32);
    let ss = SSAA as f32;
    let mut cmin = [f32::MAX; 3];
    let mut cmax = [f32::MIN; 3];
    for p in content {
        for k in 0..3 {
            cmin[k] = cmin[k].min(p[k]);
            cmax[k] = cmax[k].max(p[k]);
        }
    }
    let rlo = [lo[0] as f32, lo[1] as f32, lo[2] as f32];
    let rhi = [hi[0] as f32 + 1.0, hi[1] as f32 + 1.0, hi[2] as f32 + 1.0];
    if cmin[0] > cmax[0] {
        cmin = rlo;
        cmax = rhi;
    }
    let (bmin, bmax) = if opts.fit_region { (rlo, rhi) } else { (cmin, cmax) };
    let center = mul(add(bmin, bmax), 0.5);
    let ext = sub(bmax, bmin);
    let radius = (len(ext) * 0.5).max(1.0);
    if let Some(eye) = opts.eye {
        return Cam::look(eye, opts.look.unwrap_or(center), opts.fov_deg, wf, hf);
    }
    let mut cam = Cam::new(center, radius, opts.yaw_deg, opts.pitch_deg, opts.perspective);
    let label_room = if !opts.fit_region && opts.markers.iter().any(|m| m.label.is_some()) { 36.0 } else { 0.0 };
    let bottom = banner_reserve(sw / SSAA, opts);
    if opts.fit_region {
        let rxz = ((ext[0] * ext[0] + ext[2] * ext[2]).sqrt() * 0.5).max(0.5);
        let mut ring = Vec::with_capacity(128);
        for i in 0..64 {
            let a = i as f32 * (TAU / 64.0);
            for y in [bmin[1], bmax[1]] {
                ring.push([center[0] + rxz * cos(a), y, center[2] + rxz * sin(a)]);
            }
        }
        cam.fit(&ring, wf, hf, 0.0, bottom * ss);
    } else {
        cam.fit(content, wf, hf, label_room * ss, bottom * ss);
    }
    if !cam.persp && (opts.center.is_some() || opts.scale.is_some()) {
        let c = opts.center.unwrap_or(center);
        let s = opts.scale.map(|v| v.max(0.01) * ss).unwrap_or(cam.s);
        cam = Cam::new(c, len(sub(c, center)) + radius, opts.yaw_deg, opts.pitch_deg, false);
        cam.s = s;
        cam.ox = wf * 0.5;
        cam.oy = hf * 0.5;
    }
    cam
}

fn landscape_cam(world: &World, opts: &RenderOpts, lo: [i32; 3], hi: [i32; 3], sw: usize, sh: usize) -> Cam {
    let (wf, hf) = (sw as f32, sh as f32);
    let rlo = [lo[0] as f32, lo[1] as f32, lo[2] as f32];
    let rhi = [hi[0] as f32 + 1.0, hi[1] as f32 + 1.0, hi[2] as f32 + 1.0];
    let (blo, bhi) = match world.placed_bounds() {
        Some((a, b)) if !opts.fit_region => ([a[0] as f32, a[1] as f32, a[2] as f32], [b[0] as f32 + 1.0, b[1] as f32 + 1.0, b[2] as f32 + 1.0]),
        _ => (rlo, rhi),
    };
    let target = opts.look.unwrap_or([(blo[0] + bhi[0]) * 0.5, blo[1] + (bhi[1] - blo[1]) * 0.4, (blo[2] + bhi[2]) * 0.5]);
    if let Some(eye) = opts.eye {
        return Cam::look(eye, target, opts.fov_deg, wf, hf);
    }
    let size = len(sub(bhi, blo)).max(8.0);
    let dist = (size * 1.45 + 10.0).clamp(18.0, 180.0);
    let yaw = rad(opts.yaw_deg);
    let pitch = rad(opts.pitch_deg.clamp(-60.0, 85.0));
    let d = [cos(pitch) * sin(yaw), sin(pitch), cos(pitch) * cos(yaw)];
    let mut eye = madd(target, d, dist);
    let ground = match world.flat {
        Some(g) => g,
        None => terrain::height_at(world.seed, eye[0].floor() as i32, eye[2].floor() as i32).max(SEA),
    } as f32;
    eye[1] = eye[1].max(ground + 3.0);
    Cam::look(eye, target, opts.fov_deg, wf, hf)
}

fn diorama_points(g: &Grid, agents: &[ABox], markers: &[Marker]) -> Vec<V3> {
    let mut pts = Vec::new();
    for lz in 0..g.d[2] {
        for lx in 0..g.d[0] {
            let (x, z) = (g.lo[0] + lx, g.lo[2] + lz);
            let mut y = g.lo[1] + g.d[1] - 1;
            while y >= g.lo[1] && g.at(x, y, z) == 0 {
                y -= 1;
            }
            if y < g.lo[1] {
                continue;
            }
            let edge = lx == 0 || lz == 0 || lx == g.d[0] - 1 || lz == g.d[2] - 1;
            for (dx, dz) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                pts.push([x as f32 + dx, y as f32 + 1.0, z as f32 + dz]);
                if edge {
                    pts.push([x as f32 + dx, g.lo[1] as f32, z as f32 + dz]);
                }
            }
        }
    }
    for a in agents {
        pts.push(a.lo);
        pts.push(a.hi);
    }
    for mk in markers {
        for i in 0..8 {
            pts.push([mk.pos[0] as f32 + (i & 1) as f32, mk.pos[1] as f32 + ((i >> 1) & 1) as f32, mk.pos[2] as f32 + ((i >> 2) & 1) as f32]);
        }
    }
    pts
}

fn slab_height(g: &Grid) -> f32 {
    let mut sum = 0.0;
    let mut n = 0.0;
    for lz in 0..g.d[2] {
        for lx in 0..g.d[0] {
            let t = g.top[(lz * g.d[0] + lx) as usize] as i32;
            if t >= g.lo[1] {
                sum += (t - g.lo[1] + 1) as f32;
                n += 1.0;
            }
        }
    }
    if n > 0.0 {
        sum / n
    } else {
        0.0
    }
}

fn edit_box(world: &World) -> Option<([i32; 3], [i32; 3])> {
    world.edit_bounds().map(|(a, b)| ([a[0] - 2, a[1], a[2] - 2], [b[0] + 2, b[1], b[2] + 2]))
}

struct Setup {
    grid: Grid,
    cam: Cam,
    agents: Vec<ABox>,
    landscape: bool,
}

fn setup(world: &World, opts: &RenderOpts, tex: &Tex, sw: usize, sh: usize, threads: usize) -> Setup {
    let (lo, hi) = resolve_region(world, opts);
    let landscape = opts.view == View::Landscape;
    let mut agents = Vec::new();
    let cam;
    let grid;
    if landscape {
        cam = landscape_cam(world, opts, lo, hi, sw, sh);
        let r = if opts.quality == Quality::High { 320 } else { 240 };
        let fw = norm([cam.f[0], 0.0, cam.f[2]]);
        let cx = (cam.eye[0] + fw[0] * r as f32 * 0.55).floor() as i32;
        let cz = (cam.eye[2] + fw[2] * r as f32 * 0.55).floor() as i32;
        let (x0, x1, z0, z1) = (cx - r, cx + r, cz - r, cz + r);
        let (mut ymin, mut ymax) = (SEA, SEA);
        match world.flat {
            Some(g) => {
                ymin = g;
                ymax = g;
            }
            None => {
                let mut z = z0;
                while z <= z1 {
                    let mut x = x0;
                    while x <= x1 {
                        let h = terrain::height_at(world.seed, x, z);
                        ymin = ymin.min(h);
                        ymax = ymax.max(h);
                        x += 4;
                    }
                    z += 4;
                }
            }
        }
        let mut ytop = ymax + 9;
        if let Some((_, b)) = world.edit_bounds() {
            ytop = ytop.max(b[1] + 2);
        }
        let glo = [x0, (ymin - 6).max(1), z0];
        let ghi = [x1, ytop.min(HEIGHT - 1), z1];
        let (llo, lhi) = match world.edit_bounds() {
            Some((a, b)) => ([a[0] - 24, 0, a[2] - 24], [b[0] + 24, 0, b[2] + 24]),
            None => ([lo[0] - 8, 0, lo[2] - 8], [hi[0] + 8, 0, hi[2] + 8]),
        };
        let spec = Spec { lo: glo, hi: ghi, exact: edit_box(world), caves: false, cut_trees: false, below_solid: true, seal_sides: false, light_lo: llo, light_hi: lhi };
        grid = Grid::build(world, &spec, threads);
        if opts.agents {
            for (i, a) in world.agents.iter().enumerate() {
                let p = a.posf();
                agent_boxes([p[0] as f32, p[1] as f32, p[2] as f32], mesh::agent_color(i), tex, &mut agents);
            }
        }
    } else {
        let spec = Spec { lo, hi, exact: edit_box(world), caves: true, cut_trees: true, below_solid: false, seal_sides: true, light_lo: lo, light_hi: hi };
        grid = Grid::build(world, &spec, threads);
        if opts.agents {
            for (i, a) in world.agents.iter().enumerate() {
                let p = a.posf();
                let p = [p[0] as f32, p[1] as f32, p[2] as f32];
                let inside = p[0] >= lo[0] as f32 && p[0] <= hi[0] as f32 + 1.0 && p[2] >= lo[2] as f32 && p[2] <= hi[2] as f32 + 1.0 && p[1] >= lo[1] as f32 && p[1] <= hi[1] as f32 + 1.0;
                if inside {
                    agent_boxes(p, mesh::agent_color(i), tex, &mut agents);
                }
            }
        }
        let pts = diorama_points(&grid, &agents, &opts.markers);
        cam = frame(opts, lo, hi, &pts, sw, sh);
    }
    Setup { grid, cam, agents, landscape }
}

pub fn project(world: &World, opts: &RenderOpts, p: [f32; 3]) -> [f32; 2] {
    let w = opts.width.max(1) as usize;
    let h = opts.height.max(1) as usize;
    let (sw, sh) = (w * SSAA, h * SSAA);
    let cam = if opts.view == View::Landscape {
        let (lo, hi) = resolve_region(world, opts);
        landscape_cam(world, opts, lo, hi, sw, sh)
    } else {
        let tex = Tex::new();
        setup(world, opts, &tex, sw, sh, threads_for(opts.threads)).cam
    };
    let q = cam.proj(p);
    [q[0] / SSAA as f32, q[1] / SSAA as f32]
}

fn par_rows<T: Send, F: Fn(usize, &mut [T]) + Sync>(buf: &mut [T], row: usize, threads: usize, f: F) {
    let rows = buf.len() / row.max(1);
    let n = threads.min(rows).max(1);
    if n == 1 {
        for (y, r) in buf.chunks_mut(row).enumerate() {
            f(y, r);
        }
        return;
    }
    let band = 2;
    std::thread::scope(|s| {
        let mut lists: Vec<Vec<(usize, &mut [T])>> = (0..n).map(|_| Vec::new()).collect();
        for (i, c) in buf.chunks_mut(row * band).enumerate() {
            lists[i % n].push((i * band, c));
        }
        let f = &f;
        for l in lists {
            s.spawn(move || {
                for (y0, c) in l {
                    for (j, r) in c.chunks_mut(row).enumerate() {
                        f(y0 + j, r);
                    }
                }
            });
        }
    });
}

pub fn render_rgba(world: &World, opts: &RenderOpts) -> Vec<u8> {
    let w = opts.width.max(1) as usize;
    let h = opts.height.max(1) as usize;
    let (sw, sh) = (w * SSAA, h * SSAA);
    let threads = threads_for(opts.threads);
    let pt = std::time::Instant::now();
    let prof = std::env::var_os("VXR_PROF").is_some();
    let lap = |n: &str| if prof { eprintln!("{:>8} {:7.1} ms", n, pt.elapsed().as_secs_f64() * 1e3) };
    let tex = Tex::new();
    let st = setup(world, opts, &tex, sw, sh, threads);
    lap("setup");
    let cam = st.cam;
    let sun_yaw = opts.sun_yaw.unwrap_or(match opts.time {
        Time::Golden => opts.yaw_deg - if st.landscape { 95.0 } else { 62.0 },
        _ => opts.yaw_deg - if st.landscape { 70.0 } else { 35.0 },
    });
    let lk = shade::look(opts.time, sun_yaw);
    let exposure = lk.exposure;
    let bgc = |c: [u8; 3]| {
        let l = post::decode_srgb(c);
        [post::inv_aces(l[0]) / exposure, post::inv_aces(l[1]) / exposure, post::inv_aces(l[2]) / exposure]
    };
    let bg = (bgc(lk.bg_top), bgc(lk.bg_bot));
    let mut abox = None;
    if !st.agents.is_empty() {
        let mut a = [f32::MAX; 3];
        let mut b = [f32::MIN; 3];
        for x in &st.agents {
            for k in 0..3 {
                a[k] = a[k].min(x.lo[k]);
                b[k] = b[k].max(x.hi[k]);
            }
        }
        abox = Some((a, b));
    }
    let high = opts.quality == Quality::High;
    let spp = if opts.samples > 0 { opts.samples.div_ceil((SSAA * SSAA) as u32).clamp(1, 64) } else if high { 4 } else { 1 };
    let tr = trace::Tracer { g: &st.grid, tex: &tex, agents: &st.agents, abox };
    let mut ctx = shade::Ctx::new(tr, lk, !st.landscape, 1.0 / cam.s, cam.persp, bg, if high { 1 } else { 0 });
    ctx.slab_h = slab_height(&st.grid);
    let mut px = vec![[0f32; 4]; sw * sh];
    let grid_n = (spp as f32).sqrt().ceil() as u32;
    par_rows(&mut px, sw, threads, |y, row| {
        for (x, out) in row.iter_mut().enumerate() {
            let mut acc = [0f32; 3];
            let mut key = f32::NEG_INFINITY;
            for s in 0..spp {
                let (jx, jy) = if spp == 1 {
                    (0.5, 0.5)
                } else {
                    let hs = hash(x as u32, y as u32, s ^ 0xabcd);
                    let (cx, cy) = (s % grid_n, s / grid_n);
                    ((cx as f32 + unit(hs)) / grid_n as f32, (cy as f32 + unit(hash(hs, 1, 2))) / grid_n as f32)
                };
                let sx = x as f32 + jx;
                let sy = y as f32 + jy;
                let (o, d) = cam.ray(sx, sy);
                let rng = hash(x as u32, y as u32, s.wrapping_mul(7919) + 1);
                let (c, t) = ctx.radiance(o, d, rng, 0, sy / sh as f32);
                acc = add(acc, c);
                if s == 0 && t.is_finite() {
                    key = cam.key(madd(o, d, t));
                }
            }
            let c = mul(acc, 1.0 / spp as f32);
            *out = [c[0], c[1], c[2], key];
        }
    });
    lap("trace");
    let night = opts.time == Time::Night;
    post::bloom(&mut px, sw, sh, if st.landscape { 1.1 } else { 1.3 }, if night { 0.35 } else { 0.16 });
    lap("bloom");
    let enc = post::Encoder::new();
    let vig = if st.landscape { 0.26 } else { 0.12 };
    let zb: Vec<f32> = px.iter().map(|p| p[3]).collect();
    let mut col = vec![[0u8; 4]; sw * sh];
    let (cx, cy) = (sw as f32 * 0.5, sh as f32 * 0.5);
    let rn = 1.0 / (cx * cx + cy * cy).sqrt();
    par_rows(&mut col, sw, threads, |y, row| {
        for (x, out) in row.iter_mut().enumerate() {
            let p = px[y * sw + x];
            let dx = (x as f32 + 0.5 - cx) * rn;
            let dy = (y as f32 + 0.5 - cy) * rn;
            let v = exposure * (1.0 - vig * smooth(0.25, 1.05, (dx * dx + dy * dy).sqrt()));
            let mut c = [aces(p[0] * v), aces(p[1] * v), aces(p[2] * v)];
            let l = luma(c);
            c = [clamp01(l + (c[0] - l) * 1.1), clamp01(l + (c[1] - l) * 1.1), clamp01(l + (c[2] - l) * 1.1)];
            *out = [enc.enc(c[0], 0.0), enc.enc(c[1], 0.0), enc.enc(c[2], 0.0), 255];
        }
    });
    drop(px);
    lap("tonemap");
    let mut t = Target { w: sw, h: sh, col, z: zb };
    for mk in &opts.markers {
        overlay::draw_marker(&mut t, &cam, mk);
    }
    let mut img = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0u32; 3];
            for sy in 0..SSAA {
                for sx in 0..SSAA {
                    let c = t.col[(y * SSAA + sy) * sw + x * SSAA + sx];
                    for k in 0..3 {
                        acc[k] += c[k] as u32;
                    }
                }
            }
            let n = (SSAA * SSAA) as u32;
            let i = (y * w + x) * 4;
            for k in 0..3 {
                img[i + k] = ((acc[k] + n / 2) / n) as u8;
            }
            img[i + 3] = 255;
        }
    }
    for mk in &opts.markers {
        if let Some(label) = &mk.label {
            let p = cam.proj([mk.pos[0] as f32 + 0.5, mk.pos[1] as f32 + 1.05, mk.pos[2] as f32 + 0.5]);
            overlay::draw_label(&mut img, w, h, p[0] / SSAA as f32, p[1] / SSAA as f32, label, mk.color);
        }
    }
    if let Some(b) = &opts.banner {
        overlay::draw_banner(&mut img, w, h, b);
    }
    lap("overlay");
    img
}
