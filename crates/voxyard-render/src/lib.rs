mod font;
mod png;

pub use png::encode_png;
pub use voxyard_core::mesh::auto_region;

use voxyard_core::mesh::{self, Mesh};
use voxyard_core::texture::{self, ATLAS_H, ATLAS_W};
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
}

impl Default for RenderOpts {
    fn default() -> Self {
        RenderOpts { lo: [0; 3], hi: [0; 3], width: 960, height: 720, yaw_deg: 45.0, pitch_deg: 30.0, perspective: false, markers: Vec::new(), banner: None, agents: true }
    }
}

pub const SSAA: usize = 2;
pub const AUTO_MARGIN: i32 = 10;
const SKY_TOP: [f32; 3] = [150.0, 186.0, 222.0];
const SKY_BOTTOM: [f32; 3] = [228.0, 234.0, 238.0];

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
struct Cam {
    eye: [f32; 3],
    r: [f32; 3],
    u: [f32; 3],
    f: [f32; 3],
    persp: bool,
    s: f32,
    ox: f32,
    oy: f32,
}

#[inline]
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

impl Cam {
    fn new(center: [f32; 3], radius: f32, yaw_deg: f32, pitch_deg: f32, persp: bool) -> Cam {
        let yaw = yaw_deg.to_radians();
        let pitch = pitch_deg.clamp(-89.0, 89.0).to_radians();
        let d = [pitch.cos() * yaw.sin(), pitch.sin(), pitch.cos() * yaw.cos()];
        let f = [-d[0], -d[1], -d[2]];
        let r = [yaw.cos(), 0.0, -yaw.sin()];
        let u = [r[1] * f[2] - r[2] * f[1], r[2] * f[0] - r[0] * f[2], r[0] * f[1] - r[1] * f[0]];
        let dist = if persp { radius * 2.4 } else { radius * 3.0 + 16.0 };
        let eye = [center[0] + d[0] * dist, center[1] + d[1] * dist, center[2] + d[2] * dist];
        Cam { eye, r, u, f, persp, s: 1.0, ox: 0.0, oy: 0.0 }
    }

