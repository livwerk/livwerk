use crate::args;
use engine_api::Value;
use engine_core_base::fm;
use engine_core_mesh::v::*;

const RG: f32 = 6360.0;
const RT: f32 = 6460.0;
const RAY: V3 = [5.802e-3, 13.558e-3, 33.1e-3];
const OZONE: V3 = [0.650e-3, 1.881e-3, 0.085e-3];
const PI: f32 = fm::PIF;
const TRANS: (usize, usize) = (256, 64);
const MULTI: usize = 32;
const CLEAR: (usize, usize) = (512, 256);

#[derive(Clone)]
pub struct Air {
    pub sun: V3,
    pub power: f32,
    pub tint: V3,
    pub haze: f32,
    pub ozone: f32,
    pub ground: f32,
    pub stars: f32,
    pub cover: f32,
    pub base: f32,
    pub height: f32,
    pub size: f32,
    pub density: f32,
    pub fray: f32,
    pub veil: f32,
    pub seed: f32,
}

impl Air {
    pub fn read(a: &Value) -> Air {
        let (s, c) = (&a["sun"], &a["clouds"]);
        let (az, up) = (args::f(s, "azimuth", -35.0).to_radians(), args::f(s, "up", 38.0).clamp(-89.0, 89.0).to_radians());
        let tint = [0, 1, 2].map(|k| s["tint"][k].as_f64().unwrap_or(1.0) as f32);
        Air {
            sun: [fm::sinf(az) * fm::cosf(up), fm::sinf(up), fm::cosf(az) * fm::cosf(up)],
            power: args::f(s, "power", 5.0), tint, haze: args::f(a, "haze", 1.0), ozone: args::f(a, "ozone", 1.0), ground: args::f(a, "ground", 0.25), stars: args::f(a, "stars", 0.0),
            cover: args::f(c, "cover", 0.38), base: args::f(c, "base", 900.0).max(50.0), height: args::f(c, "height", 1100.0).max(50.0), size: args::f(c, "size", 2400.0).max(50.0),
            density: args::f(c, "density", 1.0), fray: args::f(c, "fray", 0.35), veil: args::f(c, "veil", 0.35), seed: args::f(c, "seed", 0.0),
        }
    }

    fn medium(&self, h: f32) -> (V3, f32, V3) {
        let m = fm::expf(-h / 1.2) * self.haze;
        let o = (1.0 - (h - 25.0).abs() / 15.0).max(0.0) * self.ozone;
        let ray = mul(RAY, fm::expf(-h / 8.0));
        (ray, 3.996e-3 * m, std::array::from_fn(|k| ray[k] + 4.44e-3 * m + OZONE[k] * o))
    }

    pub fn beam(&self) -> V3 {
        let (r, mu) = (6360.05f32, self.sun[1].max(-0.07));
        let far = far_top(r, mu);
        let (mut od, mut t) = ([0f32; 3], 0f32);
        for i in 0..48 {
            let next = far * ((i + 1) as f32 / 48.0).powi(2);
            let (at, dt) = ((t + next) * 0.5, next - t);
            let h = (fm::sqrtf(r * r + at * at + 2.0 * r * mu * at) - RG).max(0.0);
            od = madd(od, self.medium(h).2, dt);
            t = next;
        }
        let dusk = ((self.sun[1].asin().to_degrees() + 1.0) / 2.0).clamp(0.0, 1.0);
        std::array::from_fn(|k| fm::expf(-od[k]) * self.tint[k] * self.power * dusk)
    }
}

fn far_top(r: f32, mu: f32) -> f32 {
    (-r * mu + fm::sqrtf((r * r * (mu * mu - 1.0) + RT * RT).max(0.0))).max(0.0)
}

fn far_ground(r: f32, mu: f32) -> f32 {
    let d = r * r * (mu * mu - 1.0) + RG * RG;
    if d < 0.0 || mu >= 0.0 { -1.0 } else { (-r * mu - fm::sqrtf(d)).max(0.0) }
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub struct Flat {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f32; 4]>,
}

