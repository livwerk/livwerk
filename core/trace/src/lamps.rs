use crate::dirs::{disk, in_cone_cos, smooth};
use crate::lobes::{Lobes, any, one_minus_cos, vmul3};
use crate::sampler::Smp as Rng;
use crate::setup::{Lamp, lamp_axes};
use crate::trace::Shot;
use engine_core_base::fm;
use engine_core_mesh::v::*;

const FACE: f32 = -1.25;
const MIN_SIZE: f32 = 0.3 * core::f32::consts::PI / 180.0;

#[derive(Clone, Debug)]
pub enum Ready {
    Dir { to: V3, right: V3, up: V3, hx: f32, hy: f32, focus: f32, e: V3, l0: V3 },
    Local { pos: V3, e: V3, range: f32, radius: f32, cos_cone: f32, axis: V3, shadow: bool },
}

fn profile(focus: f32, r2: f32) -> f32 {
    1.0 + (2.0 * (1.0 - r2) - 1.0) * focus
}

pub fn ready(lamps: &[Lamp], mult: f32) -> Vec<Ready> {
    lamps
        .iter()
        .map(|l| match l {
            Lamp::Dir { to, rgb, size, aspect, focus, .. } => {
                let to = norm_or(*to, Y);
                let (right, up) = lamp_axes(to);
                let s = size.max(MIN_SIZE).min(1.4);
                let (hx, hy) = (fm::tanf((s * aspect.clamp(0.1, 10.0)).min(1.4)), fm::tanf(s));
                let mut norm = 0.0f32;
                const N: usize = 16;
                for j in 0..N {
                    for i in 0..N {
                        let (u, v) = ((i as f32 + 0.5) / N as f32 * 2.0 - 1.0, (j as f32 + 0.5) / N as f32 * 2.0 - 1.0);
                        let r2 = u * u + v * v;
                        if r2 > 1.0 {
                            continue;
                        }
                        let c2 = 1.0 / (1.0 + u * u * hx * hx + v * v * hy * hy);
                        norm += profile(*focus, r2) * c2 * c2;
                    }
                }
                let area = 4.0 * hx * hy / (N * N) as f32;
                let e = mul(*rgb, fm::PIF * mult);
                Ready::Dir { to, right, up, hx, hy, focus: *focus, e, l0: mul(e, 1.0 / (norm * area).max(1e-12)) }
            }
            Lamp::Local { pos, rgb, range, radius, cone, axis, shadow } => Ready::Local {
                pos: *pos,
                e: mul(*rgb, fm::PIF * mult),
                range: range.max(1e-3),
                radius: radius.max(1e-3),
                cos_cone: if *cone > 0.0 { fm::cosf(*cone) } else if *cone < 0.0 { FACE } else { -2.0 },
                axis: norm_or(*axis, [0.0, -1.0, 0.0]),
                shadow: *shadow,
            },
        })
        .collect()
}

fn local_k(range: f32, cos_cone: f32, axis: V3, d: f32, from_lamp: V3) -> f32 {
    let x = (d / range).clamp(0.0, 1.0);
    let w = 1.0 - x * x * x * x;
    let mut k = w * w;
    if cos_cone == FACE {
        k *= dot(from_lamp, axis).max(0.0);
    } else if cos_cone > -1.5 {
        let edge = cos_cone + (1.0 - cos_cone) * 0.1 + 1e-4;
        k *= smooth(cos_cone, edge, dot(from_lamp, axis));
    }
    k
}

