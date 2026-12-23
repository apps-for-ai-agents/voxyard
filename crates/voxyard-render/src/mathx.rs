pub type V3 = [f32; 3];

pub const PI: f32 = 3.141_592_7;
pub const TAU: f32 = 6.283_185_3;

#[inline]
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub fn mul(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[inline]
pub fn mulv(a: V3, b: V3) -> V3 {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

#[inline]
pub fn madd(a: V3, b: V3, s: f32) -> V3 {
    [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}

#[inline]
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[inline]
pub fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}

#[inline]
pub fn norm(a: V3) -> V3 {
    let l = len(a);
    if l > 1e-12 {
        mul(a, 1.0 / l)
    } else {
        [0.0, 1.0, 0.0]
    }
}

#[inline]
pub fn mix(a: V3, b: V3, t: f32) -> V3 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

#[inline]
pub fn luma(c: V3) -> f32 {
    c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
}

#[inline]
pub fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

#[inline]
pub fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp01((x - e0) / (e1 - e0));
    t * t * (3.0 - 2.0 * t)
}

pub fn exp2(x: f32) -> f32 {
    let x = x.clamp(-125.0, 125.0);
    let i = x.floor();
    let f = x - i;
    let p = 1.0 + f * (0.693_147_2 + f * (0.240_226_5 + f * (0.055_504_1 + f * (0.009_618_1 + f * 0.001_333_4))));
    p * f32::from_bits(((i as i32 + 127) as u32) << 23)
}

pub fn log2(x: f32) -> f32 {
    let x = x.max(1e-30);
    let bits = x.to_bits();
    let mut e = ((bits >> 23) & 0xff) as i32 - 127;
    let mut m = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    if m > 1.414_213_5 {
        m *= 0.5;
        e += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let s = t * (2.0 + t2 * (0.666_666_7 + t2 * (0.4 + t2 * (0.285_714_3 + t2 * 0.222_222_2))));
    e as f32 + s * 1.442_695
}

#[inline]
pub fn powf(x: f32, y: f32) -> f32 {
    if x <= 0.0 {
        0.0
    } else {
        exp2(y * log2(x))
    }
}

#[inline]
pub fn exp(x: f32) -> f32 {
    exp2(x * 1.442_695)
}

pub fn sin(x: f32) -> f32 {
    let mut x = x - TAU * (x / TAU).round();
    if x > PI * 0.5 {
        x = PI - x;
    } else if x < -PI * 0.5 {
        x = -PI - x;
    }
    let x2 = x * x;
    x * (1.0 + x2 * (-0.166_666_67 + x2 * (0.008_333_333 + x2 * (-0.000_198_412_7 + x2 * 0.000_002_755_732))))
}

#[inline]
pub fn cos(x: f32) -> f32 {
    sin(x + PI * 0.5)
}

#[inline]
pub fn rad(d: f32) -> f32 {
    d * (PI / 180.0)
}

#[inline]
pub fn hash(a: u32, b: u32, c: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9e37_79b1) ^ b.wrapping_mul(0x85eb_ca77) ^ c.wrapping_mul(0xc2b2_ae3d) ^ 0x27d4_eb2f;
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    h
}

#[inline]
pub fn unit(h: u32) -> f32 {
    (h >> 8) as f32 * (1.0 / 16_777_216.0)
}

pub fn vnoise(x: f32, y: f32, seed: u32) -> f32 {
    let fx = x.floor();
    let fy = y.floor();
    let (i, j) = (fx as i32, fy as i32);
    let tx = x - fx;
    let ty = y - fy;
    let sx = tx * tx * (3.0 - 2.0 * tx);
    let sy = ty * ty * (3.0 - 2.0 * ty);
    let h = |a: i32, b: i32| unit(hash(a as u32, b as u32, seed));
    let a = h(i, j);
    let b = h(i + 1, j);
    let c = h(i, j + 1);
    let d = h(i + 1, j + 1);
    let top = a + (b - a) * sx;
    let bot = c + (d - c) * sx;
    top + (bot - top) * sy
}

pub fn fbm(x: f32, y: f32, oct: u32, seed: u32) -> f32 {
    let mut s = 0.0;
    let mut a = 0.5;
    let mut f = 1.0;
    let mut tot = 0.0;
    for o in 0..oct {
        s += a * vnoise(x * f + o as f32 * 17.3, y * f - o as f32 * 9.1, seed.wrapping_add(o));
        tot += a;
        a *= 0.5;
        f *= 2.03;
    }
    s / tot
}