impl Flat {
    pub fn paint(w: usize, h: usize, f: &(dyn Fn(f32, f32) -> [f32; 4] + Sync)) -> Flat {
        let px = crate::par::rows(h as u32, &|y| (0..w).map(|x| f((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32)).collect::<Vec<_>>()).into_iter().flatten().collect();
        Flat { w, h, px }
    }

    pub fn at(&self, u: f32, v: f32, around: bool) -> [f32; 4] {
        let (x, y) = (u * self.w as f32 - 0.5, (v * self.h as f32 - 0.5).clamp(0.0, (self.h - 1) as f32));
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let col = |k: i64| if around { k.rem_euclid(self.w as i64) as usize } else { k.clamp(0, self.w as i64 - 1) as usize };
        let (a, b) = (col(x0 as i64), col(x0 as i64 + 1));
        let (r, s) = (y0 as usize * self.w, (y0 as usize + 1).min(self.h - 1) * self.w);
        std::array::from_fn(|k| {
            let (p, q) = (self.px[r + a][k] + (self.px[r + b][k] - self.px[r + a][k]) * fx, self.px[s + a][k] + (self.px[s + b][k] - self.px[s + a][k]) * fx);
            p + (q - p) * fy
        })
    }

    fn rgb(&self, u: f32, v: f32, around: bool) -> V3 {
        let c = self.at(u, v, around);
        [c[0], c[1], c[2]]
    }
}

pub struct Sky {
    pub air: Air,
    trans: Flat,
    multi: Flat,
    clear: Flat,
}

fn phase_mie(c: f32, g: f32) -> f32 {
    3.0 / (8.0 * PI) * (1.0 - g * g) / (2.0 + g * g) * (1.0 + c * c) / fm::powf((1.0 + g * g - 2.0 * g * c).max(1e-4), 1.5)
}

pub fn dome_dir(u: f32, v: f32) -> V3 {
    let (a, e) = ((u - 0.5) * 2.0 * PI, 0.5 * PI * v * (0.3 + 0.7 * v));
    [fm::sinf(a) * fm::cosf(e), fm::sinf(e), fm::cosf(a) * fm::cosf(e)]
}

pub fn dome_uv(d: V3) -> (f32, f32) {
    let e = d[1].clamp(0.0, 1.0).asin() / (0.5 * PI);
    (fm::atan2f(d[0], d[2]) / (2.0 * PI) + 0.5, ((-0.3 + fm::sqrtf(0.09 + 2.8 * e)) / 1.4).clamp(0.002, 0.998))
}

impl Sky {
    pub fn new(air: Air) -> Sky {
        let top = fm::sqrtf(RT * RT - RG * RG);
        let trans = Flat::paint(TRANS.0, TRANS.1, &|u, v| {
            let rho = top * v;
            let r = fm::sqrtf(rho * rho + RG * RG);
            let d = (RT - r) + (rho + top - (RT - r)) * u;
            let mu = if d <= 1e-4 { 1.0 } else { ((top * top - rho * rho - d * d) / (2.0 * r * d)).clamp(-1.0, 1.0) };
            let (mut sum, dt) = ([0f32; 3], d / 40.0);
            for i in 0..40 {
                let t = (i as f32 + 0.5) * dt;
                let h = fm::sqrtf((r * r + t * t + 2.0 * r * mu * t).max(RG * RG)) - RG;
                sum = madd(sum, air.medium(h).2, dt);
            }
            let c = sum.map(|x| fm::expf(-x));
            [c[0], c[1], c[2], 1.0]
        });
        let blank = || Flat { w: 1, h: 1, px: vec![[0.0; 4]] };
        let mut sky = Sky { air, trans, multi: blank(), clear: blank() };
        sky.multi = Flat::paint(MULTI, MULTI, &|u, v| sky.scatter(u, v));
        sky.clear = Flat::paint(CLEAR.0, CLEAR.1, &|u, v| sky.look(dome_dir(u, v)));
        sky
    }

    pub fn through(&self, r: f32, mu: f32) -> V3 {
        if far_ground(r, mu) >= 0.0 {
            return [0.0; 3];
        }
        let (top, rho) = (fm::sqrtf(RT * RT - RG * RG), fm::sqrtf((r * r - RG * RG).max(0.0)));
        let (d, lo) = (far_top(r, mu), RT - r);
        self.trans.rgb((d - lo) / (rho + top - lo).max(1e-4), rho / top, false)
    }

