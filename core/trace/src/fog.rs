use crate::frame::Frame;
use crate::lamps::Ready;
use crate::sampler::Smp as Rng;
use crate::setup::{Camera, Fog, FogVol, Setup};
use crate::trace::Shot;
use crate::wnoise::vnoise;
use engine_core_base::fm;
use engine_core_mesh::v::*;

const STEPS: usize = 32;
const VOL_STEPS: usize = 6;
const REACH: f32 = 80.0;

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    crate::dirs::smooth(e0, e1, x)
}

fn fbm(q: V3) -> f32 {
    0.55 * vnoise(q) + 0.3 * vnoise(add(mul(q, 2.03), [17.1, 3.7, 9.2])) + 0.15 * vnoise(add(mul(q, 4.11), [5.3, 11.9, 1.7]))
}

fn vol_span(v: &FogVol, o: V3, d: V3, len: f32) -> (f32, f32, f32) {
    let inv = v.size.map(|x| 1.0 / x.max(1e-3));
    let oo = [(o[0] - v.at[0]) * inv[0], (o[1] - v.at[1]) * inv[1], (o[2] - v.at[2]) * inv[2]];
    let dd = [d[0] * inv[0], d[1] * inv[1], d[2] * inv[2]];
    let (a, b, c) = (dot(dd, dd), dot(oo, dd), dot(oo, oo) - 1.0);
    let disc = b * b - a * c;
    if disc <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    let q = fm::sqrtf(disc);
    let (s0, s1) = (((-b - q) / a).max(0.0), ((-b + q) / a).min(len));
    if s1 <= s0 {
        return (0.0, 0.0, 0.0);
    }
    let tau = v.density * (-c * (s1 - s0) - b * (s1 * s1 - s0 * s0) - a * (s1 * s1 * s1 - s0 * s0 * s0) / 3.0);
    (s0, s1, tau.max(0.0))
}

impl Fog {
    fn mean(&self, y0: f32, y1: f32) -> f32 {
        let h = self.falloff.max(0.01);
        let (lo, hi) = (y0.min(y1) - self.height, y0.max(y1) - self.height);
        let (a, b) = (lo.max(0.0), hi.max(0.0));
        if hi - lo < 1e-3 {
            return fm::expf(-(a / h).min(60.0));
        }
        let below = (-lo).clamp(0.0, hi - lo);
        let above = h * (fm::expf(-(a / h).min(60.0)) - fm::expf(-(b / h).min(60.0)));
        (below + above) / (hi - lo)
    }

    fn base(&self, oy: f32, len: f32, dy: f32) -> f32 {
        let mut tau = self.density * (len - self.start).max(0.0);
        if self.low > 0.0 {
            tau += self.low * len * self.mean(oy, oy + dy);
        }
        tau
    }
}

impl Setup {
    pub fn veil(&self, cam: &Camera, f: &mut Frame) {
        if !self.fog.on() {
            return;
        }
        let (w, h) = (f.w as usize, f.h as usize);
        let aspect = w as f32 / h as f32;
        for i in (0..w * h).filter(|i| f.alpha[*i] > 0.0) {
            let far = if f.id[i] != 0 { f.depth[i] } else {
                let (cx, cy) = (i % w, i / w);
                let near = (cy.saturating_sub(2)..(cy + 3).min(h)).flat_map(|y| (cx.saturating_sub(2)..(cx + 3).min(w)).map(move |x| y * w + x)).filter(|j| f.id[*j] != 0);
                let (sum, n) = near.fold((0f32, 0f32), |(s, n), j| (s + f.depth[j], n + 1.0));
                if n > 0.0 { sum / n } else { 1e3 }
            };
            let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            let (o, d) = cam.ray(x / w as f32 * 2.0 - 1.0, 1.0 - y / h as f32 * 2.0, aspect);
            let mut tau = self.fog.base(o[1], far, d[1] * far);
            for v in &self.fog.vols {
                tau += vol_span(v, o, d, far).2;
            }
            f.albedo[i] = lerp([f.alpha[i].min(1.0); 3], f.albedo[i], fm::expf(-tau.min(60.0)));
        }
    }
}

