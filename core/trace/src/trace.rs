use crate::dirs::{cosine, ggx_normal, reflect, schlick};
use crate::lamps::{Ready, ready};
use crate::lobes::{BLUNT, Direct, Lobes, MIN_ALPHA, spec_albedo, vmul3, wider};
use crate::mat::Alpha;
use crate::sampler::Smp as Rng;
use crate::scene::{Kind, Scene, Surf};
use crate::setup::Setup;
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Shot<'a> {
    pub sc: &'a Scene,
    pub setup: &'a Setup,
    pub lamps: Vec<Ready>,
    pub bounces: u32,
    pub catcher: Option<f32>,
    pub backdrop: bool,
    pub seed: u32,
    pub direct: Direct,
    pub sobol: bool,
    pub threads: usize,
    pub glow: bool,
}

#[derive(Clone, Copy, Default)]
pub struct Sample {
    pub rgb: V3,
    pub alpha: f32,
    pub albedo: V3,
    pub normal: V3,
    pub depth: f32,
    pub id: u32,
}

impl<'a> Shot<'a> {
    pub fn new(sc: &'a Scene, setup: &'a Setup) -> Shot<'a> {
        Shot { sc, setup, lamps: ready(&setup.lamps, setup.display.light), bounces: 4, catcher: None, backdrop: true, seed: 1, direct: Direct::Mis, sobol: true, threads: 0, glow: true }
    }

    pub(crate) fn blocked(&self, o: V3, d: V3, far: f32) -> bool {
        self.sc.blocked(o, d, 1e-4, far)
    }

    pub(crate) fn sheds(&self, o: V3, d: V3, far: f32) -> (V3, bool) {
        self.sc.sheds(o, d, 1e-4, far)
    }

    fn walk_under(&self, s: &Surf, n: V3, radius: f32, tint: V3, r: &mut Rng) -> Option<(V3, V3, V3)> {
        let mut p = madd(s.p, n, -1e-4 * (1.0 + len(s.p)));
        let mut d = cosine(mul(n, -1.0), r);
        let mut k = [1f32; 3];
        for _ in 0..24 {
            let step = -fm::logf((1.0 - r.f32()).max(1e-6)) * radius;
            if let Some(h) = self.sc.cast(p, d, 0.0, step, Kind::Seen) {
                let out = self.sc.surf(&h);
                let on = if dot(out.ng, d) > 0.0 { out.ng } else { mul(out.ng, -1.0) };
                return Some((madd(out.p, on, 1e-4 * (1.0 + len(out.p))), on, k));
            }
            p = madd(p, d, step);
            d = r.dir();
            k = vmul3(k, tint);
        }
        None
    }

    fn sky(&self, d: V3, gain: f32) -> V3 {
        mul(self.setup.sky.radiance(d), gain)
    }

    pub fn sample(&self, sx: f32, sy: f32, aspect: f32, r: &mut Rng) -> Sample {
        let cam = &self.setup.cam;
        let (mut o, mut d) = cam.ray(sx, sy, aspect);
        if cam.aperture > 0.0 && cam.ortho.is_none() {
            let focus = madd(o, d, cam.focus / dot(d, cam.fwd).max(1e-6));
            let (a, rr) = (2.0 * fm::PIF * r.f32(), cam.aperture * fm::sqrtf(r.f32()));
            o = add(o, add(mul(cam.right, rr * fm::cosf(a)), mul(cam.up, rr * fm::sinf(a))));
            d = norm(sub(focus, o));
        }
        let (o0, d0) = (o, d);
        let far = len(sub(self.sc.hi, self.sc.lo)) * 50.0 + 1e4;
        let mut out = Sample::default();
        let (mut thr, mut rgb) = ([1f32; 3], [0f32; 3]);
        let (mut pm, mut spread) = (0f32, false);
        let mut gain = 1f32;
        let (mut bounce, mut skips) = (0, 0);
        let mut first: Option<f32> = None;
        let mut inside: Option<V3> = None;
        let mut met = false;
        let (mut spare, mut veil, mut seek) = (0, 0, false);
        while bounce <= self.bounces + spare {
            let hit = self.sc.cast(o, d, 1e-4, far, Kind::Seen);
            if let (Some(a), Some(h)) = (inside, hit.as_ref()) {
                thr = vmul3(thr, a.map(|x| fm::expf(-x * h.t)));
            }
            if bounce > 0 && veil < 2 && (self.glow || pm > 0.0) {
                rgb = add(rgb, vmul3(thr, self.balls_seen(o, d, hit.as_ref().map_or(far, |h| h.t), pm)));
            }
            if let (0, Some(gy)) = (bounce, self.catcher) {
                let t = if d[1] < -1e-6 { (gy - o[1]) / d[1] } else { -1.0 };
                if t > 0.0 && hit.as_ref().is_none_or(|h| t < h.t) {
                    out.alpha = self.catcher_shade(madd(o, d, t), r);
                    out.depth = t;
                    return out;
                }
            }
            let Some(h) = hit else {
                if bounce == 0 {
                    out.alpha = 0.0;
                    out.depth = far;
                    if self.backdrop {
                        rgb = add(rgb, vmul3(thr, self.setup.backdrop.at(&self.setup.sky, d, (1.0 - sy) * 0.5)));
                    }
                } else if seek && self.backdrop {
                    let rise = dot(d, cam.up) / (dot(d, cam.fwd).max(0.05) * cam.tan_half);
                    rgb = add(rgb, vmul3(thr, self.setup.backdrop.at(&self.setup.sky, d, (0.5 - rise * 0.5).clamp(0.0, 1.0))));
                } else {
                    let wenv = match &self.setup.sky.map {
                        Some(_) if veil == 2 => 0.0,
                        Some(e) if pm != 0.0 => self.direct.env_w(pm.abs(), e.pdf(d)),
                        _ => 1.0,
                    };
                    let bg = match (met, &self.setup.sky.map) {
                        (true, Some(_)) => [0.0; 3],
                        (m, None) if m || veil == 2 => self.sky(d, gain),
                        _ if veil == 2 => mul(self.sky(d, gain), wenv),
                        _ => add(mul(self.sky(d, gain), wenv), self.lamps_seen(d, pm)),
                    };
                    rgb = add(rgb, vmul3(thr, bg));
                }
                break;
            };
            let s = self.sc.surf(&h);
            let m = &self.sc.mats[s.mat];
            let base = self.sc.base(&s);
            if bounce == 0 && first.is_none() {
                first = Some(h.t + if skips > 0 { len(sub(o, o0)) } else { 0.0 });
            }
            if m.alpha == Alpha::Blend && r.f32() > base[3] && skips < 32 {
                o = madd(s.p, d, 1e-4 * (1.0 + len(s.p)));
                skips += 1;
                first = None;
                continue;
            }
            met = false;
            if let Some(f) = &s.fiber {
                let fur = crate::fur::Fur::new(f, d, [base[0], base[1], base[2]], bounce > 0);
                if bounce == 0 {
                    out = Sample { alpha: 1.0, albedo: [base[0], base[1], base[2]], normal: norm_or(madd(fur.w, f.off, 0.5 / f.r.max(1e-9)), fur.w), depth: h.t, id: s.obj + 1, ..out };
                } else if seek {
                    (out.albedo, seek) = (vmul3(out.albedo, [base[0], base[1], base[2]]), false);
                }
                let lo = fur.lobes(m.env_gain);
                rgb = add(rgb, vmul3(thr, self.nee(s.p, &lo, true, r)));
                let Some((to, w, p)) = fur.pick(r) else { break };
                (thr, o, d, pm, gain, inside) = (vmul3(thr, w), madd(s.p, to, fur.lift), to, p, m.env_gain, None);
                (bounce, veil) = (bounce + 1, 1);
                spare = (spare + 1).min(crate::fur::SPARE);
                if bounce > 2 {
                    let keep = (0.76 * thr[0].max(thr[1]).max(thr[2])).clamp(0.05, 0.8);
                    if r.f32() > keep {
                        break;
                    }
                    thr = mul(thr, 1.0 / keep);
                }
                continue;
            }
            let front = dot(s.ng, d) < 0.0;
            let ng = if front { s.ng } else { mul(s.ng, -1.0) };
            let n = crate::surf::facing(self.sc.shading_normal(&s), ng, d);
            let seen = n;
            let (mut ng, mut n) = (ng, n);
            if m.fiber && let Some(q) = crate::surf::fiber(&s, d, r.f32() * 1.96 - 0.98) {
                (ng, n) = (q, q);
            }
            let (ng, n) = (ng, n);
            let albedo = [base[0], base[1], base[2]];
            let (rough, metal, coat) = self.sc.rough_metal_coat(&s);
            let rough = if spread { rough.max(BLUNT) } else { rough };
            if bounce == 0 {
                out.alpha = 1.0;
                out.albedo = lerp(albedo, [1.0; 3], coat * schlick(0.04, fm::absf(dot(s.n, d)).min(1.0)));
                out.normal = seen;
                out.depth = h.t;
                out.id = s.obj + 1;
            } else if seek && m.transmit < 0.5 {
                (out.albedo, seek) = (vmul3(out.albedo, albedo), false);
            }
            if self.glow || pm <= 0.0 {
                rgb = add(rgb, vmul3(thr, self.sc.emit(&s, base)));
            }
            let lift = 1e-4 * (1.0 + len(s.p));
            let cos_in = (-dot(n, d)).clamp(0.0, 1.0);
            gain = m.env_gain;
            let top = if coat > 0.0 { self.sc.coat_normal(&s, n, ng, d) } else { n };
            let (edge, clear) = ((1.0 - m.ior) / (1.0 + m.ior), m.transmit * (1.0 - metal));
            let glassy = front && coat <= 0.0 && clear > 0.5 && self.direct == Direct::Mis;
            let take = if coat > 0.0 || glassy { (if glassy { clear } else { coat }) * schlick(if glassy { edge * edge } else { 0.04 }, (-dot(top, d)).clamp(0.0, 1.0)) } else { 0.0 };
            let (slick, mis) = (if glassy { rough.min(0.5) } else { m.coat_rough }.max(0.02), self.direct == Direct::Mis);
            if take > 0.0 {
                let (v, away) = (mul(d, -1.0), crate::lobes::coat_away(top, d, slick, r));
                if mis {
                    rgb = add(rgb, vmul3(thr, mul(self.coat_nee(madd(s.p, ng, lift), top, ng, v, slick, m.env_gain * m.env_spec, away, r), take)));
                }
                if r.f32() < take {
                    if dot(away, ng) <= 0.0 {
                        break;
                    }
                    (o, d, met) = (madd(s.p, ng, lift), away, mis);
                    (pm, gain) = (if mis { -crate::lobes::coat_pdf(top, v, d, slick) } else { 0.0 }, m.env_gain * m.env_spec);
                    (bounce, veil) = (bounce + 1, 0);
                    continue;
                }
            }
            if m.transmit > 0.0 && r.f32() < m.transmit * (1.0 - metal) {
                let eta = if front { 1.0 / m.ior } else { m.ior };
                let hn = ggx_normal(n, rough.min(0.5), r);
                let c = (-dot(hn, d)).clamp(0.0, 1.0);
                let k = 1.0 - eta * eta * (1.0 - c * c);
                if k < 0.0 || !glassy && r.f32() < schlick(edge * edge, c) {
                    (d, veil) = (reflect(d, hn), 0);
                    o = madd(s.p, ng, lift);
                } else {
                    veil = (veil * 2).min(2);
                    seek |= bounce == 0;
                    d = norm(add(mul(d, eta), mul(hn, eta * c - fm::sqrtf(k))));
                    o = madd(s.p, ng, -lift);
                    thr = vmul3(thr, albedo);
                    let was = inside.unwrap_or([0.0; 3]);
                    let all = vmax(if front { add(was, m.absorb) } else { sub(was, m.absorb) }, [0.0; 3]);
                    inside = all.iter().any(|x| *x > 0.0).then_some(all);
                }
                (pm, gain) = (0.0, m.env_gain * m.env_spec);
                bounce += 1;
                continue;
            }
            let f0 = lerp([m.f0(); 3], albedo, metal);
            let fine = (rough * rough).max(MIN_ALPHA);
            let (side, wide) = self.sc.across(&s, n).map_or((crate::dirs::basis(n).0, fine), |q| (q, wider(fine, m.aniso.min(1.0))));
            let es = spec_albedo(f0, fm::sqrtf(fm::sqrtf(fine * wide)), cos_in);
            let mut kd = vmul3(mul(albedo, 1.0 - metal), [1.0 - es[0], 1.0 - es[1], 1.0 - es[2]]);
            let (mut se, mut de) = (es[0] + es[1] + es[2], kd[0] + kd[1] + kd[2]);
            let sheen_on = crate::sheen::on(m.sheen);
            let ks = if sheen_on {
                let k = crate::sheen::scale(m.sheen, cos_in, m.sheen_rough);
                kd = mul(kd, k);
                se *= k;
                de = de * k + (m.sheen[0] + m.sheen[1] + m.sheen[2]) * crate::sheen::albedo(cos_in, m.sheen_rough);
                k
            } else {
                1.0
            };
            let p_spec = if se + de > 0.0 { (se / (se + de)).clamp(0.04, 1.0) } else { 1.0 };
            let ss = if m.sss > 0.0 { m.sss.min(1.0) } else { 0.0 };
            let at = madd(s.p, ng, lift);
            let lo = Lobes { n, ng, v: mul(d, -1.0), nv: cos_in.max(1e-4), a: fine, side, wide, f0, p_spec, diff: mul(kd, 1.0 - ss), p_diff: (1.0 - p_spec) * (1.0 - ss), sheen: m.sheen, sr: m.sheen_rough, ks, env: m.env_gain, thin: m.thin, tone: m.tone, back: madd(s.p, ng, -lift), fur: None };
            rgb = add(rgb, vmul3(thr, self.nee(at, &lo, true, r)));
            inside = None;
            if r.f32() < p_spec {
                let hh = lo.facet(r);
                d = reflect(d, hh);
                let Some(wt) = lo.spec_weight(hh, d) else { break };
                o = at;
                pm = lo.pdf(d);
                gain = m.env_gain * m.env_spec;
                thr = vmul3(thr, mul(wt, 1.0 / p_spec));
            } else {
                let mut diffuse = mul(kd, 1.0 / (1.0 - p_spec).max(1e-3));
                if ss > 0.0 && r.f32() < ss {
                    let Some((q, qn, k)) = self.walk_under(&s, ng, m.sss_radius, m.sss_color, r) else { break };
                    diffuse = vmul3(diffuse, k);
                    let out_lo = Lobes { env: m.env_gain, ..Lobes::diffuse(qn, [1.0; 3]) };
                    rgb = add(rgb, vmul3(thr, vmul3(diffuse, self.nee(q, &out_lo, true, r))));
                    thr = vmul3(thr, diffuse);
                    spread = true;
                    d = cosine(qn, r);
                    o = q;
                    pm = out_lo.pdf(d);
                } else {
                    spread = true;
                    let back = m.thin > 0.0 && r.f32() < m.thin;
                    d = cosine(if back { mul(n, -1.0) } else { n }, r);
                    if sheen_on && !back {
                        let c = dot(n, d).max(1e-6);
                        let w = crate::sheen::fcos(n, lo.v, d, m.sheen_rough) * fm::PIF / (c * (1.0 - p_spec).max(1e-3) * (1.0 - ss).max(1e-3));
                        diffuse = add(diffuse, mul(m.sheen, w));
                    }
                    thr = vmul3(thr, if back { vmul3(diffuse, m.tone) } else { diffuse });
                    o = if back { madd(s.p, ng, -lift) } else { at };
                    pm = lo.pdf(d);
                }
            }
            (bounce, veil) = (bounce + 1, 1);
            if bounce > 2 {
                let keep = thr[0].max(thr[1]).max(thr[2]).clamp(0.05, 0.95);
                if r.f32() > keep {
                    break;
                }
                thr = mul(thr, 1.0 / keep);
            }
        }
        if self.setup.fog.on() && (first.is_some() || self.backdrop) {
            rgb = self.fog(o0, d0, first, rgb, r);
        }
        let peak = rgb[0].max(rgb[1]).max(rgb[2]);
        out.rgb = if peak > 32.0 { mul(rgb, 32.0 / peak) } else { rgb };
        out
    }

    fn catcher_shade(&self, p: V3, r: &mut Rng) -> f32 {
        let above = madd(p, Y, 1e-4 * (1.0 + len(p)));
        if let Some(e) = &self.setup.sky.map {
            let to = (0..24).find_map(|_| e.sample(r.f32(), r.f32()).filter(|q| r.f32() < q.0[1]));
            return to.map_or(0.0, |q| self.blocked(above, q.0, 1e9) as u32 as f32);
        }
        let lit = self.irradiance(above, Y, r);
        let open = self.irradiance_open(p);
        let sky_dir = cosine(Y, r);
        let sky_all = self.sky(sky_dir, 1.0);
        let sky_lit = if self.blocked(above, sky_dir, 1e9) { [0f32; 3] } else { sky_all };
        let (got, all) = (add(lit, sky_lit), add(open, sky_all));
        1.0 - ((got[0] + got[1] + got[2]) / (all[0] + all[1] + all[2]).max(1e-6)).clamp(0.0, 1.0)
    }

    fn irradiance_open(&self, p: V3) -> V3 {
        self.lamps.iter().fold([0f32; 3], |s, l| match l {
            Ready::Dir { to, e, .. } => madd(s, *e, to[1].max(0.0)),
            Ready::Local { pos, e, .. } => {
                let v = sub(*pos, p);
                madd(s, *e, (v[1] / len(v)).max(0.0) / dot(v, v).max(1e-8))
            }
        })
    }
}
