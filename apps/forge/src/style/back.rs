use super::cel::color;
use super::gbuf::{Dot, Film};
use super::tone::{cloud, smooth, unit, wave};
use crate::args;
use engine_api::Value;
use engine_core_base::fm;
use engine_core_mesh::v::*;

struct Puff {
    az: f32,
    el: f32,
    r: f32,
}

pub struct Back {
    top: V3,
    rim: V3,
    floor: V3,
    clouds: f32,
    bright: V3,
    dim: V3,
    puffs: Vec<Vec<Puff>>,
    mid: V3,
    wide: f32,
    pool: f32,
    turn: f32,
    dim_floor: f32,
    seed: u32,
}

impl Back {
    pub fn of(a: &Value, f: &Film, (mid, wide): (V3, f32), seed: u32) -> Back {
        let b = &a["back"];
        let top = color(b, "top", [0.16, 0.42, 0.86]);
        let rim = color(b, "horizon", [0.72, 0.88, 0.96]);
        let clouds = args::f(b, "clouds", 0.0);
        let way = f.cam.fwd;
        let az = fm::atan2f(way[0], way[2]);
        let puffs = (0..if clouds > 0.0 { 9 } else { 0 }).filter(|i| unit(*i, 1, seed + 40) < 0.35 + clouds * 0.65).map(|i| {
            let r = |k: i32| unit(i, k, seed + 41);
            let big = 0.05 + 0.13 * r(2) * r(2);
            let (x, y) = (az + (i as f32 / 8.0 - 0.5) * 1.9 + 0.16 * (r(3) - 0.5), 0.02 + 0.2 * r(4) * r(4) + big * 0.12);
            let n = 9 + (r(5) * 7.0) as i32;
            (0..n).map(|k| {
                let q = |j: i32| unit(i * 31 + k, j, seed + 42);
                let t = (k as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                let hill = (1.0 - t * t).max(0.0) * (0.55 + 0.45 * q(1));
                Puff { az: x + t * big * 1.9, el: y + hill * big * 0.75 * q(2).max(0.35), r: big * (0.22 + 0.34 * hill) }
            }).collect()
        }).collect();
        Back { top, rim, floor: color(b, "floor", rim), clouds, bright: color(b, "cloud", [1.0, 1.0, 1.0]), dim: color(b, "cloud_shade", [0.55, 0.72, 0.92]), puffs, mid, wide: wide.max(1e-3), pool: args::f(b, "pool", 0.0), dim_floor: args::f(b, "pool_shade", 0.4), turn: rad(args::f(b, "pool_turn", 24.0)), seed }
    }

    pub fn sky(&self, f: &Film, x: f32, y: f32) -> V3 {
        let d = f.ray(x, y);
        let el = d[1];
        let mut c = lerp(self.rim, self.top, smooth(-0.02, 0.62, el.max(0.0).powf(0.85)));
        if self.clouds > 0.0 && el > -0.05 {
            let az = fm::atan2f(d[0], d[2]);
            for p in &self.puffs {
                let (mut most, mut light) = (-1f32, -1f32);
                for q in p {
                    let da = (az - q.az + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                    let wob = 0.06 * wave(az * 60.0, el * 60.0, self.seed + 50);
                    let k = 1.0 - fm::sqrtf(da * da + (el - q.el) * (el - q.el)) / q.r + wob;
                    let l = 1.0 - fm::sqrtf((da + 0.24 * q.r) * (da + 0.24 * q.r) + (el - q.el - 0.34 * q.r) * (el - q.el - 0.34 * q.r)) / (q.r * 0.98) + wob;
                    (most, light) = (most.max(k), light.max(l));
                }
                if most > 0.0 {
                    let low = p.iter().map(|q| q.el).fold(f32::MAX, f32::min);
                    let fade = smooth(low - 0.02, low + 0.03, el);
                    let own = lerp(self.dim, self.bright, smooth(0.0, 0.03, light));
                    c = lerp(c, lerp(c, own, 0.25 + 0.75 * fade), smooth(0.0, 0.012, most));
                }
            }
        }
        c
    }

    pub fn ground(&self, f: &Film, d: &Dot) -> V3 {
        let v = sub(d.p, self.mid);
        let far = fm::sqrtf(v[0] * v[0] + v[2] * v[2]) / self.wide;
        let _ = f;
        lerp(self.floor, self.rim, smooth(3.0, 16.0, far))
    }

    pub fn beam(&self, d: &Dot) -> f32 {
        if self.pool <= 0.0 {
            return 1.0;
        }
        let v = mul(sub(d.p, self.mid), 1.0 / self.wide);
        let (s, c) = (fm::sinf(self.turn), fm::cosf(self.turn));
        let (x, z) = (v[0] * c + v[2] * s + 0.25 * v[2], v[2] * c - v[0] * s);
        let wob = 0.02 * cloud(x * 3.0, z * 3.0, self.seed + 60);
        let soft = 0.05;
        let band = |d: f32| smooth(-soft, soft, d);
        let pane = band(1.25 - (x / self.pool).abs() - wob) * band(1.05 - (z / self.pool + 0.15).abs() - wob);
        let gap = band((x / self.pool + 0.34).abs() - 0.03) * band((z / self.pool - 0.32).abs() - 0.03);
        let far = fm::sqrtf(v[0] * v[0] + v[2] * v[2]);
        1.0 - self.dim_floor * (1.0 - pane * gap) * (1.0 - smooth(3.5, 10.0, far))
    }
}
