use engine_core_base::fm;
use engine_core_mesh::v::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direct {
    Mis,
    Lamp,
    Bsdf,
}

impl Direct {
    pub fn parse(s: &str) -> Option<Direct> {
        match s {
            "mis" => Some(Direct::Mis),
            "lamp" => Some(Direct::Lamp),
            "bsdf" => Some(Direct::Bsdf),
            _ => None,
        }
    }

    pub fn lamp_w(self, pl: f32, pm: f32) -> f32 {
        if self == Direct::Mis { power(pl, pm) } else { 1.0 }
    }

    pub fn env_w(self, pm: f32, pl: f32) -> f32 {
        self.bsdf_w(pm, pl)
    }

    pub fn bsdf_w(self, pm: f32, pl: f32) -> f32 {
        match self {
            _ if pm <= 0.0 => 1.0,
            Direct::Mis => power(pm, pl),
            Direct::Lamp => 0.0,
            Direct::Bsdf => 1.0,
        }
    }
}

pub const MIN_ALPHA: f32 = 1e-3;
pub const BLUNT: f32 = 0.4;

pub fn sun_cone(cone_deg: f32) -> f32 {
    rad(cone_deg.max(0.3))
}

pub fn one_minus_cos(sin2: f32) -> f32 {
    let s = sin2.clamp(0.0, 1.0);
    s / (1.0 + fm::sqrtf(1.0 - s))
}

pub struct Lobes {
    pub n: V3,
    pub ng: V3,
    pub v: V3,
    pub nv: f32,
    pub a: f32,
    pub f0: V3,
    pub p_spec: f32,
    pub diff: V3,
    pub p_diff: f32,
    pub sheen: V3,
    pub sr: f32,
    pub ks: f32,
    pub env: f32,
    pub thin: f32,
    pub tone: V3,
    pub back: V3,
    pub side: V3,
    pub wide: f32,
    pub fur: Option<crate::fur::Fur>,
}

pub fn wider(a: f32, aniso: f32) -> f32 {
    a + (1.0 - a) * aniso * aniso
}

pub fn ggx_g1(nx: f32, a: f32) -> f32 {
    if nx <= 0.0 {
        return 0.0;
    }
    let a2 = a * a;
    2.0 * nx / (nx + fm::sqrtf(a2 + (1.0 - a2) * nx * nx))
}

pub fn spec_albedo(f0: V3, rough: f32, nv: f32) -> V3 {
    let r = [rough * -1.0 + 1.0, rough * -0.0275 + 0.0425, rough * -0.572 + 1.04, rough * 0.022 - 0.04];
    let a004 = (r[0] * r[0]).min(fm::expf(-9.28 * nv.max(0.0) * core::f32::consts::LN_2)) * r[0] + r[1];
    let (a, b) = (-1.04 * a004 + r[2], 1.04 * a004 + r[3]);
    [(f0[0] * a + b).clamp(0.0, 1.0), (f0[1] * a + b).clamp(0.0, 1.0), (f0[2] * a + b).clamp(0.0, 1.0)]
}

pub fn schlick3(f0: V3, c: f32) -> V3 {
    let k = (1.0 - c).clamp(0.0, 1.0);
    let k5 = k * k * k * k * k;
    [f0[0] + (1.0 - f0[0]) * k5, f0[1] + (1.0 - f0[1]) * k5, f0[2] + (1.0 - f0[2]) * k5]
}

impl Lobes {
    pub fn diffuse(n: V3, diff: V3) -> Lobes {
        Lobes { n, ng: n, v: n, nv: 1.0, a: 1.0, f0: [0.0; 3], p_spec: 0.0, diff, p_diff: 1.0, sheen: [0.0; 3], sr: 0.3, ks: 1.0, env: 1.0, thin: 0.0, tone: [1.0; 3], back: [0.0; 3], side: [0.0; 3], wide: 0.0, fur: None }
    }

    fn spread(&self, h: V3) -> f32 {
        let nh = dot(self.n, h);
        let (x, y) = (dot(self.side, h) / self.wide, dot(cross(self.n, self.side), h) / self.a);
        let t = x * x + y * y + nh * nh;
        1.0 / (fm::PIF * self.wide * self.a * t * t)
    }

    fn seen(&self, d: V3, nd: f32) -> f32 {
        if nd <= 0.0 {
            return 0.0;
        }
        let (x, y) = (dot(self.side, d) * self.wide, dot(cross(self.n, self.side), d) * self.a);
        2.0 * nd / (nd + fm::sqrtf(x * x + y * y + nd * nd))
    }