impl Shot<'_> {
    pub(crate) fn nee(&self, p: V3, lo: &Lobes, mis: bool, r: &mut Rng) -> V3 {
        let mode = if mis { self.direct } else { crate::lobes::Direct::Lamp };
        let mut sum = [0f32; 3];
        if mode == crate::lobes::Direct::Bsdf {
            return sum;
        }
        let org = |d: V3| if let Some(f) = &lo.fur { madd(p, d, f.lift) } else if lo.thin > 0.0 && dot(d, lo.ng) < 0.0 { lo.back } else { p };
        let only = lo.fur.as_ref().filter(|f| f.deep && (2..=32).contains(&self.lamps.len())).map(|_| ((r.f32() * self.lamps.len() as f32) as usize).min(self.lamps.len() - 1));
        for (_, l) in self.lamps.iter().enumerate().filter(|(i, _)| only.is_none_or(|k| k == *i)) {
            match l {
                Ready::Dir { to, right, up, hx, hy, focus, l0, .. } => {
                    let (r2, u, v) = disk(r);
                    let q = add(*to, add(mul(*right, u * hx), mul(*up, v * hy)));
                    let ql = len(q);
                    let d = mul(q, 1.0 / ql);
                    let c = 1.0 / ql;
                    let pl = 1.0 / (fm::PIF * hx * hy * c * c * c);
                    let (fc, pm) = lo.eval(d);
                    if any(fc) {
                        let (lit, through) = self.sheds(org(d), d, 1e9);
                        let w = if through { 1.0 } else { mode.lamp_w(pl, pm) };
                        sum = add(sum, mul(vmul3(vmul3(fc, lit), *l0), profile(*focus, r2) * w / pl));
                    }
                }
                Ready::Local { pos, e, range, radius, cos_cone, axis, shadow } => {
                    let v = sub(*pos, p);
                    let d2 = dot(v, v).max(1e-12);
                    let dc = fm::sqrtf(d2);
                    let k = local_k(*range, *cos_cone, *axis, dc, mul(v, -1.0 / dc));
                    if k <= 0.0 {
                        continue;
                    }
                    let r2 = radius * radius;
                    let inside = d2 <= r2;
                    let omc = if inside { 1.0 } else { one_minus_cos(r2 / d2) };
                    let to = in_cone_cos(mul(v, 1.0 / dc), omc, r);
                    let (fc, pm) = lo.eval(to);
                    if !any(fc) {
                        continue;
                    }
                    let b = dot(to, v);
                    let disc = (b * b - (d2 - r2)).max(0.0);
                    let t = if inside { b + fm::sqrtf(disc) } else { b - fm::sqrtf(disc) };
                    let (lit, through) = if *shadow { self.sheds(org(to), to, (t - 1e-3).max(1e-4)) } else { ([1.0; 3], false) };
                    if any(lit) {
                        let kk = 2.0 * omc / r2.max(1e-12) * k;
                        let w = if inside || through { 1.0 } else { mode.lamp_w(1.0 / (2.0 * fm::PIF * omc), pm) };
                        sum = add(sum, mul(vmul3(vmul3(fc, lit), *e), kk * w));
                    }
                }
            }
        }
        if only.is_some() {
            sum = mul(sum, self.lamps.len() as f32);
        }
        if let Some(env) = &self.setup.sky.map {
            if let Some((to, pl)) = env.sample(r.f32(), r.f32()) {
                let (fc, pm) = lo.eval(to);
                if any(fc) {
                    let (lit, through) = self.sheds(org(to), to, 1e9);
                    let w = if through { 1.0 } else { mode.lamp_w(pl, pm) };
                    sum = add(sum, mul(vmul3(vmul3(fc, lit), mul(env.radiance(to), lo.env)), w / pl));
                }
            }
        }
        sum
    }

    pub(crate) fn irradiance(&self, p: V3, n: V3, r: &mut Rng) -> V3 {
        self.nee(p, &Lobes::diffuse(n, [fm::PIF; 3]), false, r)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn coat_nee(&self, p: V3, n: V3, ng: V3, v: V3, rough: f32, gain: f32, away: V3, r: &mut Rng) -> V3 {
        let mut sum = [0f32; 3];
        if dot(away, ng) > 0.0 {
            let pm = crate::lobes::coat_pdf(n, v, away, rough);
            let mut got = self.lamps_seen(away, -pm);
            if let Some(e) = &self.setup.sky.map {
                got = add(got, mul(self.setup.sky.radiance(away), gain * crate::lobes::power(pm, e.pdf(away))));
            }
            if any(got) && !self.blocked(p, away, 1e9) {
                sum = got;
            }
        }
        for l in &self.lamps {
            if let Ready::Dir { to, right, up, hx, hy, focus, l0, .. } = l {
                let (r2, x, y) = disk(r);
                let q = add(*to, add(mul(*right, x * hx), mul(*up, y * hy)));
                let c = 1.0 / len(q);
                let pl = 1.0 / (fm::PIF * hx * hy * c * c * c);
                let f = crate::lobes::coat_pdf(n, v, mul(q, c), rough);
                if f > pl * 1e-4 && dot(q, ng) > 0.0 && !self.blocked(p, mul(q, c), 1e9) {
                    sum = madd(sum, *l0, f * profile(*focus, r2) * crate::lobes::power(pl, f) / pl);
                }
            }
        }
        if let Some(e) = &self.setup.sky.map
            && let Some((to, pl)) = e.sample(r.f32(), r.f32())
        {
            let f = crate::lobes::coat_pdf(n, v, to, rough);
            if pl > 0.0 && f > pl * 1e-4 && dot(to, ng) > 0.0 && !self.blocked(p, to, 1e9) {
                sum = add(sum, mul(self.setup.sky.radiance(to), f * gain * crate::lobes::power(pl, f) / pl));
            }
        }
        sum
    }

    pub(crate) fn lamps_seen(&self, d: V3, pm: f32) -> V3 {
        let mut sum = [0f32; 3];
        for l in &self.lamps {
            if let Ready::Dir { to, right, up, hx, hy, focus, l0, .. } = l {
                let c = dot(d, *to);
                if c <= 1e-4 {
                    continue;
                }
                let q = mul(d, 1.0 / c);
                let (u, v) = (dot(q, *right) / hx, dot(q, *up) / hy);
                let r2 = u * u + v * v;
                if r2 > 1.0 {
                    continue;
                }
                let pl = 1.0 / (fm::PIF * hx * hy * c * c * c);
                let w = self.direct.bsdf_w(pm.abs(), pl);
                sum = madd(sum, *l0, profile(*focus, r2) * w);
            }
        }
        sum
    }

    pub(crate) fn balls_seen(&self, o: V3, d: V3, t_max: f32, pm: f32) -> V3 {
        let mut sum = [0f32; 3];
        for l in &self.lamps {
            if let Ready::Local { pos, e, range, radius, cos_cone, axis, .. } = l {
                let oc = sub(*pos, o);
                let (d2, r2) = (dot(oc, oc), radius * radius);
                let b = dot(d, oc);
                if d2 <= r2 || b <= 0.0 {
                    continue;
                }
                let disc = b * b - (d2 - r2);
                if disc < 0.0 || b - fm::sqrtf(disc) >= t_max {
                    continue;
                }
                let dc = fm::sqrtf(d2);
                let k = local_k(*range, *cos_cone, *axis, dc, mul(oc, -1.0 / dc));
                let pl = 1.0 / (2.0 * fm::PIF * one_minus_cos(r2 / d2)).max(1e-12);
                let w = if pm > 0.0 { self.direct.bsdf_w(pm, pl) } else { 1.0 };
                sum = madd(sum, *e, k * w / (fm::PIF * r2));
            }
        }
        sum
    }
}
