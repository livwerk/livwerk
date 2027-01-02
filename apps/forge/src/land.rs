use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Plan {
    pub n: usize,
    pub size: f32,
    pub seed: u32,
    pub height: f32,
    pub shape: Shape,
    pub sea: f32,
    pub erode: f32,
    pub rough: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Shape {
    Hills,
    Island,
    Valley,
    Cliffs,
}

fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ s.wrapping_mul(0xcb1a_b31f);
    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ h >> 12).wrapping_mul(0x297a_2d39);
    ((h ^ h >> 15) >> 8) as f32 / 16_777_216.0
}

pub fn wave(x: f32, y: f32, s: u32) -> f32 {
    let (a, b) = (x.floor(), y.floor());
    let (u, v) = (x - a, y - b);
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let slope = |i: i32, j: i32, dx: f32, dy: f32| {
        let t = hash(i, j, s) * 2.0 * fm::PIF;
        fm::cosf(t) * dx + fm::sinf(t) * dy
    };
    let (i, j, p, q) = (a as i32, b as i32, ease(u), ease(v));
    let top = slope(i, j, u, v) * (1.0 - p) + slope(i + 1, j, u - 1.0, v) * p;
    let low = slope(i, j + 1, u, v - 1.0) * (1.0 - p) + slope(i + 1, j + 1, u - 1.0, v - 1.0) * p;
    (top * (1.0 - q) + low * q) * 1.41
}