    pub fn facet(&self, r: &mut crate::sampler::Smp) -> V3 {
        facet(self.n, self.side, self.wide, self.a, self.v, r)
    }

    fn spec(&self, l: V3) -> (V3, f32) {
        let nl = dot(self.n, l);
        if self.p_spec <= 0.0 || nl <= 0.0 || dot(l, self.ng) <= 0.0 {
            return ([0.0; 3], 0.0);
        }
        let h = add(self.v, l);
        let hl = len(h);
        if hl < 1e-6 {
            return ([0.0; 3], 0.0);
        }
        let h = mul(h, 1.0 / hl);
        let (nh, vh) = (dot(self.n, h), dot(self.v, h));
        if nh <= 0.0 || vh <= 1e-6 {
            return ([0.0; 3], 0.0);
        }
        let d = self.spread(h);
        let own = self.seen(self.v, self.nv);
        let pm = own * d / (4.0 * self.nv);
        (mul(schlick3(self.f0, vh), pm * self.seen(l, nl) * self.ks), pm)
    }

    pub fn spec_weight(&self, h: V3, l: V3) -> Option<V3> {
        let (nl, vh) = (dot(self.n, l), dot(self.v, h));
        if nl <= 0.0 || vh <= 0.0 || dot(l, self.ng) <= 0.0 {
            return None;
        }
        Some(mul(schlick3(self.f0, vh), self.seen(l, nl) * self.ks))
    }

    pub fn eval(&self, l: V3) -> (V3, f32) {
        if let Some(f) = &self.fur {
            return f.eval(l);
        }
        let (fs, ps) = self.spec(l);
        let cl = dot(self.n, l);
        let c = (1.0 - self.thin) * cl.max(0.0) + self.thin * (-cl).max(0.0);
        let mut f = add(fs, mul(if cl < 0.0 { vmul3(self.diff, self.tone) } else { self.diff }, c / fm::PIF));
        if crate::sheen::on(self.sheen) {
            f = add(f, mul(self.sheen, crate::sheen::fcos(self.n, self.v, l, self.sr)));
        }
        (f, self.p_spec * ps + self.p_diff * c / fm::PIF)
    }

    pub fn pdf(&self, l: V3) -> f32 {
        self.eval(l).1
    }
}

pub fn facet(n: V3, side: V3, wide: f32, a: f32, v: V3, r: &mut crate::sampler::Smp) -> V3 {
    let along = cross(n, side);
    let w = norm([dot(side, v) * wide, dot(along, v) * a, dot(n, v).max(1e-4)]);
    let flat = w[0] * w[0] + w[1] * w[1];
    let t1 = if flat > 1e-12 { mul([-w[1], w[0], 0.0], 1.0 / fm::sqrtf(flat)) } else { [1.0, 0.0, 0.0] };
    let (k, phi, s) = (fm::sqrtf(r.f32()), 2.0 * fm::PIF * r.f32(), 0.5 * (1.0 + w[2]));
    let x = k * fm::cosf(phi);
    let y = (1.0 - s) * fm::sqrtf((1.0 - x * x).max(0.0)) + s * k * fm::sinf(phi);
    let m = add(add(mul(t1, x), mul(cross(w, t1), y)), mul(w, fm::sqrtf((1.0 - x * x - y * y).max(0.0))));
    norm(add(add(mul(side, wide * m[0]), mul(along, a * m[1])), mul(n, m[2].max(1e-6))))
}

pub fn coat_pdf(n: V3, v: V3, l: V3, rough: f32) -> f32 {
    let (nh, nv, a) = (dot(n, norm(add(v, l))), dot(n, v).max(1e-4), (rough * rough).max(MIN_ALPHA));
    let t = nh * nh * (a * a - 1.0) + 1.0;
    if nh > 0.0 && dot(n, l) > 0.0 { ggx_g1(nv, a) * a * a / (fm::PIF * t * t * 4.0 * nv) } else { 0.0 }
}

pub fn coat_away(n: V3, d: V3, rough: f32, r: &mut crate::sampler::Smp) -> V3 {
    let a = (rough * rough).max(MIN_ALPHA);
    crate::dirs::reflect(d, facet(n, crate::dirs::basis(n).0, a, a, mul(d, -1.0), r))
}

pub fn power(a: f32, b: f32) -> f32 {
    let (a2, b2) = (a * a, b * b);
    if a2 + b2 <= 0.0 { 1.0 } else { a2 / (a2 + b2) }
}

pub fn any(c: V3) -> bool {
    c[0] > 0.0 || c[1] > 0.0 || c[2] > 0.0
}

pub fn vmul3(a: V3, b: V3) -> V3 {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}
