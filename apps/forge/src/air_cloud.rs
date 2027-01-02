use crate::air::{Flat, Sky, dome_dir, dome_uv, smooth};
use engine_core_base::fm;
use engine_core_mesh::v::*;

const SIDE: usize = 128;
const FIELD: usize = 1024;
const WIDE: f32 = 72000.0;
const DOME: (usize, usize) = (2048, 320);
const PI: f32 = fm::PIF;

type V4 = [f32; 4];

fn seed3(c: [i32; 3], n: i32, k: u32) -> V3 {
    let m = c.map(|x| x.rem_euclid(n) as u32);
    let mut v = [m[0].wrapping_mul(1664525), m[1].wrapping_mul(22695477), m[2].wrapping_mul(48271)].map(|x| x.wrapping_add(1013904223u32.wrapping_add(k * 7919)));
    let stir = |v: &mut [u32; 3]| {
        v[0] = v[0].wrapping_add(v[1].wrapping_mul(v[2]));
        v[1] = v[1].wrapping_add(v[2].wrapping_mul(v[0]));
        v[2] = v[2].wrapping_add(v[0].wrapping_mul(v[1]));
    };
    stir(&mut v);
    v = v.map(|x| x ^ x >> 16);
    stir(&mut v);
    v.map(|x| (x >> 8) as f32 / 16777216.0)
}

fn cells(p: V3, n: i32, k: u32) -> f32 {
    let q = mul(p, n as f32);
    let c = q.map(|x| x.floor() as i32);
    let f: V3 = std::array::from_fn(|i| q[i] - c[i] as f32);
    let mut best = 1f32;
    for i in 0..27 {
        let o = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1];
        let s = seed3([c[0] + o[0], c[1] + o[1], c[2] + o[2]], n, k);
        let d: V3 = std::array::from_fn(|j| o[j] as f32 + s[j] - f[j]);
        best = best.min(dot(d, d));
    }
    1.0 - fm::sqrtf(best)
}

fn waves(p: V3, n: i32, k: u32) -> f32 {
    let q = mul(p, n as f32);
    let c = q.map(|x| x.floor() as i32);
    let f: V3 = std::array::from_fn(|i| q[i] - c[i] as f32);
    let u = f.map(|f| f * f * f * (f * (f * 6.0 - 15.0) + 10.0));
    (0..8).map(|i| {
        let o = [i & 1, i >> 1 & 1, i >> 2];
        let g = seed3([c[0] + o[0], c[1] + o[1], c[2] + o[2]], n, k).map(|x| x * 2.0 - 1.0);
        let w = (0..3).map(|j| if o[j] == 1 { u[j] } else { 1.0 - u[j] }).product::<f32>();
        (0..3).map(|j| g[j] * (f[j] - o[j] as f32)).sum::<f32>() * w
    }).sum()
}

fn puffs(p: V3, n: i32, k: u32) -> f32 {
    cells(p, n, k) * 0.625 + cells(p, n * 2, k + 1) * 0.25 + cells(p, n * 4, k + 2) * 0.125
}

struct Body(Vec<[u8; 4]>);

impl Body {
    fn grow() -> Body {
        let rows = crate::par::rows((SIDE * SIDE) as u32, &|i| {
            let (y, z) = (i as usize % SIDE, i as usize / SIDE);
            (0..SIDE).map(|x| {
                let p = [x, y, z].map(|v| (v as f32 + 0.5) / SIDE as f32);
                let (mut w, mut a, mut n) = (0f32, 1f32, 4);
                for k in 0..6 {
                    w += waves(p, n, k) * a;
                    a *= 0.55;
                    n *= 2;
                }
                let (soft, low) = ((w * 0.75 + 0.5).clamp(0.0, 1.0), puffs(p, 4, 11));
                let mixed = ((soft - (low - 1.0) * 0.6) / (1.0 + 0.6 * (1.0 - low))).clamp(0.0, 1.0);
                [(mixed + soft * low * 1.6) * 0.5, puffs(p, 6, 23), puffs(p, 12, 37), soft].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
            }).collect::<Vec<_>>()
        });
        Body(rows.into_iter().flatten().collect())
    }

