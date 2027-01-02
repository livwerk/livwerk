use crate::par::rows;
use std::f64::consts::TAU;

const N: usize = 256;
const CELLS: usize = N * N;
const G: f64 = 9.81;
const LEVELS: usize = 7;
const PAST: [f32; 4] = [0.0, 0.7, 1.5, 2.6];

type C = [f32; 2];

pub struct Tide {
    pub high: f32,
    sizes: [f32; 3],
    still: Vec<[f32; 4]>,
    chop: f32,
    foam: f32,
}

pub struct Swell {
    sizes: [f32; 3],
    maps: Vec<Vec<Vec<[f32; 4]>>>,
}

fn jonswap(w: f64, peak: f64, gamma: f64) -> f64 {
    if w < 1e-4 {
        return 0.0;
    }
    let d = (w - peak) / (if w <= peak { 0.07 } else { 0.09 } * peak);
    G * G / w.powi(5) * (-1.25 * (peak / w).powi(4)).exp() * gamma.powf((-0.5 * d * d).exp())
}

fn turn(a: f64, b: f64) -> f64 {
    let d = (a - b) / TAU;
    (d - (d + 0.5).floor()) * TAU
}

fn fan(theta: f64, sharp: f64) -> f64 {
    (theta / 2.0).cos().abs().max(1e-6).powf(2.0 * sharp)
}

fn mul(a: C, b: C) -> C {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

fn line(a: &mut [C], w: &[C]) {
    let n = a.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            a.swap(i, j);
        }
    }
    let mut half = 1;
    while half < n {
        for start in (0..n).step_by(half * 2) {
            for k in 0..half {
                let t = mul(a[start + half + k], w[k * (n / 2 / half)]);
                let u = a[start + k];
                (a[start + k], a[start + half + k]) = ([u[0] + t[0], u[1] + t[1]], [u[0] - t[0], u[1] - t[1]]);
            }
        }
        half *= 2;
    }
}

fn square(mut a: Vec<C>) -> Vec<C> {
    let w: Vec<C> = (0..N / 2).map(|k| { let (s, c) = (TAU * k as f64 / N as f64).sin_cos(); [c as f32, s as f32] }).collect();
    a.chunks_exact_mut(N).for_each(|r| line(r, &w));
    let mut col = vec![[0f32; 2]; N];
    for x in 0..N {
        (0..N).for_each(|z| col[z] = a[z * N + x]);
        line(&mut col, &w);
        (0..N).for_each(|z| { let s = if (x + z) & 1 == 1 { -1.0 } else { 1.0 }; a[z * N + x] = [col[z][0] * s, col[z][1] * s] });
    }
    a
}

impl Tide {
    pub fn new(waves: &[[f64; 3]], wind: f64, toward: f64, chop: f32, foam: f32) -> Tide {
        let long = waves.iter().map(|w| TAU / w[0].hypot(w[1])).fold(0.0, f64::max);
        let high = 4.0 * (waves.iter().map(|w| w[2] * w[2]).sum::<f64>() / 2.0).sqrt();
        let wide = (long * 5.0).clamp(60.0, 640.0);
        let sizes = [wide, wide / 6.13, wide / 41.7];
        let edge = [0.0, TAU / sizes[1] * 4.0, TAU / sizes[2] * 4.0, f64::INFINITY];
        let roll = (G * TAU / long).sqrt();
        let peak = (22.0 * (G * G / (wind.max(0.5) * 60000.0)).cbrt()).max(roll);
        let ladder: Vec<(f64, f64)> = (0..48).map(|k| { let s = 60f64.powf(k as f64 / 47.0) * 0.5; (s, (0..180).map(|k| fan((k as f64 + 0.5) / 180.0 * TAU - TAU / 2.0, s) * TAU / 180.0).sum()) }).collect();
        let near = |s: f64| ladder.iter().copied().reduce(|a, b| if (b.0 - s).abs() < (a.0 - s).abs() { b } else { a }).unwrap_or((1.0, 1.0));
        let (s2, sum2) = near(26.0);
        let raw: Vec<[f64; 2]> = rows((3 * N) as u32, &|r| {
            let (b, z) = (r as usize / N, r as usize % N);
            let dk = TAU / sizes[b];
            (0..N).map(|x| {
                let (kx, kz) = ((x as f64 - 128.0) * dk, (z as f64 - 128.0) * dk);
                let k = kx.hypot(kz);
                if x == 0 || z == 0 || k < dk * 0.5 || k < edge[b] || k >= edge[b + 1] {
                    return [0.0; 2];
                }
                let w = (G * k).sqrt();
                let (part, theta, q) = (0.5 * G / w / k * dk * dk, kx.atan2(kz), w / peak);
                let (sharp, sum) = near(if q < 1.0 { 6.97 * q.powf(4.06) } else { 9.77 * q.powf(-2.1) }.clamp(0.5, 30.0));
                [jonswap(w, peak, 3.3) * fan(turn(theta, toward), sharp) / sum * part * (-(k * 0.012).powi(2)).exp(), jonswap(w, roll, 8.0) * fan(turn(theta, toward + 0.5), s2) / sum2 * part]
            }).collect::<Vec<_>>()
        }).concat();
        let fit = |want: f64, k: usize| { let have: f64 = raw.iter().map(|r| r[k]).sum(); if have > 0.0 { want * want / 16.0 / have } else { 0.0 } };
        let gain = [fit(high * 0.85, 0), fit(high * 0.5, 1)];
        let mut state = 7u32.wrapping_mul(0x9E37_79B1);
        let mut dice = || {
            state = state.wrapping_add(0x6D2B_79F5);
            let mut t = (state ^ state >> 15).wrapping_mul(1 | state);
            t = t.wrapping_add((t ^ t >> 7).wrapping_mul(61 | t)) ^ t;
            (t ^ t >> 14) as f64 / 4_294_967_296.0
        };
        let amp: Vec<C> = raw.iter().map(|q| {
            let (r, a) = ((-2.0 * dice().max(1e-7).ln()).sqrt(), dice() * TAU);
            let s = ((q[0] * gain[0] + q[1] * gain[1]).max(0.0) * 0.5).sqrt() * std::f64::consts::FRAC_1_SQRT_2;
            [(r * a.cos() * s) as f32, (r * a.sin() * s) as f32]
        }).collect();
        let still = (0..3 * CELLS).map(|i| {
            let (b, z, x) = (i / CELLS, i / N % N, i % N);
            let back = (b * N + (N - z) % N) * N + (N - x) % N;
            [amp[i][0], amp[i][1], amp[back][0], -amp[back][1]]
        }).collect();
        Tide { high: high as f32, sizes: sizes.map(|s| s as f32), still, chop: chop * 1.1, foam: if foam > 0.0 { 0.3 + 0.36 * foam } else { -10.0 } }
    }