impl Shot<'_> {
    fn patch_at(&self, p: V3) -> f32 {
        let f = &self.setup.fog;
        let s = f.patch_size.max(0.1);
        let w = mul(f.wind, self.setup.time);
        let q = [(p[0] - w[0]) / s, (p[1] - w[1]) / s * 2.2, (p[2] - w[2]) / s];
        let n = 0.65 * vnoise(q) + 0.35 * vnoise(add(mul(q, 2.03), [17.1, 3.7, 9.2]));
        1.0 + (2.0 * smooth(0.4, 0.6, n) - 1.0) * f.patch
    }

    fn wisp_at(&self, i: usize, v: &FogVol, o: V3, prof: f32) -> f32 {
        let drift = [0, 1, 2].map(|k| self.setup.fog.wind[k] * self.setup.time / v.size[k].max(1e-3));
        let q = [(o[0] - drift[0]) * 3.0 + i as f32 * 7.13, (o[1] - drift[1]) * 6.0 + i as f32 * 3.1, (o[2] - drift[2]) * 3.0];
        let n = fbm(q);
        let w = v.wisp;
        let lumpy = 1.0 + (2.0 * smooth(0.42, 0.58, n) - 1.0) * w;
        let edge = smooth(0.0, 0.3, prof + w * 0.8 * (n - 0.5));
        prof * lumpy * (1.0 + (edge - 1.0) * w)
    }

    fn vol_density(&self, p: V3) -> f32 {
        self.setup.fog.vols.iter().map(|v| {
            let o = [0, 1, 2].map(|k| (p[k] - v.at[k]) / v.size[k].max(1e-3));
            v.density * (1.0 - dot(o, o)).max(0.0)
        }).sum()
    }

    pub(crate) fn fog(&self, o: V3, d: V3, first: Option<f32>, color: V3, r: &mut Rng) -> V3 {
        let f = &self.setup.fog;
        let bg = first.is_none();
        let len = first.unwrap_or(1e4).min(1e4);
        let jit = r.f32();
        let (mut sv, mut nv) = (0f32, 0f32);
        for (i, v) in f.vols.iter().enumerate() {
            let (s0, s1, tau) = vol_span(v, o, d, len);
            if tau <= 0.0 {
                continue;
            }
            sv += tau;
            if v.wisp <= 0.0 {
                nv += tau;
                continue;
            }
            let dt = (s1 - s0) / VOL_STEPS as f32;
            let (mut plain, mut wispy) = (0f32, 0f32);
            for k in 0..VOL_STEPS {
                let p = madd(o, d, s0 + (k as f32 + jit) * dt);
                let oo = [0, 1, 2].map(|c| (p[c] - v.at[c]) / v.size[c].max(1e-3));
                let prof = (1.0 - dot(oo, oo)).max(0.0);
                plain += prof;
                wispy += self.wisp_at(i, v, oo, prof);
            }
            nv += tau * wispy / plain.max(1e-6);
        }
        let rv = if sv > 1e-6 { nv / sv } else { 1.0 };
        let to = self.lamps.iter().find_map(|l| if let Ready::Dir { to, .. } = l { Some(*to) } else { None });
        let sun = f.sun.iter().sum::<f32>() > 0.0 && to.is_some();
        let (mut rb, mut lit) = (1f32, 0f32);
        if sun || (!bg && f.patch > 0.0) {
            let reach = len.min(REACH);
            let h = f.falloff.max(0.01);
            let (mut through, mut got, mut plain, mut lumpy) = (1f32, 0f32, 0f32, 0f32);
            for i in 0..STEPS {
                let (u0, u1) = (i as f32 / STEPS as f32, (i + 1) as f32 / STEPS as f32);
                let t0 = reach * u0 * u0;
                let dt = reach * u1 * u1 - t0;
                let p = madd(o, d, t0 + jit * dt);
                let mut sigma = if t0 + jit * dt > f.start { f.density } else { 0.0 };
                if f.low > 0.0 {
                    sigma += f.low * fm::expf(-((p[1] - f.height).max(0.0) / h).min(60.0));
                }
                let m = if f.patch > 0.0 { self.patch_at(p) } else { 1.0 };
                plain += sigma * dt;
                lumpy += sigma * m * dt;
                if sun {
                    let s = sigma * m + if f.vols.is_empty() { 0.0 } else { self.vol_density(p) * rv };
                    let a = 1.0 - fm::expf(-s * dt);
                    let vis = if self.blocked(p, to.unwrap_or(Y), 1e9) { 0.0 } else { 1.0 };
                    got += through * a * vis;
                    through *= 1.0 - a;
                }
            }
            if plain > 1e-6 {
                rb = lumpy / plain;
            }
            if sun {
                let g = f.aniso;
                let c = dot(d, to.unwrap_or(Y));
                lit = (1.0 - g * g) / fm::powf((1.0 + g * g - 2.0 * g * c).max(1e-3), 1.5) * got;
            }
        }
        let mut tau = 0f32;
        if !bg {
            tau = f.base(o[1], len, d[1] * len);
            if rb != 1.0 {
                let rr = len.min(REACH);
                tau = (tau + (rb - 1.0) * f.base(o[1], rr, d[1] * rr)).max(0.0);
            }
        }
        let mut tinted = mul(f.color, tau);
        for v in &f.vols {
            let (_, _, t) = vol_span(v, o, d, len);
            tau += t * rv;
            tinted = madd(tinted, v.color, t * rv);
        }
        let a = 1.0 - fm::expf(-tau.min(60.0));
        let fogc = if tau > 1e-6 { mul(tinted, 1.0 / tau) } else { f.color };
        madd(lerp(color, fogc, a), f.sun, lit)
    }
}
