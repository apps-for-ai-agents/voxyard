use crate::mathx::*;

#[inline]
pub fn aces(x: f32) -> f32 {
    let x = x.max(0.0);
    ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0)
}

pub fn inv_aces(y: f32) -> f32 {
    let y = y.clamp(0.0, 0.995);
    let (mut a, mut b) = (0.0f32, 64.0f32);
    for _ in 0..48 {
        let m = 0.5 * (a + b);
        if aces(m) < y {
            a = m;
        } else {
            b = m;
        }
    }
    0.5 * (a + b)
}

pub struct Encoder {
    lut: Vec<f32>,
}

const LUT_N: usize = 4096;

impl Encoder {
    pub fn new() -> Encoder {
        let lut = (0..=LUT_N)
            .map(|i| {
                let x = i as f32 / LUT_N as f32;
                255.0 * if x <= 0.003_130_8 { 12.92 * x } else { 1.055 * powf(x, 1.0 / 2.4) - 0.055 }
            })
            .collect();
        Encoder { lut }
    }

    #[inline]
    pub fn enc(&self, x: f32, dith: f32) -> u8 {
        let f = clamp01(x) * LUT_N as f32;
        let i = (f as usize).min(LUT_N - 1);
        let t = f - i as f32;
        let v = self.lut[i] + (self.lut[i + 1] - self.lut[i]) * t;
        (v + dith * 0.5).round().clamp(0.0, 255.0) as u8
    }
}

pub fn decode_srgb(c: [u8; 3]) -> V3 {
    let f = |v: u8| {
        let c = v as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            powf((c + 0.055) / 1.055, 2.4)
        }
    };
    [f(c[0]), f(c[1]), f(c[2])]
}

fn blur(buf: &mut [V3], w: usize, h: usize, r: usize) {
    if w == 0 || h == 0 || r == 0 {
        return;
    }
    let mut tmp = vec![[0f32; 3]; w.max(h)];
    let inv = 1.0 / (2 * r + 1) as f32;
    for _ in 0..3 {
        for y in 0..h {
            let row = &mut buf[y * w..(y + 1) * w];
            let mut s = [0f32; 3];
            for i in 0..=r.min(w - 1) {
                s = add(s, row[i]);
            }
            s = add(s, mul(row[0], r as f32));
            for x in 0..w {
                tmp[x] = mul(s, inv);
                let add_i = (x + r + 1).min(w - 1);
                let sub_i = if x >= r { x - r } else { 0 };
                s = sub(add(s, row[add_i]), row[sub_i]);
            }
            row.copy_from_slice(&tmp[..w]);
        }
        for x in 0..w {
            let mut s = [0f32; 3];
            for i in 0..=r.min(h - 1) {
                s = add(s, buf[i * w + x]);
            }
            s = add(s, mul(buf[x], r as f32));
            for y in 0..h {
                tmp[y] = mul(s, inv);
                let a = (y + r + 1).min(h - 1);
                let b = if y >= r { y - r } else { 0 };
                s = sub(add(s, buf[a * w + x]), buf[b * w + x]);
            }
            for y in 0..h {
                buf[y * w + x] = tmp[y];
            }
        }
    }
}

fn down(src: &[V3], w: usize, h: usize, f: usize) -> (Vec<V3>, usize, usize) {
    let (dw, dh) = ((w / f).max(1), (h / f).max(1));
    let mut out = vec![[0f32; 3]; dw * dh];
    let k = 1.0 / (f * f) as f32;
    for y in 0..dh {
        for x in 0..dw {
            let mut s = [0f32; 3];
            for j in 0..f {
                for i in 0..f {
                    let sx = (x * f + i).min(w - 1);
                    let sy = (y * f + j).min(h - 1);
                    s = add(s, src[sy * w + sx]);
                }
            }
            out[y * dw + x] = mul(s, k);
        }
    }
    (out, dw, dh)
}

#[inline]
fn bilerp(b: &[V3], w: usize, h: usize, x: f32, y: f32) -> V3 {
    let x = (x - 0.5).clamp(0.0, (w - 1) as f32);
    let y = (y - 0.5).clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (tx, ty) = (x - x0 as f32, y - y0 as f32);
    let a = mix(b[y0 * w + x0], b[y0 * w + x1], tx);
    let c = mix(b[y1 * w + x0], b[y1 * w + x1], tx);
    mix(a, c, ty)
}

pub fn bloom(px: &mut [[f32; 4]], w: usize, h: usize, threshold: f32, strength: f32) {
    if strength <= 0.0 || w < 8 || h < 8 {
        return;
    }
    let src: Vec<V3> = px.iter().map(|p| [p[0], p[1], p[2]]).collect();
    let (mut a, aw, ah) = down(&src, w, h, 4);
    drop(src);
    for c in a.iter_mut() {
        let l = luma(*c);
        let k = if l > threshold { (l - threshold) / l.max(1e-6) } else { 0.0 };
        *c = mul(*c, k.min(1.0));
    }
    let (mut b, bw, bh) = down(&a, aw, ah, 4);
    blur(&mut a, aw, ah, (aw / 220).max(2));
    blur(&mut b, bw, bh, (bw / 60).max(2));
    let (fa, fb) = (aw as f32 / w as f32, bw as f32 / w as f32);
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = (x as f32 + 0.5, y as f32 + 0.5);
            let g = add(mul(bilerp(&a, aw, ah, sx * fa, sy * fa), 0.55), mul(bilerp(&b, bw, bh, sx * fb, sy * fb), 0.45));
            let p = &mut px[y * w + x];
            p[0] += g[0] * strength;
            p[1] += g[1] * strength;
            p[2] += g[2] * strength;
        }
    }
}