    fn scatter(&self, u: f32, v: f32) -> [f32; 4] {
        let n = MULTI as f32;
        let (u, v) = ((u * n - 0.5) / (n - 1.0), (v * n - 0.5) / (n - 1.0));
        let (mu, r) = (u * 2.0 - 1.0, RG + v.clamp(0.001, 0.999) * (RT - RG));
        let sun = [fm::sqrtf((1.0 - mu * mu).max(0.0)), mu, 0.0];
        let (mut light, mut again) = ([0f32; 3], [0f32; 3]);
        for i in 0..64 {
            let (y, a) = (1.0 - (i as f32 + 0.5) / 32.0, i as f32 * 2.399_963_2);
            let q = fm::sqrtf(1.0 - y * y);
            let d = [fm::cosf(a) * q, y, fm::sinf(a) * q];
            let g = far_ground(r, y);
            let long = if g < 0.0 { far_top(r, y) } else { g };
            let (dt, mut tr) = (long / 20.0, [1f32; 3]);
            for k in 0..20 {
                let p = madd([0.0, r, 0.0], d, (k as f32 + 0.5) * dt);
                let rp = len(p);
                let (ray, mie, out) = self.air.medium(rp - RG);
                let see = self.through(rp, dot(p, sun) / rp);
                for c in 0..3 {
                    let step = fm::expf(-out[c] * dt);
                    let took = tr[c] * (ray[c] + mie) * (1.0 - step) / out[c].max(1e-9);
                    light[c] += took * see[c] / (4.0 * PI);
                    again[c] += took;
                    tr[c] *= step;
                }
            }
            if g >= 0.0 {
                let up = dot(norm(madd([0.0, r, 0.0], d, long)), sun);
                let see = self.through(RG + 0.001, up);
                (0..3).for_each(|c| light[c] += tr[c] * see[c] * up.max(0.0) * self.air.ground / PI);
            }
        }
        let c: V3 = std::array::from_fn(|c| light[c] / 64.0 / (1.0 - again[c] / 64.0).max(0.05));
        [c[0], c[1], c[2], 1.0]
    }

    fn look(&self, d: V3) -> [f32; 4] {
        let (a, r0) = (&self.air, RG + 0.06);
        let (long, c) = (far_top(r0, d[1]), dot(d, a.sun));
        let (ray_phase, mie_phase) = (3.0 / (16.0 * PI) * (1.0 + c * c), phase_mie(c, 0.8));
        let (mut tr, mut sum, mut t) = ([1f32; 3], [0f32; 3], 0f32);
        for i in 0..40 {
            let next = long * ((i + 1) as f32 / 40.0).powi(2);
            let dt = next - t;
            let p = madd([0.0, r0, 0.0], d, t + 0.5 * dt);
            let rp = len(p);
            let (ray, mie, out) = a.medium(rp - RG);
            let mu = dot(p, a.sun) / rp;
            let (see, more) = (self.through(rp, mu), self.multi.rgb((mu * 0.5 + 0.5) * 31.0 / 32.0 + 0.5 / 32.0, ((rp - RG) / (RT - RG)).clamp(0.0, 1.0) * 31.0 / 32.0 + 0.5 / 32.0, false));
            for k in 0..3 {
                let s = see[k] * (ray[k] * ray_phase + mie * mie_phase) + more[k] * (ray[k] + mie);
                let step = fm::expf(-out[k] * dt);
                sum[k] += tr[k] * s * (1.0 - step) / out[k].max(1e-9);
                tr[k] *= step;
            }
            t = next;
        }
        [sum[0] * a.power * a.tint[0], sum[1] * a.power * a.tint[1], sum[2] * a.power * a.tint[2], 1.0]
    }

    pub fn clear(&self, d: V3) -> V3 {
        let (u, v) = dome_uv(d);
        self.clear.rgb(u, v, true)
    }

    pub fn star(&self, d: V3) -> V3 {
        let q = mul(d, 190.0);
        let c = q.map(f32::floor);
        let mut h = [0, 1, 2].map(|k| (c[k] as i32 + 1000) as u32);
        h = [h[0].wrapping_mul(1664525), h[1].wrapping_mul(22695477), h[2].wrapping_mul(48271)];
        let stir = |h: &mut [u32; 3]| {
            h[0] = h[0].wrapping_add(h[1].wrapping_mul(h[2]));
            h[1] = h[1].wrapping_add(h[2].wrapping_mul(h[0]));
            h[2] = h[2].wrapping_add(h[0].wrapping_mul(h[1]));
        };
        stir(&mut h);
        h = h.map(|x| x ^ x >> 16);
        stir(&mut h);
        let r = h.map(|x| (x >> 8) as f32 / 16777216.0);
        if r[0] < 0.985 {
            return [0.0; 3];
        }
        let jig = [r[1], r[2], (r[1] * 7.1).fract()];
        let o: V3 = std::array::from_fn(|k| q[k] - c[k] - 0.3 - 0.4 * jig[k]);
        mul(lerp([1.0, 0.82, 0.66], [0.72, 0.84, 1.0], r[1]), fm::expf(-dot(o, o) * 60.0) * fm::powf(r[2], 4.0))
    }
}