    fn at(&self, p: V3) -> V4 {
        let q = p.map(|x| (x - x.floor()) * SIDE as f32 - 0.5);
        let c = q.map(f32::floor);
        let f: V3 = std::array::from_fn(|k| q[k] - c[k]);
        let i = c.map(|x| (x as i32).rem_euclid(SIDE as i32) as usize);
        let j = i.map(|x| (x + 1) % SIDE);
        let get = |x: usize, y: usize, z: usize| self.0[(z * SIDE + y) * SIDE + x];
        let rows = [(i[1], i[2]), (j[1], i[2]), (i[1], j[2]), (j[1], j[2])].map(|(y, z)| {
            let (a, b) = (get(i[0], y, z), get(j[0], y, z));
            std::array::from_fn::<f32, 4, _>(|k| a[k] as f32 + (b[k] as f32 - a[k] as f32) * f[0])
        });
        std::array::from_fn(|k| {
            let (a, b) = (rows[0][k] + (rows[1][k] - rows[0][k]) * f[1], rows[2][k] + (rows[3][k] - rows[2][k]) * f[1]);
            (a + (b - a) * f[2]) / 255.0
        })
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn hg(c: f32, g: f32) -> f32 {
    (1.0 - g * g) / (4.0 * PI * fm::powf((1.0 + g * g - 2.0 * g * c).max(1e-4), 1.5))
}

fn grain(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(1664525).wrapping_add(y.wrapping_mul(22695477));
    h = (h ^ h >> 15).wrapping_mul(0x2c1b3c6d);
    h = (h ^ h >> 12).wrapping_mul(0x297a2d39);
    ((h ^ h >> 15) >> 8) as f32 / 16777216.0
}

pub struct Clouds<'a> {
    sky: &'a Sky,
    body: Body,
    field: Flat,
    shift: [f32; 2],
}

impl<'a> Clouds<'a> {
    pub fn dome(sky: &'a Sky) -> Option<Flat> {
        if sky.air.cover <= 0.0 && sky.air.veil <= 0.0 {
            return None;
        }
        let shift = [sky.air.seed * 7013.0, -sky.air.seed * 3301.0];
        let mut c = Clouds { sky, body: Body::grow(), field: Flat { w: 1, h: 1, px: vec![[0.0; 4]] }, shift };
        c.field = Flat::paint(FIELD, FIELD, &|u, v| {
            let q = [u * 2.0 - 1.0, v * 2.0 - 1.0];
            let k = fm::sqrtf(q[0] * q[0] + q[1] * q[1]);
            let p = [q[0] * k * WIDE + shift[0], q[1] * k * WIDE + shift[1]];
            let here = c.cover(p);
            let wide = (0..6).fold(here, |m, i| {
                let a = i as f32 * 1.047_197_6;
                m.max(c.cover([p[0] + fm::cosf(a) * 260.0, p[1] + fm::sinf(a) * 260.0]))
            });
            [here, wide, 0.0, 1.0]
        });
        Some(Flat::paint(DOME.0, DOME.1, &|u, v| c.march(dome_dir(u, v), grain((u * DOME.0 as f32) as u32, (v * DOME.1 as f32) as u32))))
    }

    fn cover(&self, q: [f32; 2]) -> f32 {
        let (s, a) = (1.0 / self.sky.air.size, self.sky.air.cover);
        let wide = self.body.at([q[0] * s * 0.075, q[1] * s * 0.075, 0.13])[3];
        let w = self.body.at([q[0] * s * 0.21, q[1] * s * 0.21, 0.77]);
        let warp = [(w[0] - 0.5) * 0.09, (w[1] - 0.5) * 0.09];
        let lump = self.body.at([q[0] * s * 0.3 + warp[0] + 0.71, q[1] * s * 0.3 + warp[1] + 0.71, 0.29]);
        let small = self.body.at([q[1] * s * 0.62 + warp[0], q[0] * s * 0.62 + warp[1], 0.53])[1];
        let n = lump[1] * 0.62 + small * 0.2 + (wide - 0.5) * 1.1 + 0.12;
        ((n - (0.86 - 0.62 * a - 0.5 * smooth(0.75, 1.0, a))) / 0.3).clamp(0.0, 1.0)
    }

    fn map(&self, p: [f32; 2]) -> (f32, f32) {
        let r = fm::sqrtf(p[0] * p[0] + p[1] * p[1]).max(1.0);
        let k = 0.5 / r * fm::sqrtf((r / WIDE).min(1.0));
        let c = self.field.at(0.5 + p[0] * k, 0.5 + p[1] * k, false);
        (c[0], c[1])
    }