fn many(mut x: f32, mut y: f32, s: u32, steps: u32, keep: f32, ridge: bool) -> f32 {
    let (mut sum, mut amp, mut all, mut last) = (0.0, 1.0, 0.0, 1.0);
    for k in 0..steps {
        let w = wave(x, y, s + k * 17);
        let w = if ridge { let r = 1.0 - w.abs() * 1.6; let r = r.max(0.0).powi(2) * last; last = (r * 1.6).clamp(0.0, 1.0); r } else { w * 0.5 + 0.5 };
        sum += w * amp;
        all += amp;
        amp *= keep;
        (x, y) = (x * 1.62 - y * 1.21 + 3.1, x * 1.21 + y * 1.62 - 7.7);
    }
    sum / all
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn raise(p: &Plan) -> Vec<f32> {
    let (n, s) = (p.n, p.seed.wrapping_mul(7919));
    let long = p.size * 0.42;
    crate::par::rows(n as u32, &|j| (0..n).map(|i| {
        let (x, z) = ((i as f32 / (n - 1) as f32 - 0.5) * p.size, (j as f32 / (n - 1) as f32 - 0.5) * p.size);
        let (u, v) = (x / long, z / long);
        let (wx, wz) = (wave(u * 1.3 + 9.0, v * 1.3, s + 91) * 0.35, wave(u * 1.3, v * 1.3 + 5.0, s + 92) * 0.35);
        let (u, v) = (u + wx, v + wz);
        let soft = many(u * 1.1, v * 1.1, s, 6, 0.46, false);
        let peak = many(u * 0.9 + 4.0, v * 0.9, s + 50, 6, 0.5, true);
        let r = fm::sqrtf(x * x + z * z) / (p.size * 0.5);
        let edge = r + wave(u * 1.6, v * 1.6, s + 33) * 0.22 + wave(u * 4.1, v * 4.1, s + 34) * 0.07;
        let high = p.height;
        match p.shape {
            Shape::Hills => (soft * (1.0 - p.rough) + peak * p.rough) * high,
            Shape::Island => {
                let land = smooth(0.86, 0.3, edge);
                p.sea + (land * 1.25 - 0.22) * high * (0.35 + 0.65 * (soft * (1.0 - p.rough) + peak * p.rough)) - smooth(0.72, 1.0, edge) * high * 0.22
            }
            Shape::Valley => {
                let run = (x / p.size * 2.0 + wave(v * 0.8, 3.0, s + 12) * 0.35 + wave(v * 2.1, 8.0, s + 13) * 0.08).abs();
                let bank = smooth(0.04, 0.85, run);
                (bank * (0.35 + 0.9 * peak) + soft * 0.1 * smooth(0.02, 0.2, run)) * high
            }
            Shape::Cliffs => {
                let d = (0.66 - edge) * p.size * 0.5;
                let wall = smooth(0.0, 7.0 + 5.0 * soft, d) * (0.55 + 0.3 * many(u * 3.0, v * 3.0, s + 71, 3, 0.5, false));
                let top = smooth(4.0, p.size * 0.3, d) * (0.3 * soft + 0.25 * peak * p.rough);
                p.sea + (wall + top) * high - smooth(2.5, -7.0, d) * (3.0 + high * 0.08) - smooth(0.0, -p.size * 0.16, d) * (4.0 + high * 0.3)
            }
        }
    }).collect::<Vec<_>>()).into_iter().flatten().collect()
}

pub fn wash(h: &mut [f32], p: &Plan) -> Vec<f32> {
    let n = p.n;
    let (step, mut state) = (p.size / (n - 1) as f32, p.seed.wrapping_mul(2_654_435_761) | 1);
    let mut dice = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 8) as f32 / 16_777_216.0
    };
    let mut laid = vec![0f32; n * n];
    let drops = (n * n) as f32 * 0.9 * p.erode;
    let brush: Vec<(i32, i32, f32)> = {
        let all: Vec<(i32, i32, f32)> = (-3..=3).flat_map(|y| (-3..=3).map(move |x| (x, y, (1.0 - fm::sqrtf((x * x + y * y) as f32) / 3.2).max(0.0)))).filter(|b| b.2 > 0.0).collect();
        let sum: f32 = all.iter().map(|b| b.2).sum();
        all.into_iter().map(|(x, y, w)| (x, y, w / sum)).collect()
    };
    let top = (n - 2) as f32;
    for _ in 0..drops as usize {
        let (mut x, mut y) = (1.0 + dice() * (top - 2.0), 1.0 + dice() * (top - 2.0));
        let (mut dx, mut dy, mut pace, mut water, mut load) = (0f32, 0f32, 1f32, 1f32, 0f32);
        for _ in 0..48 {
            let (i, j) = (x as usize, y as usize);
            let (u, v, at) = (x - i as f32, y - j as f32, j * n + i);
            let (a, b, c, d) = (h[at], h[at + 1], h[at + n], h[at + n + 1]);
            let (gx, gy) = ((b - a) * (1.0 - v) + (d - c) * v, (c - a) * (1.0 - u) + (d - b) * u);
            let here = a * (1.0 - u) * (1.0 - v) + b * u * (1.0 - v) + c * (1.0 - u) * v + d * u * v;
            (dx, dy) = (dx * 0.05 - gx * 0.95, dy * 0.05 - gy * 0.95);
            let long = fm::sqrtf(dx * dx + dy * dy);
            if long < 1e-6 {
                break;
            }
            (dx, dy) = (dx / long, dy / long);
            (x, y) = (x + dx, y + dy);
            if x < 1.0 || y < 1.0 || x >= top || y >= top || here < p.sea - 2.0 {
                break;
            }
            let (i2, j2) = (x as usize, y as usize);
            let (u2, v2, at2) = (x - i2 as f32, y - j2 as f32, j2 * n + i2);
            let next = h[at2] * (1.0 - u2) * (1.0 - v2) + h[at2 + 1] * u2 * (1.0 - v2) + h[at2 + n] * (1.0 - u2) * v2 + h[at2 + n + 1] * u2 * v2;
            let fall = next - here;
            let room = (-fall / step).max(0.01) * pace * water * 4.0 * step;
            if load > room || fall > 0.0 {
                let put = if fall > 0.0 { fall.min(load) } else { (load - room) * 0.3 };
                load -= put;
                for (o, w) in [(0, (1.0 - u) * (1.0 - v)), (1, u * (1.0 - v)), (n, (1.0 - u) * v), (n + 1, u * v)] {
                    h[at + o] += put * w;
                    laid[at + o] += put * w;
                }
            } else {
                let take = ((room - load) * 0.3).min(-fall);
                for (bx, by, w) in &brush {
                    let (bi, bj) = (i as i32 + bx, j as i32 + by);
                    if bi >= 0 && bj >= 0 && (bi as usize) < n && (bj as usize) < n {
                        h[bj as usize * n + bi as usize] -= take * w;
                    }
                }
                load += take;
            }
            pace = fm::sqrtf((pace * pace - fall / step * 4.0).max(0.01)).min(6.0);
            water *= 0.985;
        }
    }
    for _ in 0..3 {
        let was = h.to_vec();
        for y in 1..n - 1 {
            for x in 1..n - 1 {
                let i = y * n + x;
                let near = (was[i - 1] + was[i + 1] + was[i - n] + was[i + n]) * 0.25;
                h[i] += (near - was[i]) * 0.8 * smooth(0.02, 0.25, laid[i] / step);
            }
        }
    }
    laid
}

