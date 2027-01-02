use crate::coat::{Feel, Fiber};
use crate::lobes::Lobes;
use crate::sampler::Smp;
use engine_core_base::fm;
use engine_core_mesh::v::*;

const ETA: f32 = 1.55;
const TAU: f32 = 2.0 * fm::PIF;
pub const SPARE: u32 = 10;

#[derive(Clone, Copy, Debug)]
pub struct Fur {
    pub t: V3,
    pub w: V3,
    pub z: V3,
    a: [V3; 4],
    q: [f32; 4],
    v: [f32; 4],
    so: [f32; 4],
    co: [f32; 4],
    norm: [f32; 4],
    bend: V3,
    s: f32,
    peak: f32,
    pub lift: f32,
    pub deep: bool,
}

fn log_i0(x: f32) -> f32 {
    if x > 3.75 {
        let y = 3.75 / x;
        let k = 0.398_942_28 + y * (0.013_285_92 + y * (0.002_253_19 + y * (-0.001_575_65 + y * (0.009_162_81 + y * (-0.020_577_06 + y * (0.026_355_37 + y * (-0.016_476_33 + y * 0.003_923_77)))))));
        x - 0.5 * fm::logf(x) + fm::logf(k)
    } else {
        let t = (x / 3.75) * (x / 3.75);
        fm::logf(1.0 + t * (3.515_622_9 + t * (3.089_942_4 + t * (1.206_749_2 + t * (0.265_973_2 + t * (0.036_076_8 + t * 0.004_581_3))))))
    }
}

fn glass(c: f32) -> f32 {
    let st2 = (1.0 - c * c).max(0.0) / (ETA * ETA);
    let ct = fm::sqrtf((1.0 - st2).max(0.0));
    let (a, b) = ((ETA * c - ct) / (ETA * c + ct), (c - ETA * ct) / (c + ETA * ct));
    0.5 * (a * a + b * b)
}

pub fn absorb(c: V3, bn: f32) -> V3 {
    let b2 = bn * bn;
    let k = 5.969 - 0.215 * bn + 2.532 * b2 - 10.73 * b2 * bn + 5.574 * b2 * b2 + 0.245 * b2 * b2 * bn;
    c.map(|x| { let l = fm::logf(x.clamp(0.002, 0.995)) / k; l * l })
}

pub fn damp(c: V3, wet: f32) -> V3 {
    if wet <= 0.0 { c } else { c.map(|x| fm::powf(x.max(0.0), 1.0 + 0.8 * wet) * (1.0 - 0.38 * wet)) }
}