    fn dense(&self, p: V3, alt: f32, c: f32, fine: bool, hard: f32) -> f32 {
        let a = &self.sky.air;
        let h = (alt - a.base) / a.height;
        if h <= -0.02 || h >= 1.0 || c <= 0.0 {
            return 0.0;
        }
        let rise = (0.05 + 0.85 * fm::powf(c, 1.15) - h) * 1.5;
        if rise <= -0.55 {
            return 0.0;
        }
        let s = 1.0 / a.size;
        let b = self.body.at([p[0] * s * 0.42, alt * s * 0.42 + 0.37, p[2] * s * 0.42]);
        let mut bump = (b[1] - 0.52) * 1.15 + (b[2] - 0.5) * 0.42;
        if fine {
            let e = self.body.at(mul([p[0] + alt * 0.21, alt * 1.07, p[2]], s * 1.63));
            let f = self.body.at(mul([p[0], alt, p[2] + alt * 0.13], s * 5.7));
            let billow = (e[1] - 0.48) * 0.62 + (e[2] - 0.48) * 0.36 + (f[1] - 0.48) * 0.24 + (f[2] - 0.48) * 0.14;
            let wisp = (0.5 - e[2]) * 0.3 + (0.5 - f[1]) * 0.3 + (0.5 - f[2]) * 0.16;
            bump += mix(wisp, billow, smooth(0.03, 0.17, h)) * a.fray * 2.6;
        }
        let grown = rise + bump * mix(0.6, 1.0, (h * 4.0).clamp(0.0, 1.0));
        let over = smooth(0.75, 1.0, a.cover);
        let under = h * 7.0 - 0.1 + (c - 0.42).min(mix(1.0, 0.1, over)) * 1.1 + bump * mix(0.7, 1.4, over) - over * 2.4 * b[3];
        let side = c * 2.0 - 0.2 + bump * 0.95;
        let d = (grown.min(side).min(under) * hard * mix(0.5, 1.6, (h * 3.0).clamp(0.0, 1.0) * smooth(0.06, 0.4, c))).clamp(0.0, 1.0) * smooth(-0.02, 0.03, h);
        d * mix(0.5, 1.0, (h * 2.2).clamp(0.0, 1.0)) * mix(0.18, 1.0, smooth(0.08, 0.6, c))
    }

    fn veil(&self, d: V3) -> (V3, f32) {
        let a = &self.sky.air;
        if a.veil <= 0.0 {
            return ([0.0; 3], 1.0);
        }
        let k = 8000.0 / (d[1] + 0.06).max(0.02);
        let q = [d[0] * k + self.shift[0] * 1.6, d[2] * k + self.shift[1] * 1.6];
        let r = [q[0] * 0.82 + q[1] * 0.57, -q[0] * 0.57 + q[1] * 0.82];
        let b = self.body.at([r[0] / 90000.0, r[1] / 90000.0, 0.21]);
        let bend = [b[0] - 0.5, b[1] - 0.5];
        let m = self.body.at([r[0] / 52000.0 + bend[0] * 0.16, r[1] / 17000.0 + bend[1] * 0.16, 0.47])[3];
        let n = self.body.at([r[0] / 31000.0 + bend[0] * 0.32, r[1] / 5200.0 + bend[1] * 0.32, 0.83])[3];
        let through = fm::expf(-smooth(0.56, 1.02, m * 0.62 + n * 0.44) * a.veil * smooth(0.02, 0.2, d[1]) * 0.8);
        let (c, see, top) = (dot(d, a.sun), self.sky.through(6368.0, a.sun[1]), self.sky.clear([0.0, 1.0, 0.0]));
        let lit = std::array::from_fn(|k| (see[k] * a.tint[k] * (hg(c, 0.75) * 0.75 + 0.06) + top[k] / a.power.max(1e-6) * 0.8) * (1.0 - through) * a.power * 1.6);
        (lit, through)
    }