pub fn plunge(h: &mut [f32], p: &Plan) {
    if p.shape == Shape::Cliffs {
        for y in h.iter_mut() {
            let d = *y - p.sea;
            *y -= 8.0 * smooth(9.0, 1.0, d);
        }
    }
}

pub fn crag(pos: &[V3], nrm: &[V3], p: &Plan) -> Vec<V3> {
    let step = p.size / (p.n - 1) as f32;
    let deep = (step * 1.5).min(p.height * 0.06);
    let s = p.seed + 200;
    pos.iter().zip(nrm).map(|(q, m)| {
        let k = smooth(0.88, 0.66, m[1]);
        if k <= 0.0 {
            return *q;
        }
        let [x, y, z] = *q;
        let bend = wave(x * 0.045, z * 0.045, s) * 2.6;
        let t = y * 0.62 + bend + wave(x * 0.3, z * 0.3, s + 1) * 0.35;
        let bed = t - t.floor();
        let shelf = smooth(0.0, 0.16, bed) * (1.0 - bed * 0.75) * (0.55 + 0.45 * hash(t.floor() as i32, 7, s));
        let side = x * m[2] - z * m[0];
        let split = (1.0 - (wave(side * 0.34, y * 0.1 + t.floor() * 3.3, s + 2) * 2.2).abs()).max(0.0).powi(3);
        let lump = wave(x * 0.55 + y * 0.4, z * 0.55 - y * 0.5, s + 3);
        let out = k * deep * (shelf * 1.1 - split * 1.2 + lump * 0.6 - 0.3);
        let flat = fm::sqrtf(m[0] * m[0] + m[2] * m[2]).max(1e-4);
        [x + m[0] / flat * out, y + (shelf - 0.5) * 0.3 * k * deep, z + m[2] / flat * out]
    }).collect()
}

pub fn facing(pos: &[V3], n: usize) -> Vec<V3> {
    let at = |x: usize, z: usize| pos[z * n + x];
    (0..n * n).map(|i| {
        let (x, z) = (i % n, i / n);
        norm(cross(sub(at(x, (z + 1).min(n - 1)), at(x, z.saturating_sub(1))), sub(at((x + 1).min(n - 1), z), at(x.saturating_sub(1), z))))
    }).collect()
}

pub fn colors(h: &[f32], laid: &[f32], nrm: &[V3], p: &Plan, tint: &[V3; 4], snow: f32) -> Vec<[u8; 4]> {
    let n = p.n;
    let [grass, rock, sand, white] = *tint;
    (0..n * n).map(|i| {
        let (x, z) = ((i % n) as f32, (i / n) as f32);
        let steep = 1.0 - nrm[i][1];
        let a = wave(x * 0.11, z * 0.11, p.seed + 5) * 0.5 + 0.5;
        let b = wave(x * 0.37, z * 0.37, p.seed + 6) * 0.5 + 0.5;
        let y = h[i] - p.sea;
        let mut c = lerp(mul(grass, 0.72), mul(grass, 1.25), a * 0.7 + b * 0.3);
        c = lerp(c, mul(add(grass, [0.1, 0.05, 0.0]), 0.95), smooth(0.5, 0.85, a) * 0.6);
        c = lerp(c, mul(sand, 0.8), smooth(0.02, 0.5, laid[i]) * 0.35);
        let stone = mul(lerp(mul(rock, 0.68), mul(rock, 1.2), b), 0.85 + 0.3 * (fm::sinf(h[i] * 3.9 + wave(x * 0.03, z * 0.03, p.seed + 7) * 9.0) * 0.5 + 0.5));
        c = lerp(c, stone, smooth(0.14, 0.27, steep + (b - 0.5) * 0.08));
        if p.shape != Shape::Hills && p.shape != Shape::Valley {
            c = lerp(c, mul(sand, 0.85 + 0.25 * b), smooth(2.2 + a * 1.6, 0.9, y) * smooth(0.3, 0.16, steep));
            c = mul(c, 1.0 - 0.45 * smooth(1.3 + a * 0.8, 0.2, y));
        }
        c = lerp(c, white, smooth(snow - 4.0, snow + 4.0, h[i] + b * 6.0) * smooth(0.42, 0.24, steep));
        let q = c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        [q[0], q[1], q[2], 255]
    }).collect()
}
