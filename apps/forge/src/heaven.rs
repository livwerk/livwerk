use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_trace::dirs::smooth;
use engine_core_trace::wnoise::{ihash, vnoise};

pub struct Heaven {
    pub top: V3,
    pub rim: V3,
    pub stars: f32,
    pub cloud: f32,
    pub moon: V3,
    pub moon_rgb: V3,
    pub moon_size: f32,
    pub seed: f32,
}

const CELLS: f32 = 84.0;
const BAND: V3 = [0.62, 0.34, 0.707];

fn fbm(p: V3) -> f32 {
    0.5 * vnoise(p) + 0.25 * vnoise(add(mul(p, 2.07), [13.7, 5.1, 9.3])) + 0.15 * vnoise(add(mul(p, 4.3), [3.1, 17.9, 2.2])) + 0.1 * vnoise(add(mul(p, 8.9), [7.7, 1.3, 23.1]))
}

fn face(d: V3) -> (i32, f32, f32) {
    let a = d.map(f32::abs);
    if a[1] >= a[0] && a[1] >= a[2] {
        (if d[1] > 0.0 { 0 } else { 1 }, d[0] / a[1], d[2] / a[1])
    } else if a[0] >= a[2] {
        (if d[0] > 0.0 { 2 } else { 3 }, d[1] / a[0], d[2] / a[0])
    } else {
        (if d[2] > 0.0 { 4 } else { 5 }, d[0] / a[2], d[1] / a[2])
    }
}

impl Heaven {
    fn starlight(&self, d: V3, px: f32) -> V3 {
        let (side, u, v) = face(d);
        let (gu, gv) = ((u * 0.5 + 0.5) * CELLS, (v * 0.5 + 0.5) * CELLS);
        let (cu, cv) = (fm::floorf(gu) as i32, fm::floorf(gv) as i32);
        let unit = CELLS * 0.5 / (1.0 + u * u + v * v).sqrt() * px;
        let milk = fm::expf(-(dot(d, norm(BAND)) / 0.2).powi(2));
        let mut sum = [0f32; 3];
        for j in -1..=1 {
            for i in -1..=1 {
                let (a, b, k) = (cu + i, cv + j, side * 977 + self.seed as i32 * 31);
                if ihash(a, b, k) > 0.34 + 0.4 * milk {
                    continue;
                }
                let (sx, sy) = (a as f32 + ihash(a, b, k + 1), b as f32 + ihash(a, b, k + 2));
                let mag = ihash(a, b, k + 3);
                let power = 0.02 + 0.10 * mag * mag + 2.4 * fm::powf(mag, 26.0);
                let wide = (0.62 + 0.55 * fm::powf(mag, 26.0)) * unit;
                let r2 = ((gu - sx) * (gu - sx) + (gv - sy) * (gv - sy)) / (wide * wide);
                if r2 > 30.0 {
                    continue;
                }
                let heat = ihash(a, b, k + 4);
                let tint = lerp([1.0, 0.8, 0.6], [0.68, 0.82, 1.15], smooth(0.1, 0.7, heat));
                sum = madd(sum, tint, power * (fm::expf(-r2 * 0.5) + 0.03 * fm::expf(-r2 * 0.06)));
            }
        }
        sum
    }

    pub fn at(&self, d: V3, px: f32) -> V3 {
        let up = d[1].clamp(0.0, 1.0);
        let mut c = lerp(self.rim, self.top, fm::powf(smooth(-0.02, 0.62, up), 0.62));
        let near = dot(d, self.moon).clamp(-1.0, 1.0);
        let ang = fm::acosf(near);
        let halo = 0.034 / (1.0 + (ang / 0.05).powi(2)) + 0.012 * fm::expf(-ang * 3.2);
        let mut over = 0.0;
        if self.cloud > 0.0 {
            let p = [d[0] / (up + 0.16) * 1.1 + self.seed, 0.37, d[2] / (up + 0.16) * 2.3];
            let n = fbm(add(p, mul([fbm(mul(p, 0.7)), 0.0, fbm(mul(p, 0.9))], 1.1)));
            over = smooth(0.62 - 0.32 * self.cloud, 0.86 - 0.2 * self.cloud, n) * smooth(0.0, 0.12, up);
        }
        if self.stars > 0.0 && up > 0.0 {
            let milk = fm::expf(-(dot(d, norm(BAND)) / 0.17).powi(2));
            if milk > 0.01 {
                let n = fbm(mul(d, 5.0)) * smooth(0.25, 0.75, fbm(add(mul(d, 9.0), [4.0, 1.0, 8.0])));
                c = madd(c, [0.016, 0.018, 0.03], milk * n * 2.2 * self.stars);
            }
            c = madd(c, self.starlight(d, px), self.stars * smooth(0.02, 0.3, up) * (1.0 - over).powi(2) * (1.0 - 0.8 * smooth(0.25, 0.02, ang)));
        }
        c = madd(c, self.moon_rgb, halo * (1.0 + over));
        c = lerp(c, madd(mul(self.rim, 1.15), self.moon_rgb, 0.012 + halo), over * 0.75);
        if self.moon_size > 0.0 && ang < self.moon_size * 1.6 {
            let side = norm_or(cross(Y, self.moon), X);
            let (x, y) = (dot(d, side) / self.moon_size, dot(d, cross(self.moon, side)) / self.moon_size);
            let r = fm::sqrtf(x * x + y * y);
            let sea = smooth(0.42, 0.6, fbm([x * 1.7 + 4.0, y * 1.7, 2.0]));
            let limb = fm::sqrtf((1.0 - r * r).max(0.0));
            c = lerp(c, mul(self.moon_rgb, (0.62 + 0.38 * limb) * (1.0 - 0.42 * sea)), smooth(1.0 + px / self.moon_size, 1.0 - px / self.moon_size, r) * (1.0 - 0.55 * over));
        }
        c
    }
}
