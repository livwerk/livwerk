use crate::ray::Bvh;
use engine_core_base::fm;
use engine_core_mesh::noise;
use engine_core_mesh::v::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Op {
    Add,
    Cut,
    Keep,
}

pub enum Kind {
    Ball(V3),
    Box(V3, f32),
    Cylinder { r: f32, top: f32, h: f32, round: f32 },
    Torus { r: f32, tube: f32 },
    Limb { p: Vec<V3>, r: Vec<f32>, flat: f32, up: V3, near: Vec<(V3, f32)>, butt: bool },
    Lathe(Vec<V2>, u32),
    Extrude { outline: Vec<V2>, half: f32, round: f32 },
    Half,
    Mesh { bvh: Bvh, tris: Vec<[V3; 3]>, wind: Wind },
}

pub struct Part {
    pub kind: Kind,
    pub op: Op,
    pub blend: f32,
    pub inv: Xf,
    pub shrink: f32,
    pub grow: f32,
    pub noise: Option<(f32, f32, u32, u32)>,
    pub mat: u16,
    pub at: V3,
    pub reach: f32,
    pub loose: f32,
}

pub struct Wind {
    col: Vec<Vec<u32>>,
    lo: V3,
    h: f32,
    n: [usize; 2],
}

impl Wind {
    pub fn new(tris: &[[V3; 3]]) -> Wind {
        let (lo, hi) = tris.iter().flatten().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
        let e = sub(hi, lo);
        let h = (e[0].max(e[2]) / 256.0).max(1e-9);
        let n = [(e[0] / h) as usize + 2, (e[2] / h) as usize + 2];
        let mut w = Wind { col: vec![Vec::new(); n[0] * n[1]], lo, h, n };
        for (i, t) in tris.iter().enumerate() {
            let (a, b) = (vmin(vmin(t[0], t[1]), t[2]), vmax(vmax(t[0], t[1]), t[2]));
            let r = |v: f32, k: usize| (((v - lo[k]) / h) as usize).min(n[k / 2] - 1);
            for z in r(a[2], 2)..=r(b[2], 2) {
                for x in r(a[0], 0)..=r(b[0], 0) {
                    w.col[z * n[0] + x].push(i as u32);
                }
            }
        }
        w
    }

    fn inside(&self, tris: &[[V3; 3]], p: V3) -> bool {
        let (x, z) = ((p[0] - self.lo[0]) / self.h, (p[2] - self.lo[2]) / self.h);
        if x < 0.0 || z < 0.0 || x as usize >= self.n[0] || z as usize >= self.n[1] {
            return false;
        }
        let (px, pz) = (p[0] as f64 + 1.234e-6, p[2] as f64 + 2.345e-6);
        let mut sum = 0;
        for i in &self.col[z as usize * self.n[0] + x as usize] {
            let t = tris[*i as usize];
            let e = |a: V3, b: V3| (b[0] as f64 - a[0] as f64) * (pz - a[2] as f64) - (b[2] as f64 - a[2] as f64) * (px - a[0] as f64);
            let (u, v, w) = (e(t[0], t[1]), e(t[1], t[2]), e(t[2], t[0]));
            let up = u > 0.0 && v > 0.0 && w > 0.0;
            if !up && !(u < 0.0 && v < 0.0 && w < 0.0) {
                continue;
            }
            let y = (v * t[0][1] as f64 + w * t[1][1] as f64 + u * t[2][1] as f64) / (u + v + w);
            if y > p[1] as f64 {
                sum += if up { -1 } else { 1 };
            }
        }
        sum != 0
    }
}

const SPAN: usize = 6;

fn cone(v: V3, e: V3, l2: f32, r1: f32, r2: f32) -> f32 {
    let rr = r1 - r2;
    let a2 = l2 - rr * rr;
    if a2 <= l2 * 1e-4 {
        return if l2 < 1e-16 || r1 > r2 { len(v) - r1 } else { len(sub(v, e)) - r2 };
    }
    let y = dot(v, e);
    let z = y - l2;
    let w = sub(mul(v, l2), mul(e, y));
    let x2 = dot(w, w);
    let (y2, z2) = (y * y * l2, z * z * l2);
    let k = rr.signum() * rr * rr * x2;
    if z.signum() * a2 * z2 > k {
        return fm::sqrtf(x2 + z2) / l2 - r2;
    }
    if y.signum() * a2 * y2 < k {
        return fm::sqrtf(x2 + y2) / l2 - r1;
    }
    (fm::sqrtf(x2 * a2 / l2) + y * rr) / l2 - r1
}

