use crate::{font, Banner, Cam, Marker, SSAA};
use voxyard_core::mesh;

pub struct Target {
    pub w: usize,
    pub h: usize,
    pub col: Vec<[u8; 4]>,
    pub z: Vec<f32>,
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

pub fn draw_marker(t: &mut Target, cam: &Cam, mk: &Marker) {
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
                let al = if visible(key, tz[py * tw + px]) { 0.30 } else { 0.2 };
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
                    let base = if vis && adj_front { 1.0 } else if vis { 0.55 } else { 0.5 };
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

pub fn draw_label(img: &mut [u8], w: usize, h: usize, cx: f32, cy: f32, text: &str, color: [u8; 3]) {
    let scale = (w as i32 / 480).clamp(2, 5);
    let tw = font::text_width(text, scale);
    let th = font::GH * scale;
    let padx = 7 * scale / 2;
    let pady = 5 * scale / 2;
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

pub fn draw_banner(img: &mut [u8], w: usize, h: usize, b: &Banner) {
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

pub fn banner_height(w: usize, b: &Banner) -> i32 {
    let mut scale = 3;
    while scale > 1 && font::text_width(&b.text, scale) + 48 > w as i32 {
        scale -= 1;
    }
    font::GH * scale + 14 * scale.min(2) + 6
}

