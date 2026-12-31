use super::rng::{hash2, hash3, unit};
use engine_core_base::fm;

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn grad2(h: u32, x: f32, y: f32) -> f32 {
    match h & 7 {
        0 => x,
        1 => -x,
        2 => y,
        3 => -y,
        4 => (x + y) * 0.707_106_8,
        5 => (x - y) * 0.707_106_8,
        6 => (-x + y) * 0.707_106_8,
        _ => (-x - y) * 0.707_106_8,
    }
}

#[inline]
fn grad3(h: u32, x: f32, y: f32, z: f32) -> f32 {
    match h & 15 {
        0 => x + y,
        1 => -x + y,
        2 => x - y,
        3 => -x - y,
        4 => x + z,
        5 => -x + z,
        6 => x - z,
        7 => -x - z,
        8 => y + z,
        9 => -y + z,
        10 => y - z,
        11 => -y - z,
        12 => x + y,
        13 => -y + z,
        14 => -x + y,
        _ => -y - z,
    }
}

pub fn perlin2(x: f32, y: f32, seed: u32) -> f32 {
    let (fx, fy) = (fm::floorf(x), fm::floorf(y));
    let (ix, iy) = (fx as i32, fy as i32);
    let (dx, dy) = (x - fx, y - fy);
    let (u, v) = (fade(dx), fade(dy));
    let a = grad2(hash2(ix, iy, seed), dx, dy);
    let b = grad2(hash2(ix + 1, iy, seed), dx - 1.0, dy);
    let c = grad2(hash2(ix, iy + 1, seed), dx, dy - 1.0);
    let d = grad2(hash2(ix + 1, iy + 1, seed), dx - 1.0, dy - 1.0);
    lerp(lerp(a, b, u), lerp(c, d, u), v) * 1.414_213_5
}

pub fn perlin2_tile(x: f32, y: f32, px: i32, py: i32, seed: u32) -> f32 {
    let (fx, fy) = (fm::floorf(x), fm::floorf(y));
    let (ix, iy) = (fx as i32, fy as i32);
    let (dx, dy) = (x - fx, y - fy);
    let (u, v) = (fade(dx), fade(dy));
    let w = |i: i32, n: i32| i.rem_euclid(n.max(1));
    let (x0, x1, y0, y1) = (w(ix, px), w(ix + 1, px), w(iy, py), w(iy + 1, py));
    let a = grad2(hash2(x0, y0, seed), dx, dy);
    let b = grad2(hash2(x1, y0, seed), dx - 1.0, dy);
    let c = grad2(hash2(x0, y1, seed), dx, dy - 1.0);
    let d = grad2(hash2(x1, y1, seed), dx - 1.0, dy - 1.0);
    lerp(lerp(a, b, u), lerp(c, d, u), v) * 1.414_213_5
}

pub fn perlin3(x: f32, y: f32, z: f32, seed: u32) -> f32 {
    let (fx, fy, fz) = (fm::floorf(x), fm::floorf(y), fm::floorf(z));
    let (ix, iy, iz) = (fx as i32, fy as i32, fz as i32);
    let (dx, dy, dz) = (x - fx, y - fy, z - fz);
    let (u, v, w) = (fade(dx), fade(dy), fade(dz));
    let g = |i: i32, j: i32, k: i32| grad3(hash3(ix + i, iy + j, iz + k, seed), dx - i as f32, dy - j as f32, dz - k as f32);
    let x00 = lerp(g(0, 0, 0), g(1, 0, 0), u);
    let x10 = lerp(g(0, 1, 0), g(1, 1, 0), u);
    let x01 = lerp(g(0, 0, 1), g(1, 0, 1), u);
    let x11 = lerp(g(0, 1, 1), g(1, 1, 1), u);
    lerp(lerp(x00, x10, v), lerp(x01, x11, v), w)
}

pub fn fbm2(x: f32, y: f32, seed: u32, octaves: u32, gain: f32) -> f32 {
    let (mut sum, mut amp, mut norm, mut f) = (0.0f32, 1.0f32, 0.0f32, 1.0f32);
    for o in 0..octaves {
        sum += perlin2(x * f, y * f, seed.wrapping_add(o.wrapping_mul(0x9e37_79b9))) * amp;
        norm += amp;
        amp *= gain;
        f *= 2.0;
    }
    sum / norm
}

pub fn fbm3(x: f32, y: f32, z: f32, seed: u32, octaves: u32, gain: f32) -> f32 {
    let (mut sum, mut amp, mut norm, mut f) = (0.0f32, 1.0f32, 0.0f32, 1.0f32);
    for o in 0..octaves {
        sum += perlin3(x * f, y * f, z * f, seed.wrapping_add(o.wrapping_mul(0x9e37_79b9))) * amp;
        norm += amp;
        amp *= gain;
        f *= 2.0;
    }
    sum / norm
}

pub fn fbm2_tile(x: f32, y: f32, period: i32, seed: u32, octaves: u32, gain: f32) -> f32 {
    let (mut sum, mut amp, mut norm, mut f, mut p) = (0.0f32, 1.0f32, 0.0f32, 1.0f32, period);
    for o in 0..octaves {
        sum += perlin2_tile(x * f, y * f, p, p, seed.wrapping_add(o.wrapping_mul(0x9e37_79b9))) * amp;
        norm += amp;
        amp *= gain;
        f *= 2.0;
        p *= 2;
    }
    sum / norm
}

pub fn ridged3(x: f32, y: f32, z: f32, seed: u32, octaves: u32, gain: f32) -> f32 {
    let (mut sum, mut amp, mut norm, mut f) = (0.0f32, 1.0f32, 0.0f32, 1.0f32);
    for o in 0..octaves {
        let n = 1.0 - fm::absf(perlin3(x * f, y * f, z * f, seed.wrapping_add(o.wrapping_mul(0x85eb_ca6b))));
        sum += n * n * amp;
        norm += amp;
        amp *= gain;
        f *= 2.0;
    }
    sum / norm
}

pub fn cell2(x: f32, y: f32, seed: u32) -> (f32, f32, u32) {
    let (fx, fy) = (fm::floorf(x), fm::floorf(y));
    let (ix, iy) = (fx as i32, fy as i32);
    let (mut f1, mut f2, mut id) = (9.0f32, 9.0f32, 0u32);
    for j in -1..=1 {
        for i in -1..=1 {
            let h = hash2(ix + i, iy + j, seed);
            let px = (ix + i) as f32 + unit(h);
            let py = (iy + j) as f32 + unit(h.wrapping_mul(0x2c1b_3c6d) ^ 0x297a_2d39);
            let (dx, dy) = (px - x, py - y);
            let d = fm::sqrtf(dx * dx + dy * dy);
            if d < f1 {
                (f2, f1, id) = (f1, d, h);
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    (f1, f2, id)
}