pub fn limb(p: Vec<V3>, r: Vec<f32>, flat: f32, up: V3) -> Kind {
    let near = (0..p.len().saturating_sub(1).div_ceil(SPAN)).map(|k| {
        let (a, b) = (k * SPAN, ((k + 1) * SPAN).min(p.len() - 1));
        let c = mul(p[a..=b].iter().fold([0.0; 3], |s, x| add(s, *x)), 1.0 / (b - a + 1) as f32);
        (c, (a..=b).map(|i| dist(p[i], c) + r[i]).fold(0f32, f32::max))
    }).collect();
    Kind::Limb { p, r, flat, up, near, butt: false }
}

fn poly(p: V2, v: &[V2]) -> f32 {
    let mut d = f32::INFINITY;
    let mut s = 1.0f32;
    let n = v.len();
    let mut j = n - 1;
    for i in 0..n {
        let (e, w) = ([v[j][0] - v[i][0], v[j][1] - v[i][1]], [p[0] - v[i][0], p[1] - v[i][1]]);
        let t = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1]).max(1e-20)).clamp(0.0, 1.0);
        let b = [w[0] - e[0] * t, w[1] - e[1] * t];
        d = d.min(b[0] * b[0] + b[1] * b[1]);
        let c = [p[1] >= v[i][1], p[1] < v[j][1], e[0] * w[1] > e[1] * w[0]];
        if c.iter().all(|x| *x) || c.iter().all(|x| !*x) {
            s = -s;
        }
        j = i;
    }
    s * fm::sqrtf(d)
}

fn plate(d: f32, y: f32, half: f32, round: f32) -> f32 {
    let (a, b) = (d + round, y.abs() - half + round);
    a.max(b).min(0.0) + fm::sqrtf(a.max(0.0) * a.max(0.0) + b.max(0.0) * b.max(0.0)) - round
}

impl Part {
    pub fn seal(mut self) -> Part {
        let squash = match &self.kind {
            Kind::Ball(r) => r[0].min(r[1]).min(r[2]) / r[0].max(r[1]).max(r[2]).max(1e-20),
            Kind::Limb { flat, .. } => flat.min(1.0),
            _ => 1.0,
        };
        let f = self.inv.inverse().unwrap_or(Xf::ID);
        let widest = len(f.x).max(len(f.y)).max(len(f.z)).max(1e-20);
        self.loose = 1.0 / (squash * self.shrink / widest).clamp(1e-4, 1.0);
        self.reach += (self.amp() + self.grow.max(0.0)) * self.loose;
        self
    }

    pub fn amp(&self) -> f32 {
        self.noise.map_or(0.0, |n| n.0.abs())
    }

    #[inline]
    fn beyond(&self, p: V3, gap: f32) -> bool {
        let far = self.reach + gap.max(0.0) * self.loose;
        let v = sub(p, self.at);
        gap >= 0.0 && dot(v, v) > far * far
    }

    pub fn dist(&self, p: V3) -> f32 {
        self.rough(p, self.raw(p))
    }

    fn rough(&self, p: V3, d: f32) -> f32 {
        match self.noise {
            Some((a, freq, oct, seed)) if d.abs() < a * 4.0 + self.blend => d + noise::fbm(mul(p, freq), oct, 2.0, 0.5, seed) * a,
            _ => d,
        }
    }

