use crate::sampler::Smp as Rng;
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub fn basis(n: V3) -> (V3, V3) {
    let t = perp(n);
    (t, cross(n, t))
}

pub fn cosine(n: V3, r: &mut Rng) -> V3 {
    let (u, v) = (r.f32(), r.f32());
    let (rad, phi) = (fm::sqrtf(u), 2.0 * fm::PIF * v);
    let (t, b) = basis(n);
    norm(add(add(mul(t, rad * fm::cosf(phi)), mul(b, rad * fm::sinf(phi))), mul(n, fm::sqrtf((1.0 - u).max(0.0)))))
}

pub fn in_cone_cos(d: V3, omc: f32, r: &mut Rng) -> V3 {
    let (cz, phi) = (1.0 - r.f32() * omc, 2.0 * fm::PIF * r.f32());
    let sz = fm::sqrtf((1.0 - cz * cz).max(0.0));
    let (t, b) = basis(d);
    norm(add(add(mul(t, sz * fm::cosf(phi)), mul(b, sz * fm::sinf(phi))), mul(d, cz)))
}

pub fn reflect(d: V3, n: V3) -> V3 {
    madd(d, n, -2.0 * dot(d, n))
}

pub fn ggx_normal(n: V3, rough: f32, r: &mut Rng) -> V3 {
    let a = (rough * rough).max(crate::lobes::MIN_ALPHA);
    let (u, phi) = (r.f32(), 2.0 * fm::PIF * r.f32());
    let ct = fm::sqrtf(((1.0 - u) / (1.0 + (a * a - 1.0) * u)).max(0.0));
    let st = fm::sqrtf((1.0 - ct * ct).max(0.0));
    let (t, b) = basis(n);
    norm(add(add(mul(t, st * fm::cosf(phi)), mul(b, st * fm::sinf(phi))), mul(n, ct)))
}

pub fn schlick(f0: f32, c: f32) -> f32 {
    let k = (1.0 - c).clamp(0.0, 1.0);
    f0 + (1.0 - f0) * k * k * k * k * k
}

pub fn disk(r: &mut Rng) -> (f32, f32, f32) {
    let (u, phi) = (r.f32(), 2.0 * fm::PIF * r.f32());
    let rr = fm::sqrtf(u);
    (u, rr * fm::cosf(phi), rr * fm::sinf(phi))
}

pub fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