    fn march(&self, d: V3, jit: f32) -> V4 {
        let a = &self.sky.air;
        let (sun, r0) = (a.sun, 6_360_000f64);
        let b = r0 * d[1] as f64;
        let reach_to = |h: f32| (-b + (b * b - r0 * r0 + (r0 + h as f64).powi(2)).max(0.0).sqrt()) as f32;
        let (t0, t1, c) = (reach_to(a.base), reach_to(a.base + a.height), dot(d, sun));
        let thick = ((a.cover - 0.55) / 0.4).clamp(0.0, 1.0) * a.density.min(1.0);
        let deck = thick * thick * (3.0 - 2.0 * thick);
        let around = [[0.0, 1.0, 0.0], [0.894, 0.447, 0.0], [-0.894, 0.447, 0.0], [0.0, 0.447, 0.894], [0.0, 0.447, -0.894]].into_iter().fold([0f32; 3], |s, d| madd(s, self.sky.clear(d), 0.2));
        let see = self.sky.through(6360.0 + (a.base + a.height * 0.5) * 0.001, sun[1]);
        let beam: V3 = std::array::from_fn(|k| see[k] * a.power * a.tint[k]);
        let below: V3 = std::array::from_fn(|k| (beam[k] * sun[1].max(0.0) / PI + around[k]) * a.ground);
        let flat = fm::sqrtf(d[0] * d[0] + d[2] * d[2]);
        let (reach, sig) = (t1.min(t0 + 70000.0), 0.05 * a.density);
        let (mut light, mut through, mut seen, mut mass) = ([0f32; 3], 1f32, 0f32, 0f32);
        let mut t = t0 + (t0 * 0.0026).clamp(12.0, 130.0) * jit;
        for i in 0..300 {
            let small = (t * 0.0026).clamp(12.0, 130.0);
            if t >= reach || through < 0.012 {
                break;
            }
            let (cover, wide) = self.map([d[0] * t, d[2] * t]);
            if wide <= 0.004 {
                t += (small * 3.0).max(240.0 / flat.max(0.25));
                continue;
            }
            if cover <= 0.004 {
                t += small * 2.0;
                continue;
            }
            let p = [d[0] * t + self.shift[0], d[1] * t, d[2] * t + self.shift[1]];
            let alt = d[1] * t + flat * flat * t * t / (2.0 * r0 as f32);
            let dens = self.dense(p, alt, cover, true, 9.0);
            if dens <= 0.0 {
                t += small;
                continue;
            }
            let (mut od, mut at, mut long) = (0f32, 0f32, 18f32);
            for k in 0..6 {
                let s = at + long * (jit + i as f32 * 0.618_034 + k as f32 * 0.754_877_7).fract();
                let here = if k > 1 { self.map([d[0] * t + sun[0] * s, d[2] * t + sun[2] * s]).0 } else { cover };
                od += self.dense(madd(p, sun, s), alt + sun[1] * s, here, k < 2, if k < 3 { 4.0 } else { 2.4 }) * long;
                at += long;
                long *= 2.05;
            }
            let h = ((alt - a.base) / a.height).clamp(0.0, 1.0);
            let (mut e, mut w, mut g, mut o) = (0f32, 1f32, 1f32, od * sig);
            for _ in 0..4 {
                e += w * fm::expf(-o) * mix(hg(c, 0.82 * g), hg(c, -0.24 * g), 0.32);
                w *= 0.62;
                g *= 0.52;
                o *= 0.34;
            }
            let open = mix(0.34, 1.0, fm::powf(h, 0.7)) * mix(1.0, 0.55, (dens * 1.2).min(1.0)) * mix(1.0, (0.3 + 0.7 * h * h) * mix(1.5, 0.45, cover), deck);
            let step = fm::expf(-dens * sig * small);
            let take = through * (1.0 - step);
            (0..3).for_each(|k| light[k] += take * (beam[k] * e * 2.1 + around[k] * open * 0.95 + below[k] * (1.0 - h) * 0.32 * (1.0 - 0.8 * deck)));
            seen += take * t;
            mass += take;
            through *= step;
            t += small;
        }
        if mass > 0.0 {
            let far = seen / mass * 0.001;
            let clear = self.sky.clear(d);
            let gone = smooth(45.0, 70.0, far);
            (0..3).for_each(|k| {
                let fog = fm::expf(-([5.802e-3, 13.558e-3, 33.1e-3][k] * 0.9 + 4.44e-3 * a.haze * 1.5) * far);
                light[k] = (light[k] * fog + clear[k] * (1.0 - fog) * mass * (1.0 - 0.6 * deck)) * (1.0 - gone);
            });
            through = mix(through, 1.0, gone);
        }
        let (thin, clear) = self.veil(d);
        [light[0] + through * thin[0], light[1] + through * thin[1], light[2] + through * thin[2], through * clear]
    }
}

pub fn picture(sky: &Sky, w: usize, h: usize) -> Vec<V3> {
    let clouds = Clouds::dome(sky);
    let (a, beam) = (&sky.air, sky.air.beam());
    let around = [[0.0, 1.0, 0.0], [0.9, 0.436, 0.0], [-0.9, 0.436, 0.0], [0.0, 0.436, 0.9], [0.0, 0.436, -0.9]].into_iter().fold([0f32; 3], |s, d| madd(s, sky.clear(d), 0.25));
    let ground: V3 = std::array::from_fn(|k| (beam[k] * a.sun[1].max(0.02) / PI + around[k]) * a.ground);
    let night = a.stars.max(smooth(0.02, -0.16, a.sun[1])) * 0.5;
    crate::par::rows(h as u32, &|y| (0..w).map(|x| {
        let (u, e) = (((x as f32 + 0.5) / w as f32 - 0.5) * 2.0 * PI, (0.5 - (y as f32 + 0.5) / h as f32) * PI);
        let d = [fm::sinf(u) * fm::cosf(e), fm::sinf(e), fm::cosf(u) * fm::cosf(e)];
        let up = norm([d[0], d[1].max(0.0005), d[2]]);
        let mut c = sky.clear(up);
        if night > 0.0 {
            c = madd(c, sky.star(d), night);
        }
        if let Some(f) = &clouds {
            let (u, v) = dome_uv(up);
            let s = f.at(u, v, true);
            c = std::array::from_fn(|k| c[k] * s[3] + s[k]);
        }
        lerp(ground, c, smooth(-0.02, 0.0, d[1]))
    }).collect::<Vec<_>>()).into_iter().flatten().collect()
}