    fn raw(&self, p: V3) -> f32 {
        let q = self.inv.point(p);
        let mut skip = false;
        let d = match &self.kind {
            Kind::Ball(r) => {
                if r[0] == r[1] && r[1] == r[2] {
                    len(q) - r[0]
                } else {
                    let (a, b) = ([q[0] / r[0], q[1] / r[1], q[2] / r[2]], [q[0] / (r[0] * r[0]), q[1] / (r[1] * r[1]), q[2] / (r[2] * r[2])]);
                    let (k0, k1) = (len(a), len(b));
                    if k1 < 1e-9 { -r[0].min(r[1]).min(r[2]) } else { k0 * (k0 - 1.0) / k1 }
                }
            }
            Kind::Box(h, round) => {
                let e = [0, 1, 2].map(|k| q[k].abs() - h[k] + round);
                len(e.map(|x| x.max(0.0))) + e[0].max(e[1]).max(e[2]).min(0.0) - round
            }
            Kind::Cylinder { r, top, h, round } => {
                let rad = fm::sqrtf(q[0] * q[0] + q[2] * q[2]);
                let t = (q[1] / h + 0.5).clamp(0.0, 1.0);
                let slope = (r - top) / h;
                plate((rad - (r + (top - r) * t)) / fm::sqrtf(1.0 + slope * slope), q[1], h * 0.5, *round)
            }
            Kind::Torus { r, tube } => {
                let a = fm::sqrtf(q[0] * q[0] + q[2] * q[2]) - r;
                fm::sqrtf(a * a + q[1] * q[1]) - tube
            }
            Kind::Limb { p, r, flat, up, near, butt } => {
                let mut best = f32::INFINITY;
                for i in 0..p.len().saturating_sub(1).max(1) {
                    if i % SPAN == 0 && let Some((c, s)) = near.get(i / SPAN) {
                        skip = (len(sub(q, *c)) - s) * flat.min(1.0) >= best;
                    }
                    if skip {
                        continue;
                    }
                    let j = (i + 1).min(p.len() - 1);
                    let e = sub(p[j], p[i]);
                    let l2 = dot(e, e);
                    let mut v = sub(q, p[i]);
                    if *flat != 1.0 {
                        let n = norm_or(sub(*up, mul(e, dot(*up, e) / l2.max(1e-20))), *up);
                        let k = dot(v, n);
                        v = madd(v, n, k / flat - k);
                    }
                    best = best.min(cone(v, e, l2, r[i], r[j]) * flat.min(1.0));
                }
                if *butt && p.len() > 1 {
                    let n = p.len() - 1;
                    for (c, o, r) in [(p[0], p[1], r[0]), (p[n], p[n - 1], r[n])] {
                        let (v, t) = (sub(q, c), norm(sub(c, o)));
                        let a = dot(v, t);
                        if a > -r && len(v) - r <= best + 1e-6 {
                            let side = len(madd(v, t, -a)) - r;
                            best = if a <= 0.0 && side <= 0.0 { best.max(a).max(side) } else { fm::sqrtf(a.max(0.0) * a.max(0.0) + side.max(0.0) * side.max(0.0)) };
                        }
                    }
                }
                best
            }
            Kind::Lathe(v, 0) => poly([fm::sqrtf(q[0] * q[0] + q[2] * q[2]), q[1]], v),
            Kind::Lathe(v, n) => {
                let half = fm::PIF / *n as f32;
                let (a, c) = (fm::atan2f(q[2], q[0]).rem_euclid(2.0 * half) - half, fm::cosf(half));
                poly([fm::sqrtf(q[0] * q[0] + q[2] * q[2]) * fm::cosf(a) / c, q[1]], v) * c
            }
            Kind::Extrude { outline, half, round } => plate(poly([q[0], q[1]], outline), q[2], *half, *round),
            Kind::Half => q[1],
            Kind::Mesh { bvh, tris, wind } => {
                let d = bvh.nearest(q, f32::INFINITY).map_or(f32::INFINITY, |x| fm::sqrtf(x.2));
                if wind.inside(tris, q) { -d } else { d }
            }
        };
        d * self.shrink - self.grow
    }
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * h * k * (1.0 / 6.0)
}

pub fn eval(parts: &[Part], pick: &[u32], p: V3) -> f32 {
    fold(parts, pick, p, true)
}

fn fold(parts: &[Part], pick: &[u32], p: V3, noisy: bool) -> f32 {
    let mut d = f32::INFINITY;
    for i in pick {
        let q = &parts[*i as usize];
        let gap = match q.op {
            Op::Add => d + q.blend,
            Op::Cut => q.blend - d,
            Op::Keep => f32::INFINITY,
        };
        if q.beyond(p, gap) || gap == f32::NEG_INFINITY {
            continue;
        }
        let mut e = q.raw(p);
        if noisy && e - q.amp() <= gap {
            e = q.rough(p, e);
        }
        d = match q.op {
            Op::Add => if d == f32::INFINITY { e } else { smin(d, e, q.blend) },
            Op::Cut => -smin(-d, e, q.blend),
            Op::Keep => -smin(-d, -e, q.blend),
        };
    }
    if d == f32::INFINITY { 1e9 } else { d }
}

const STEEP: f32 = 1.25;

pub fn narrow(parts: &[Part], from: &[u32], c: V3, rho: f32, pad: f32) -> Result<Vec<u32>, bool> {
    let blend = from.iter().map(|i| parts[*i as usize].blend).fold(0f32, f32::max);
    let gap = rho * STEEP + blend + pad;
    let near: Vec<u32> = from.iter().copied().filter(|i| {
        let q = &parts[*i as usize];
        q.op == Op::Keep || !q.beyond(c, gap) && q.raw(c) - q.amp() <= gap
    }).collect();
    let amp = near.iter().map(|i| parts[*i as usize].amp()).fold(0f32, f32::max);
    let d = fold(parts, &near, c, false);
    if d.abs() > rho * STEEP + amp { Err(d < 0.0) } else { Ok(near) }
}

pub fn mat_at(parts: &[Part], pick: &[u32], p: V3) -> u16 {
    pick.iter().map(|i| &parts[*i as usize]).filter(|q| q.op == Op::Add).map(|q| (q.dist(p), q.mat)).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(0, |x| x.1)
}