    fn field(&self, b: usize, t: f32, part: usize) -> Vec<C> {
        square((0..CELLS).map(|i| {
            let dk = TAU as f32 / self.sizes[b];
            let (kx, kz) = ((i % N) as f32 * dk - 128.0 * dk, (i / N) as f32 * dk - 128.0 * dk);
            let k = kx.hypot(kz).max(1e-6);
            let (s, c) = ((G * k as f64).sqrt() * t as f64).sin_cos();
            let a = self.still[b * CELLS + i];
            let (p, q) = (mul([a[0], a[1]], [c as f32, -s as f32]), mul([a[2], a[3]], [c as f32, s as f32]));
            let h = [p[0] + q[0], p[1] + q[1]];
            let (nx, nz, ih) = (kx / k, kz / k, [-h[1], h[0]]);
            match part {
                0 => [ih[0] * nx - ih[1] * nz, ih[1] * nx + ih[0] * nz],
                1 => [h[0] + h[1] * kx * nz, h[1] - h[0] * kx * nz],
                _ => [-h[0] * kx * nx + h[1] * kz * nz, -h[1] * kx * nx - h[0] * kz * nz],
            }
        }).collect())
    }

    pub fn at(&self, t: f32) -> Swell {
        let jobs: Vec<(usize, f32, usize)> = (0..3).flat_map(|b| std::iter::once((b, t, 0)).chain(PAST.iter().flat_map(move |p| [(b, t - p, 1), (b, t - p, 2)]))).collect();
        let done = rows(jobs.len() as u32, &|i| { let (b, t, part) = jobs[i as usize]; self.field(b, t, part) });
        let each = 1 + 2 * PAST.len();
        let maps = (0..3).map(|b| {
            let of = &done[b * each..(b + 1) * each];
            let first: Vec<[f32; 4]> = (0..CELLS).map(|i| {
                let foam = PAST.iter().enumerate().map(|(k, age)| {
                    let (h, j) = (of[1 + 2 * k][i], of[2 + 2 * k][i]);
                    let fold = (1.0 + self.chop * j[0]) * (1.0 + self.chop * j[1]) - self.chop * self.chop * h[1] * h[1];
                    ((self.foam - fold) * 1.6).clamp(0.0, 1.0) * (-age / 2.6).exp()
                }).fold(0f32, f32::max);
                [of[0][i][0] * self.chop, of[1][i][0], of[0][i][1] * self.chop, foam]
            }).collect();
            let mut levels = vec![first];
            for l in 1..LEVELS {
                let (was, n) = (&levels[l - 1], N >> l);
                let next = (0..n * n).map(|i| { let c = i / n * 4 * n + i % n * 2; std::array::from_fn(|k| (was[c][k] + was[c + 1][k] + was[c + 2 * n][k] + was[c + 2 * n + 1][k]) * 0.25) }).collect();
                levels.push(next);
            }
            levels
        }).collect();
        Swell { sizes: self.sizes, maps }
    }
}

impl Swell {
    pub fn sample(&self, x: f32, z: f32, gap: f32) -> [f32; 4] {
        let mut out = [0f32; 4];
        for (b, levels) in self.maps.iter().enumerate() {
            let size = self.sizes[b];
            let level = (gap * N as f32 / size).max(1.0).log2();
            let base = level as usize;
            for (l, w) in [(base, 1.0 - level.fract()), (base + 1, level.fract())] {
                if l >= LEVELS || w <= 0.0 {
                    continue;
                }
                let n = N >> l;
                let (u, v) = ((x / size).rem_euclid(1.0) * n as f32 - 0.5, (z / size).rem_euclid(1.0) * n as f32 - 0.5);
                let (i, j) = (u.floor(), v.floor());
                let (fx, fz) = (u - i, v - j);
                let at = |a: f32, b: f32| &levels[l][(b as i32).rem_euclid(n as i32) as usize * n + (a as i32).rem_euclid(n as i32) as usize];
                let corner = [(at(i, j), (1.0 - fx) * (1.0 - fz)), (at(i + 1.0, j), fx * (1.0 - fz)), (at(i, j + 1.0), (1.0 - fx) * fz), (at(i + 1.0, j + 1.0), fx * fz)];
                let c: [f32; 4] = std::array::from_fn(|k| corner.iter().map(|(t, w)| t[k] * w).sum::<f32>() * w);
                (0..3).for_each(|k| out[k] += c[k]);
                out[3] = out[3].max(c[3] * if b == 2 { 0.55 } else { 1.0 });
            }
        }
        out
    }
}