impl Fur {
    pub fn new(f: &Fiber, d: V3, color: V3, deep: bool) -> Fur {
        let Feel { long, round, tilt, gloss } = f.feel;
        let least = if deep { 0.55 } else { 0.08 };
        let (bm, bn) = ((long * (1.0 - 0.6 * f.wet)).clamp(least, 1.0), (round * (1.0 - 0.35 * f.wet)).clamp(least, 1.0));
        let v = mul(d, -1.0);
        let st = dot(v, f.t).clamp(-0.9999, 0.9999);
        let w = norm_or(madd(v, f.t, -st), perp(f.t));
        let z = cross(f.t, w);
        let h = (-dot(f.off, z) / f.r.max(1e-9)).clamp(-0.98, 0.98);
        let ct = fm::sqrtf(1.0 - st * st);
        let (go, ce) = (fm::asinf(h), fm::sqrtf(1.0 - h * h));
        let ep = fm::sqrtf(ETA * ETA - st * st) / ct;
        let sgt = (h / ep).clamp(-1.0, 1.0);
        let (cgt, ctt) = (fm::sqrtf(1.0 - sgt * sgt), fm::sqrtf((1.0 - st * st / (ETA * ETA)).max(1e-4)));
        let far = 2.0 * cgt / ctt;
        let through = absorb(color, bn).map(|s| fm::expf(-s * far));
        let fr = glass(ct * ce);
        let shine = (fr * gloss * (1.0 + 1.8 * f.wet)).min(1.0);
        let keep = (1.0 - fr) * (1.0 - fr);
        let a1 = through.map(|t| keep * t);
        let a2 = [0, 1, 2].map(|k| a1[k] * through[k] * fr);
        let a3 = [0, 1, 2].map(|k| a2[k] * through[k] * fr / (1.0 - through[k] * fr).max(1e-3));
        let a = [[shine; 3], a1, a2, a3];
        let y = a.map(|c| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2] + 1e-5);
        let all = y[0] + y[1] + y[2] + y[3];
        let b20 = fm::powf(bm, 20.0);
        let vr = 0.726 * bm + 0.812 * bm * bm + 3.7 * b20;
        let s = 0.626_657_1 * (0.265 * bn + 1.194 * bn * bn + 5.372 * fm::powf(bn, 22.0));
        let sa = fm::sinf(rad(tilt));
        let v = [1.0, 0.25, 4.0, 4.0].map(|k| k * vr * vr);
        let t1 = (sa, fm::sqrtf(1.0 - sa * sa));
        let t2 = (2.0 * t1.0 * t1.1, t1.1 * t1.1 - t1.0 * t1.0);
        let t4 = (2.0 * t2.0 * t2.1, t2.1 * t2.1 - t2.0 * t2.0);
        let lean = [(-t2.0, t2.1), t1, t4, (0.0, 1.0)];
        let (ho, ht) = (fm::asinf(h), fm::asinf(sgt));
        Fur {
            t: f.t,
            w,
            z,
            a,
            q: y.map(|x| x / all),
            v,
            so: lean.map(|(k, c)| st * c + ct * k),
            co: lean.map(|(k, c)| fm::absf(ct * c - st * k)),
            norm: v.map(|v| -1.0 / v - fm::logf(v * (1.0 - fm::expf(-2.0 / v)))),
            bend: [0.0, 2.0, 4.0].map(|p: f32| p * ht - 2.0 * ho + 0.5 * p * fm::PIF),
            s,
            peak: 1.0 / (1.0 + fm::expf(-fm::PIF / s)),
            lift: 2.0 * f.r,
            deep,
        }
    }

    pub fn eval(&self, l: V3) -> (V3, f32) {
        let si = dot(l, self.t).clamp(-1.0, 1.0);
        let ci = fm::sqrtf((1.0 - si * si).max(0.0));
        let phi = fm::atan2f(dot(l, self.z), dot(l, self.w));
        let (mut f, mut pm) = ([0f32; 3], 0f32);
        for p in 0..4 {
            let n = if p < 3 {
                let x = phi - self.bend[p];
                let e = fm::expf(-fm::absf(x - TAU * fm::floorf((x + fm::PIF) / TAU)) / self.s);
                e / (self.s * (1.0 + e) * (1.0 + e) * (2.0 * self.peak - 1.0))
            } else {
                1.0 / TAU
            };
            let k = fm::expf(log_i0(ci * self.co[p] / self.v[p]) - si * self.so[p] / self.v[p] + self.norm[p]) * n;
            (f, pm) = (madd(f, self.a[p], k), pm + self.q[p] * k);
        }
        (f, pm)
    }

    pub fn pick(&self, r: &mut Smp) -> Option<(V3, V3, f32)> {
        let (mut u, x, y, z) = (r.f32(), r.f32(), r.f32(), r.f32());
        let mut p = 0;
        while p < 3 && u >= self.q[p] {
            u -= self.q[p];
            p += 1;
        }
        let (v, so, co) = (self.v[p], self.so[p], self.co[p]);
        let c = 1.0 + v * fm::logf(x.max(1e-5) + (1.0 - x) * fm::expf(-2.0 / v));
        let si = (-c * so + fm::sqrtf((1.0 - c * c).max(0.0)) * fm::cosf(TAU * y) * co).clamp(-1.0, 1.0);
        let ci = fm::sqrtf((1.0 - si * si).max(0.0));
        let phi = if p < 3 {
            let k = self.peak;
            let e = (z * (2.0 * k - 1.0) + 1.0 - k).clamp(1e-6, 1.0 - 1e-6);
            self.bend[p] + (-self.s * fm::logf(1.0 / e - 1.0)).clamp(-fm::PIF, fm::PIF)
        } else {
            TAU * z
        };
        let d = norm(add(mul(self.t, si), add(mul(self.w, ci * fm::cosf(phi)), mul(self.z, ci * fm::sinf(phi)))));
        let (f, pm) = self.eval(d);
        (pm > 1e-8).then(|| (d, mul(f, 1.0 / pm), pm))
    }

    pub fn lobes(self, env: f32) -> Lobes {
        Lobes { thin: 0.5, env, fur: Some(self), ..Lobes::diffuse(self.w, [0.0; 3]) }
    }
}