    #[inline]
    fn plane(&self, p: [f32; 3]) -> (f32, f32, f32) {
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
    fn proj(&self, p: [f32; 3]) -> [f32; 4] {
        let (x, y, z) = self.plane(p);
        let key = if self.persp { 1.0 / z.max(1e-3) } else { -z };
        let q = if self.persp { 1.0 / z.max(1e-3) } else { 1.0 };
        [self.ox + x * self.s, self.oy - y * self.s, key, q]
    }

    fn fit(&mut self, pts: &[[f32; 3]], w: f32, h: f32, top: f32, bottom: f32) {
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

    fn depth_of(&self, key: f32) -> f32 {
        if self.persp {
            1.0 / key
        } else {
            -key
        }
    }

    fn facing(&self, n: [f32; 3], at: [f32; 3]) -> bool {
        if self.persp {
            dot(n, sub(self.eye, at)) > 0.0
        } else {
            -dot(n, self.f) > 0.0
        }
    }
}

struct Target {
    w: usize,
    h: usize,
    col: Vec<[u8; 4]>,
    z: Vec<f32>,
}

#[derive(Clone, Copy, PartialEq)]
enum Pass {
    Opaque,
    Blend,
}

const SUBPX: f32 = 16.0;

#[inline]
fn edge(ax: i64, ay: i64, bx: i64, by: i64, px: i64, py: i64) -> i64 {
    (bx - ax) * (py - ay) - (by - ay) * (px - ax)
}

#[inline]
fn top_left(ax: i64, ay: i64, bx: i64, by: i64) -> bool {
    let dy = by - ay;
    let dx = bx - ax;
    dy < 0 || (dy == 0 && dx > 0)
}

fn raster<F: FnMut(usize, usize, f32, f32, f32)>(w: usize, h: usize, p: [[f32; 2]; 3], mut f: F) {
    let fx = |v: f32| (v * SUBPX).round() as i64;
    let mut v = [(fx(p[0][0]), fx(p[0][1])), (fx(p[1][0]), fx(p[1][1])), (fx(p[2][0]), fx(p[2][1]))];
    let area0 = edge(v[0].0, v[0].1, v[1].0, v[1].1, v[2].0, v[2].1);
    if area0 >= 0 {
        return;
    }
    v.swap(1, 2);
    let area = -area0;
    let (a, b, c) = (v[0], v[1], v[2]);
    let minx = (a.0.min(b.0).min(c.0)).div_euclid(16).max(0);
    let maxx = ((a.0.max(b.0).max(c.0)) + 15).div_euclid(16).min(w as i64 - 1);
    let miny = (a.1.min(b.1).min(c.1)).div_euclid(16).max(0);
    let maxy = ((a.1.max(b.1).max(c.1)) + 15).div_euclid(16).min(h as i64 - 1);
    if minx > maxx || miny > maxy {
        return;
    }
    let b0 = if top_left(b.0, b.1, c.0, c.1) { 0 } else { -1 };
    let b1 = if top_left(c.0, c.1, a.0, a.1) { 0 } else { -1 };
    let b2 = if top_left(a.0, a.1, b.0, b.1) { 0 } else { -1 };
    let s0 = -(c.1 - b.1) * 16;
    let s1 = -(a.1 - c.1) * 16;
    let s2 = -(b.1 - a.1) * 16;
    let inv = 1.0 / area as f32;
    for py in miny..=maxy {
        let sy = py * 16 + 8;
        let sx = minx * 16 + 8;
        let mut w0 = edge(b.0, b.1, c.0, c.1, sx, sy) + b0;
        let mut w1 = edge(c.0, c.1, a.0, a.1, sx, sy) + b1;
        let mut w2 = edge(a.0, a.1, b.0, b.1, sx, sy) + b2;
        for px in minx..=maxx {
            if (w0 | w1 | w2) >= 0 {
                let l0 = (w0 - b0) as f32 * inv;
                let l1 = (w1 - b1) as f32 * inv;
                let l2 = (w2 - b2) as f32 * inv;
                f(px as usize, py as usize, l0, l2, l1);
            }
            w0 += s0;
            w1 += s1;
            w2 += s2;
        }
    }
}

fn draw_mesh(t: &mut Target, cam: &Cam, m: &Mesh, atlas: &[u8], pass: Pass) {
    let n = m.pos.len() / 9;
    let (w, h) = (t.w, t.h);
    for i in 0..n {
        let mut sv = [[0f32; 4]; 3];
        let mut uv = [[0f32; 2]; 3];
        let mut cc = [[0f32; 4]; 3];
        for k in 0..3 {
            let vi = i * 3 + k;
            sv[k] = cam.proj([m.pos[vi * 3], m.pos[vi * 3 + 1], m.pos[vi * 3 + 2]]);
            uv[k] = [m.uv[vi * 2], m.uv[vi * 2 + 1]];
            for j in 0..4 {
                cc[k][j] = m.col[vi * 4 + j] as f32 / 255.0;
            }
        }
        let col = &mut t.col;
        let z = &mut t.z;
        raster(w, h, [[sv[0][0], sv[0][1]], [sv[1][0], sv[1][1]], [sv[2][0], sv[2][1]]], |px, py, l0, l1, l2| {
            let idx = py * w + px;
            let key = l0 * sv[0][2] + l1 * sv[1][2] + l2 * sv[2][2];
            if key <= z[idx] {
                return;
            }
            let (p0, p1, p2) = if cam.persp {
                let a = l0 * sv[0][3];
                let b = l1 * sv[1][3];
                let c = l2 * sv[2][3];
                let s = 1.0 / (a + b + c);
                (a * s, b * s, c * s)
            } else {
                (l0, l1, l2)
            };
            let u = p0 * uv[0][0] + p1 * uv[1][0] + p2 * uv[2][0];
            let v = p0 * uv[0][1] + p1 * uv[1][1] + p2 * uv[2][1];
            let tx = ((u * ATLAS_W as f32) as i32).clamp(0, ATLAS_W as i32 - 1) as usize;
            let ty = ((v * ATLAS_H as f32) as i32).clamp(0, ATLAS_H as i32 - 1) as usize;
            let ti = (ty * ATLAS_W + tx) * 4;
            let ta = atlas[ti + 3] as f32 / 255.0;
            let mut rgb = [0f32; 3];
            for j in 0..3 {
                let vc = p0 * cc[0][j] + p1 * cc[1][j] + p2 * cc[2][j];
                rgb[j] = atlas[ti + j] as f32 * vc;
            }
            match pass {
                Pass::Opaque => {
                    if ta < 0.5 {
                        return;
                    }
                    z[idx] = key;
                    col[idx] = [rgb[0].min(255.0) as u8, rgb[1].min(255.0) as u8, rgb[2].min(255.0) as u8, 255];
                }
                Pass::Blend => {
                    let va = p0 * cc[0][3] + p1 * cc[1][3] + p2 * cc[2][3];
                    let a = ta * va;
                    if a <= 0.004 {
                        return;
                    }
                    let d = col[idx];
                    let mut o = [0u8; 4];
                    for j in 0..3 {
                        o[j] = (rgb[j].min(255.0) * a + d[j] as f32 * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
                    }
                    o[3] = 255;
                    col[idx] = o;
                }
            }
        });
    }
}

fn sky(y: usize, h: usize) -> [u8; 4] {
    let t = (y as f32 / (h.max(2) - 1) as f32).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    let mut o = [0u8; 4];
    for k in 0..3 {
        o[k] = (SKY_TOP[k] + (SKY_BOTTOM[k] - SKY_TOP[k]) * t).round() as u8;
    }
    o[3] = 255;
    o
}

fn blend_px(img: &mut [u8], w: usize, h: usize, x: i32, y: i32, rgb: [u8; 3], a: f32) {
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 || a <= 0.0 {
        return;
    }
    let i = (y as usize * w + x as usize) * 4;
    for k in 0..3 {
        img[i + k] = (rgb[k] as f32 * a + img[i + k] as f32 * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
    }
    img[i + 3] = 255;
}

fn fill_rect(img: &mut [u8], w: usize, h: usize, x0: i32, y0: i32, x1: i32, y1: i32, rgb: [u8; 3], a: f32) {
    for y in y0.max(0)..y1.min(h as i32) {
        for x in x0.max(0)..x1.min(w as i32) {
            blend_px(img, w, h, x, y, rgb, a);
        }
    }
}

fn round_rect(img: &mut [u8], w: usize, h: usize, x0: i32, y0: i32, x1: i32, y1: i32, r: i32, rgb: [u8; 3], a: f32) {
    for y in y0..y1 {
        for x in x0..x1 {
            let cx = if x < x0 + r { x0 + r } else if x >= x1 - r { x1 - r - 1 } else { x };
            let cy = if y < y0 + r { y0 + r } else if y >= y1 - r { y1 - r - 1 } else { y };
            let dx = (x - cx) as f32;
            let dy = (y - cy) as f32;
            let d = (dx * dx + dy * dy).sqrt() - r as f32 + 0.5;
            let cov = (1.0 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                blend_px(img, w, h, x, y, rgb, a * cov);
            }
        }
    }
}

fn lighten(c: [u8; 3], t: f32) -> [u8; 3] {
    [(c[0] as f32 + (255.0 - c[0] as f32) * t) as u8, (c[1] as f32 + (255.0 - c[1] as f32) * t) as u8, (c[2] as f32 + (255.0 - c[2] as f32) * t) as u8]
}

const BOX_EDGES: [([u8; 3], [u8; 3]); 12] = [
    ([0, 0, 0], [1, 0, 0]),
    ([0, 1, 0], [1, 1, 0]),
    ([0, 0, 1], [1, 0, 1]),
    ([0, 1, 1], [1, 1, 1]),
    ([0, 0, 0], [0, 1, 0]),
    ([1, 0, 0], [1, 1, 0]),
    ([0, 0, 1], [0, 1, 1]),
    ([1, 0, 1], [1, 1, 1]),
    ([0, 0, 0], [0, 0, 1]),
    ([1, 0, 0], [1, 0, 1]),
    ([0, 1, 0], [0, 1, 1]),
    ([1, 1, 0], [1, 1, 1]),
];

fn draw_marker(t: &mut Target, cam: &Cam, mk: &Marker) {
    let pad = 0.035;
    let lo = [mk.pos[0] as f32 - pad, mk.pos[1] as f32 - pad, mk.pos[2] as f32 - pad];
    let hi = [mk.pos[0] as f32 + 1.0 + pad, mk.pos[1] as f32 + 1.0 + pad, mk.pos[2] as f32 + 1.0 + pad];
    let corner = |s: [u8; 3]| [if s[0] == 1 { hi[0] } else { lo[0] }, if s[1] == 1 { hi[1] } else { lo[1] }, if s[2] == 1 { hi[2] } else { lo[2] }];
    let mut pts = Vec::with_capacity(8);
    for i in 0..8u8 {
        pts.push(cam.proj(corner([i & 1, (i >> 1) & 1, (i >> 2) & 1])));
    }
    let x0 = pts.iter().map(|p| p[0]).fold(f32::MAX, f32::min).floor() as i32 - 4;
    let x1 = pts.iter().map(|p| p[0]).fold(f32::MIN, f32::max).ceil() as i32 + 4;
    let y0 = pts.iter().map(|p| p[1]).fold(f32::MAX, f32::min).floor() as i32 - 4;
    let y1 = pts.iter().map(|p| p[1]).fold(f32::MIN, f32::max).ceil() as i32 + 4;
    let bx0 = x0.max(0) as usize;
    let by0 = y0.max(0) as usize;
    let bx1 = (x1.min(t.w as i32 - 1)).max(0) as usize;
    let by1 = (y1.min(t.h as i32 - 1)).max(0) as usize;
    if bx1 <= bx0 || by1 <= by0 {
        return;
    }
    let bw = bx1 - bx0 + 1;
    let bh = by1 - by0 + 1;
    let mut fill = vec![0f32; bw * bh];
    let mut line = vec![0f32; bw * bh];
    let eps = 0.08;
    let visible = |key: f32, buf: f32| -> bool {
        if buf == f32::NEG_INFINITY {
            return true;
        }
        cam.depth_of(key) <= cam.depth_of(buf) + eps
    };
    let face_corners: [[[u8; 3]; 4]; 6] = [
        [[1, 0, 1], [1, 0, 0], [1, 1, 0], [1, 1, 1]],
        [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]],
        [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]],
        [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
        [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]],
        [[1, 0, 0], [0, 0, 0], [0, 1, 0], [1, 1, 0]],
    ];
    let ctr = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5, (lo[2] + hi[2]) * 0.5];
    let mut front = [false; 6];
    for f in 0..6 {
        let n = mesh::NORMALS[f];
        let nf = [n[0] as f32, n[1] as f32, n[2] as f32];
        let at = [ctr[0] + nf[0] * 0.5, ctr[1] + nf[1] * 0.5, ctr[2] + nf[2] * 0.5];
        front[f] = cam.facing(nf, at);
        if !front[f] {
            continue;
        }
        let q: Vec<[f32; 4]> = face_corners[f].iter().map(|&s| cam.proj(corner(s))).collect();
        for tri in [[0usize, 1, 2], [0, 2, 3]] {
            let a = q[tri[0]];
            let b = q[tri[1]];
            let c = q[tri[2]];
            let tz = &t.z;
            let tw = t.w;
            raster(t.w, t.h, [[a[0], a[1]], [b[0], b[1]], [c[0], c[1]]], |px, py, l0, l1, l2| {
                if px < bx0 || px > bx1 || py < by0 || py > by1 {
                    return;
                }
                let key = l0 * a[2] + l1 * b[2] + l2 * c[2];
                let al = if visible(key, tz[py * tw + px]) { 0.30 } else { 0.13 };
                let mi = (py - by0) * bw + (px - bx0);
                fill[mi] = fill[mi].max(al);
            });
        }
    }
    let rad = SSAA as f32 * 1.2;
    for (ea, eb) in BOX_EDGES.iter() {
        let axis = (0..3).find(|&k| ea[k] != eb[k]).unwrap_or(0);
        let mut adj_front = false;
        for k in 0..3 {
            if k == axis {
                continue;
            }
            let f = if ea[k] == 1 { k * 2 } else { k * 2 + 1 };
            adj_front |= front[f];
        }
        let pa = cam.proj(corner(*ea));
        let pb = cam.proj(corner(*eb));
        let len = ((pb[0] - pa[0]).powi(2) + (pb[1] - pa[1]).powi(2)).sqrt();
        let n = (len / 0.5).ceil().max(1.0) as usize;
        for i in 0..=n {
            let s = i as f32 / n as f32;
            let sx = pa[0] + (pb[0] - pa[0]) * s;
            let sy = pa[1] + (pb[1] - pa[1]) * s;
            let key = pa[2] + (pb[2] - pa[2]) * s;
            let r = rad.ceil() as i32 + 1;
            for dy in -r..=r {
                for dx in -r..=r {
                    let px = sx.floor() as i32 + dx;
                    let py = sy.floor() as i32 + dy;
                    if px < bx0 as i32 || py < by0 as i32 || px > bx1 as i32 || py > by1 as i32 {
                        continue;
                    }
                    let ddx = px as f32 + 0.5 - sx;
                    let ddy = py as f32 + 0.5 - sy;
                    let d = (ddx * ddx + ddy * ddy).sqrt();
                    let cov = (rad + 0.5 - d).clamp(0.0, 1.0);
                    if cov <= 0.0 {
                        continue;
                    }
                    let vis = visible(key, t.z[py as usize * t.w + px as usize]);
                    let base = if vis && adj_front { 1.0 } else if vis { 0.55 } else { 0.42 };
                    let mi = (py as usize - by0) * bw + (px as usize - bx0);
                    line[mi] = line[mi].max(base * cov);
                }
            }
        }
    }
    let fc = mk.color;
    let lc = lighten(mk.color, 0.18);
    for y in 0..bh {
        for x in 0..bw {
            let mi = y * bw + x;
            let fa = fill[mi];
            let la = line[mi];
            if fa <= 0.0 && la <= 0.0 {
                continue;
            }
            let idx = (by0 + y) * t.w + bx0 + x;
            let mut d = [t.col[idx][0] as f32, t.col[idx][1] as f32, t.col[idx][2] as f32];
            for k in 0..3 {
                d[k] = fc[k] as f32 * fa + d[k] * (1.0 - fa);
                d[k] = lc[k] as f32 * la + d[k] * (1.0 - la);
            }
            t.col[idx] = [d[0].round() as u8, d[1].round() as u8, d[2].round() as u8, 255];
        }
    }
}

fn draw_label(img: &mut [u8], w: usize, h: usize, cx: f32, cy: f32, text: &str, color: [u8; 3]) {
    let scale = 2;
    let tw = font::text_width(text, scale);
    let th = font::GH * scale;
    let padx = 7;
    let pady = 5;
    let bw = tw + padx * 2;
    let bh = th + pady * 2;
    let mut x0 = cx.round() as i32 - bw / 2;
    let mut y0 = cy.round() as i32 - bh - 10;
    x0 = x0.clamp(2, (w as i32 - bw - 2).max(2));
    y0 = y0.clamp(2, (h as i32 - bh - 2).max(2));
    round_rect(img, w, h, x0, y0, x0 + bw, y0 + bh, 5, [20, 22, 28], 0.84);
    fill_rect(img, w, h, x0 + 5, y0 + bh - 2, x0 + bw - 5, y0 + bh, color, 0.95);
    let stem_x = cx.round() as i32;
    for y in (y0 + bh)..(cy.round() as i32 - 2) {
        blend_px(img, w, h, stem_x, y, color, 0.9);
    }
    font::draw_text(img, w, h, x0 + padx, y0 + pady, text, scale, lighten(color, 0.55));
}

fn draw_banner(img: &mut [u8], w: usize, h: usize, b: &Banner) {
    let mut scale = 3;
    while scale > 1 && font::text_width(&b.text, scale) + 48 > w as i32 {
        scale -= 1;
    }
    let mut text = b.text.clone();
    while font::text_width(&text, scale) + 48 > w as i32 && text.chars().count() > 4 {
        let n = text.chars().count();
        text = text.chars().take(n - 4).collect::<String>() + "...";
    }
    let bh = font::GH * scale + 14 * scale.min(2) + 6;
    let y0 = h as i32 - bh;
    fill_rect(img, w, h, 0, y0, w as i32, h as i32, [16, 18, 24], 0.88);
    fill_rect(img, w, h, 0, y0, w as i32, y0 + 2, b.color, 0.9);
    fill_rect(img, w, h, 0, y0 + 2, 8, h as i32, b.color, 1.0);
    let ty = y0 + 2 + (bh - 2 - font::GH * scale) / 2;
    font::draw_text(img, w, h, 26, ty, &text, scale, lighten(b.color, 0.2));
}

fn banner_height(w: usize, b: &Banner) -> i32 {
    let mut scale = 3;
    while scale > 1 && font::text_width(&b.text, scale) + 48 > w as i32 {
        scale -= 1;
    }
    font::GH * scale + 14 * scale.min(2) + 6
}

pub fn render_rgba(world: &World, opts: &RenderOpts) -> Vec<u8> {
    let w = opts.width.max(1) as usize;
    let h = opts.height.max(1) as usize;
    let (lo, hi) = resolve_region(world, opts);
    let mut rm = mesh::build(world, lo, hi);
    let mut extra = Mesh::new();
    if opts.agents {
        for (i, a) in world.agents.iter().enumerate() {
            let p = a.posf();
            let p = [p[0] as f32, p[1] as f32, p[2] as f32];
            let inside = p[0] >= lo[0] as f32 && p[0] <= hi[0] as f32 + 1.0 && p[2] >= lo[2] as f32 && p[2] <= hi[2] as f32 + 1.0 && p[1] >= lo[1] as f32 && p[1] <= hi[1] as f32 + 1.0;
            if inside {
                mesh::agent_figure(&mut extra, p, mesh::agent_color(i));
            }
        }
    }
    let (mut bmin, mut bmax) = rm.bounds();
    if let Some((el, eh)) = extra.bounds() {
        for k in 0..3 {
            bmin[k] = bmin[k].min(el[k]);
            bmax[k] = bmax[k].max(eh[k]);
        }
    }
    for mk in &opts.markers {
        for k in 0..3 {
            bmin[k] = bmin[k].min(mk.pos[k] as f32);
            bmax[k] = bmax[k].max(mk.pos[k] as f32 + 1.0);
        }
    }
    let center = [(bmin[0] + bmax[0]) * 0.5, (bmin[1] + bmax[1]) * 0.5, (bmin[2] + bmax[2]) * 0.5];
    let ext = sub(bmax, bmin);
    let radius = (dot(ext, ext).sqrt() * 0.5).max(1.0);
    let mut cam = Cam::new(center, radius, opts.yaw_deg, opts.pitch_deg, opts.perspective);
    let sw = w * SSAA;
    let sh = h * SSAA;
    let mut pts: Vec<[f32; 3]> = Vec::new();
    for m in [&rm.opaque, &rm.translucent, &extra] {
        for p in m.pos.chunks_exact(3) {
            pts.push([p[0], p[1], p[2]]);
        }
    }
    for mk in &opts.markers {
        for i in 0..8 {
            pts.push([mk.pos[0] as f32 + (i & 1) as f32, mk.pos[1] as f32 + ((i >> 1) & 1) as f32, mk.pos[2] as f32 + ((i >> 2) & 1) as f32]);
        }
    }
    let label_room = if opts.markers.iter().any(|m| m.label.is_some()) { 36.0 } else { 0.0 };
    let bottom = opts.banner.as_ref().map(|b| banner_height(w, b) as f32).unwrap_or(0.0);
    cam.fit(&pts, sw as f32, sh as f32, label_room * SSAA as f32, bottom * SSAA as f32);
    drop(pts);
    let atlas = texture::atlas();
    let mut t = Target { w: sw, h: sh, col: vec![[0; 4]; sw * sh], z: vec![f32::NEG_INFINITY; sw * sh] };
    for y in 0..sh {
        let c = sky(y, sh);
        t.col[y * sw..(y + 1) * sw].fill(c);
    }
    draw_mesh(&mut t, &cam, &rm.opaque, &atlas, Pass::Opaque);
    draw_mesh(&mut t, &cam, &extra, &atlas, Pass::Opaque);
    if cam.persp {
        rm.translucent.sort_from_eye(cam.eye);
    } else {
        let f = cam.f;
        rm.translucent.sort_along([-f[0], -f[1], -f[2]]);
    }
    draw_mesh(&mut t, &cam, &rm.translucent, &atlas, Pass::Blend);
    for mk in &opts.markers {
        draw_marker(&mut t, &cam, mk);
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
            draw_label(&mut img, w, h, p[0] / SSAA as f32, p[1] / SSAA as f32, label, mk.color);
        }
    }
    if let Some(b) = &opts.banner {
        draw_banner(&mut img, w, h, b);
    }
    img
}
